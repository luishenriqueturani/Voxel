use std::io::{BufRead, BufReader, Read};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use voxel_imaging::{
    command_args, finish_upscale, looks_like_blank, looks_like_corrupt, looks_like_crash,
    looks_like_oom, output_is_heavy, prepare_input, reencode_as_png, temp_work_with,
    tiles_for_path,
};
use voxel_models::Catalog;

use crate::live_job::LiveJobs;
use crate::probe::isolate;

const SINGLE_LIMIT: Duration = Duration::from_mins(10);
const FOLDER_LIMIT: Duration = Duration::from_mins(30);
const BAD_OUTPUT: &str = "a placa gerou um arquivo inválido. Tente 4× ou uma imagem menor.";
const HEAVY_OUTPUT: &str =
    "esta imagem é grande demais para esta escala. Tente 4× ou uma imagem menor.";
const GPU_CRASH: &str = "o Real-ESRGAN caiu nesta GPU. Não é o tamanho da imagem; tente de novo.";
const BLACK_OUTPUT: &str = "a GPU devolveu a imagem preta. Tente de novo.";

/// Pedido já resolvido: binário, caminhos e modelo NCNN.
pub struct RunJob<'a> {
    pub binary: &'a Path,
    pub input: &'a Path,
    pub output: &'a Path,
    pub models_dir: &'a Path,
    pub model_name: &'a str,
    pub scale: u8,
    pub tight_tiles: bool,
    pub jobs: &'a LiveJobs,
}

/// Executa o binário, tenta tiles menores se a VRAM estourar e lê o percentual.
pub fn run(job: &RunJob<'_>, on_progress: &mut impl FnMut(u32)) -> Result<(), String> {
    let limit = if job.input.is_dir() {
        FOLDER_LIMIT
    } else {
        SINGLE_LIMIT
    };
    let mut last = String::from("upscale falhou");
    let tiles = tiles_for_path(job.input, job.scale, job.tight_tiles);
    for tile in tiles {
        if job.jobs.stopped() {
            return Err("cancelado".to_owned());
        }
        let result = if job.input.is_dir() {
            spawn(
                &Spawn {
                    binary: job.binary,
                    input: job.input,
                    output: job.output,
                    models_dir: job.models_dir,
                    model_name: job.model_name,
                    scale: job.scale,
                    tile,
                    limit,
                },
                job.jobs,
                on_progress,
            )
        } else {
            run_file_tile(job, tile, limit, on_progress)
        };
        match result {
            Ok(()) => return Ok(()),
            Err(error) if error == "cancelado" => return Err(error),
            Err(error)
                if looks_like_oom(&error)
                    || looks_like_crash(&error)
                    || looks_like_corrupt(&error)
                    || looks_like_blank(&error) =>
            {
                last = error;
            }
            Err(error) => return Err(error),
        }
    }
    if looks_like_blank(&last) {
        return Err(BLACK_OUTPUT.to_owned());
    }
    if looks_like_corrupt(&last) {
        return Err(BAD_OUTPUT.to_owned());
    }
    if looks_like_oom(&last)
        || (looks_like_crash(&last) && output_is_heavy(job.input, job.scale, job.tight_tiles))
    {
        return Err(HEAVY_OUTPUT.to_owned());
    }
    if looks_like_crash(&last) {
        return Err(GPU_CRASH.to_owned());
    }
    Err(last)
}

/// Confere se o par `.bin`/`.param` do plano está na pasta de modelos.
pub fn model_files(dir: &Path, model_id: &str) -> Result<(PathBuf, PathBuf), String> {
    let catalog = Catalog::bundled().map_err(|error| error.to_string())?;
    let model = catalog.get(model_id).ok_or("modelo de upscale ausente")?;
    let bin = dir.join(&model.filename);
    if !bin.is_file() {
        return Err(format!("baixe o modelo {} em Modelos", model.name));
    }
    let param = model
        .sidecars
        .first()
        .map(|sidecar| dir.join(&sidecar.filename))
        .filter(|path| path.is_file())
        .ok_or_else(|| format!("falta o .param de {}", model.name))?;
    Ok((bin, param))
}

struct Spawn<'a> {
    binary: &'a Path,
    input: &'a Path,
    output: &'a Path,
    models_dir: &'a Path,
    model_name: &'a str,
    scale: u8,
    tile: u32,
    limit: Duration,
}

fn run_file_tile(
    job: &RunJob<'_>,
    tile: u32,
    limit: Duration,
    on_progress: &mut impl FnMut(u32),
) -> Result<(), String> {
    let prepared = prepare_input(job.input, tile).map_err(|error| error.to_string())?;
    let spawned = spawn(
        &Spawn {
            binary: job.binary,
            input: &prepared.path,
            output: job.output,
            models_dir: job.models_dir,
            model_name: job.model_name,
            scale: job.scale,
            tile,
            limit,
        },
        job.jobs,
        on_progress,
    );
    match spawned {
        Ok(()) => match finish_upscale(job.output, prepared.orig_w, prepared.orig_h, job.scale) {
            Ok(()) => Ok(()),
            Err(error) => {
                let text = error.to_string();
                let _ = std::fs::remove_file(job.output);
                if looks_like_oom(&text) || looks_like_blank(&text) || looks_like_crash(&text) {
                    return Err(text);
                }
                recover_with_alt_format(job, &prepared.path, tile, limit, on_progress)?;
                finish_upscale(job.output, prepared.orig_w, prepared.orig_h, job.scale)
                    .map_err(|error| error.to_string())
            }
        },
        Err(error) => {
            let _ = std::fs::remove_file(job.output);
            Err(error)
        }
    }
}

fn recover_with_alt_format(
    job: &RunJob<'_>,
    input: &Path,
    tile: u32,
    limit: Duration,
    on_progress: &mut impl FnMut(u32),
) -> Result<(), String> {
    for ext in ["webp", "jpg"] {
        if job.jobs.stopped() {
            return Err("cancelado".to_owned());
        }
        let alt = temp_work_with(job.input, "gpu", ext);
        match spawn(
            &Spawn {
                binary: job.binary,
                input,
                output: &alt,
                models_dir: job.models_dir,
                model_name: job.model_name,
                scale: job.scale,
                tile,
                limit,
            },
            job.jobs,
            on_progress,
        ) {
            Ok(()) => {
                let encoded = reencode_as_png(&alt, job.output);
                let _ = std::fs::remove_file(&alt);
                return encoded.map_err(|error| error.to_string());
            }
            Err(error) if looks_like_oom(&error) => {
                let _ = std::fs::remove_file(&alt);
                return Err(error);
            }
            Err(_) => {
                let _ = std::fs::remove_file(&alt);
            }
        }
    }
    Err(BAD_OUTPUT.to_owned())
}

fn spawn(
    job: &Spawn<'_>,
    jobs: &LiveJobs,
    on_progress: &mut impl FnMut(u32),
) -> Result<(), String> {
    if let Some(parent) = job.output.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let args = command_args(
        job.input,
        job.output,
        job.model_name,
        job.models_dir,
        job.scale,
        job.tile,
    );
    let mut command = Command::new(job.binary);
    command
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    isolate(&mut command);
    apply_radv_llvm(&mut command);
    let mut child = command.spawn().map_err(|error| error.to_string())?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let percent = Arc::new(AtomicU32::new(0));
    let progress = Arc::clone(&percent);
    let stdout_handle = std::thread::spawn(move || read_progress(stdout, &progress));
    let stderr_handle = std::thread::spawn(move || read_pipe(stderr));
    let started = Instant::now();
    let status = loop {
        if jobs.stopped() {
            let _ = child.kill();
            let _ = child.wait();
            return Err("cancelado".to_owned());
        }
        on_progress(percent.load(Ordering::Relaxed));
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() > job.limit => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("tempo esgotado".to_owned());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(80)),
            Err(error) => return Err(error.to_string()),
        }
    };
    let stdout = stdout_handle.join().unwrap_or_default();
    let stderr = stderr_handle.join().unwrap_or_default();
    if status.success() {
        on_progress(100);
        return Ok(());
    }
    Err(format_failure(
        job.binary,
        status,
        &format!("{stdout}\n{stderr}"),
    ))
}

fn apply_radv_llvm(command: &mut Command) {
    let current = std::env::var("RADV_DEBUG").unwrap_or_default();
    if current.split(',').any(|part| part.trim() == "llvm") {
        return;
    }
    let value = if current.trim().is_empty() {
        "llvm".to_owned()
    } else {
        format!("{current},llvm")
    };
    command.env("RADV_DEBUG", value);
}

fn read_pipe(pipe: Option<impl Read>) -> String {
    let mut buffer = String::new();
    if let Some(mut pipe) = pipe {
        let _ = pipe.read_to_string(&mut buffer);
    }
    buffer
}

fn read_progress(pipe: Option<impl Read>, percent: &AtomicU32) -> String {
    let Some(pipe) = pipe else {
        return String::new();
    };
    let mut text = String::new();
    for line in BufReader::new(pipe).lines() {
        let Ok(line) = line else {
            break;
        };
        text.push_str(&line);
        text.push('\n');
        if let Some(value) = parse_percent(&line) {
            percent.store(value, Ordering::Relaxed);
        }
    }
    text
}

fn parse_percent(line: &str) -> Option<u32> {
    let trimmed = line.trim().trim_end_matches('%').trim();
    let value: f32 = trimmed.parse().ok()?;
    if !(0.0..=100.0).contains(&value) {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Some(value.round() as u32)
}

fn describe_status(status: ExitStatus) -> String {
    if let Some(code) = status.code() {
        return code.to_string();
    }
    match status.signal() {
        Some(11) => "sinal: 11 (SIGSEGV)".to_owned(),
        Some(6) => "sinal: 6 (SIGABRT)".to_owned(),
        Some(9) => "sinal: 9 (SIGKILL)".to_owned(),
        Some(signal) => format!("sinal: {signal}"),
        None => "sinal".to_owned(),
    }
}

fn format_failure(binary: &Path, status: ExitStatus, detail: &str) -> String {
    let code = describe_status(status);
    let tail: String = detail
        .trim()
        .chars()
        .rev()
        .take(400)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    if tail.is_empty() {
        format!("realesrgan falhou ({code})\nbinário: {}", binary.display())
    } else {
        format!(
            "realesrgan falhou ({code})\nbinário: {}\n{tail}",
            binary.display()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::parse_percent;

    #[test]
    fn le_o_percentual_do_stdout() {
        assert_eq!(parse_percent("25.00%"), Some(25));
        assert_eq!(parse_percent(" 100 "), Some(100));
        assert_eq!(parse_percent("fopen failed"), None);
    }
}
