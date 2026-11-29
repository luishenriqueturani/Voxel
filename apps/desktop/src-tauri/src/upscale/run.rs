use std::io::{BufRead, BufReader, Read};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use voxel_imaging::{
    command_args, finish_upscale, looks_like_blank, looks_like_corrupt, looks_like_crash,
    looks_like_oom, prepare_input, reencode_as_png, temp_work_with, tile_count_for, tiles_for_path,
};
use voxel_models::Catalog;

use crate::live_job::LiveJobs;
use crate::probe::isolate;

const SINGLE_LIMIT: Duration = Duration::from_mins(10);
const FOLDER_LIMIT: Duration = Duration::from_mins(30);
const NONE: u32 = u32::MAX;
const GPU_SPAN: u32 = 90;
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
                std::thread::sleep(Duration::from_millis(400));
            }
            Err(error) => return Err(error),
        }
    }
    if looks_like_blank(&last) {
        return Err(with_detail(BLACK_OUTPUT, &last));
    }
    if looks_like_corrupt(&last) {
        return Err(with_detail(BAD_OUTPUT, &last));
    }
    if looks_like_oom(&last) {
        return Err(with_detail(HEAVY_OUTPUT, &last));
    }
    if looks_like_crash(&last) {
        return Err(with_detail(GPU_CRASH, &last));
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
    apply_gpu_env(&mut command);
    let mut child = command.spawn().map_err(|error| error.to_string())?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let percent = Arc::new(AtomicU32::new(NONE));
    let stdout_progress = Arc::clone(&percent);
    let stderr_progress = Arc::clone(&percent);
    let stdout_handle = std::thread::spawn(move || read_progress(stdout, &stdout_progress));
    let stderr_handle = std::thread::spawn(move || read_progress(stderr, &stderr_progress));
    let tiles = tile_count_for(job.input, job.tile);
    let started = Instant::now();
    let status = loop {
        if jobs.stopped() {
            let _ = child.kill();
            let _ = child.wait();
            return Err("cancelado".to_owned());
        }
        on_progress(shown_progress(
            percent.load(Ordering::Relaxed),
            tiles,
            started.elapsed(),
        ));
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

/// O LLVM do RADV não entra em build de release: imprime o aviso, reduz as filas
/// (`queueT=0`) e depois de alguns passes a GPU cai em SIGSEGV em qualquer escala.
fn apply_gpu_env(command: &mut Command) {
    command.env("MESA_SHADER_CACHE_DISABLE", "1");
    match strip_llvm_debug(&std::env::var("RADV_DEBUG").unwrap_or_default()) {
        Some(value) => {
            command.env("RADV_DEBUG", value);
        }
        None => {
            command.env_remove("RADV_DEBUG");
        }
    }
}

fn strip_llvm_debug(current: &str) -> Option<String> {
    let filtered: Vec<&str> = current
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty() && *part != "llvm")
        .collect();
    if filtered.is_empty() {
        None
    } else {
        Some(filtered.join(","))
    }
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

/// O binário escreve `25.00%` no stderr a cada tile (`fprintf(stderr, "%.2f%%\\n", ...)`).
fn parse_percent(text: &str) -> Option<u32> {
    let mut best = None;
    for token in text.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '%')) {
        let Some(number) = token.strip_suffix('%') else {
            continue;
        };
        if number.is_empty() {
            continue;
        }
        let Ok(value) = number.parse::<f32>() else {
            continue;
        };
        if (0.0..=100.0).contains(&value) {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            {
                best = Some(value.round() as u32);
            }
        }
    }
    best
}

/// O ncnn imprime `i / n * 100` depois do tile `i` (0-based). Contamos o tile acabado
/// e deixamos folga para gravar o PNG.
fn from_realesrgan(reported: u32, tiles: u32) -> u32 {
    let tiles = tiles.max(1);
    let index = reported.saturating_mul(tiles).saturating_add(50) / 100;
    let completed = index.saturating_add(1).min(tiles);
    completed.saturating_mul(GPU_SPAN) / tiles
}

fn busy_estimate(elapsed: Duration) -> u32 {
    let capped = elapsed.min(Duration::from_mins(1));
    let ms = u32::try_from(capped.as_millis()).unwrap_or(60_000);
    ms.saturating_mul(6).div_ceil(1000).min(75)
}

fn shown_progress(raw: u32, tiles: u32, elapsed: Duration) -> u32 {
    if raw == NONE {
        if tiles <= 1 {
            return busy_estimate(elapsed);
        }
        return 0;
    }
    from_realesrgan(raw, tiles)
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

fn with_detail(message: &str, detail: &str) -> String {
    let tail = detail.trim();
    if tail.is_empty() || tail == message {
        return message.to_owned();
    }
    format!("{message}\n{tail}")
}

fn format_failure(binary: &Path, status: ExitStatus, detail: &str) -> String {
    let code = describe_status(status);
    let tail: String = detail
        .trim()
        .chars()
        .rev()
        .take(800)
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
    use std::io::Cursor;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    use super::{
        GPU_CRASH, NONE, from_realesrgan, parse_percent, read_progress, shown_progress,
        strip_llvm_debug, with_detail,
    };

    #[test]
    fn le_o_percentual_do_stderr() {
        assert_eq!(parse_percent("25.00%"), Some(25));
        assert_eq!(parse_percent("0.00%"), Some(0));
        assert_eq!(parse_percent("16.67%"), Some(17));
        assert_eq!(parse_percent("100.00%"), Some(100));
        assert_eq!(
            parse_percent("[0 AMD Radeon RX 7600 (RADV NAVI33)]  queueC=2[8]"),
            None
        );
        assert_eq!(parse_percent("fopen failed"), None);
        let percent = AtomicU32::new(NONE);
        let text = read_progress(
            Some(Cursor::new("[0 AMD]\n0.00%\n25.00%\n50.00%\n")),
            &percent,
        );
        assert!(text.contains("25.00%"));
        assert_eq!(percent.load(Ordering::Relaxed), 50);
    }

    #[test]
    fn o_percentual_conta_o_tile_acabado() {
        assert_eq!(from_realesrgan(0, 1), 90);
        assert_eq!(from_realesrgan(0, 4), 22);
        assert_eq!(from_realesrgan(75, 4), 90);
        assert_eq!(shown_progress(NONE, 1, Duration::from_secs(2)), 12);
        assert_eq!(shown_progress(NONE, 12, Duration::from_secs(2)), 0);
        assert_eq!(shown_progress(0, 1, Duration::from_secs(2)), 90);
        assert!(
            with_detail(GPU_CRASH, "realesrgan falhou (sinal: 11 (SIGSEGV))").contains("SIGSEGV")
        );
        assert_eq!(strip_llvm_debug("llvm"), None);
        assert_eq!(strip_llvm_debug("hang,llvm"), Some("hang".to_owned()));
        assert_eq!(strip_llvm_debug(""), None);
    }
}
