use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use voxel_protocol::{Img2ImgRequest, InpaintRequest, Txt2ImgRequest};

use crate::args::{self, DECODE_FALLBACKS, DecodeFallback};
use crate::cli::{self, spawn};

pub(crate) use crate::cli::listed_device;

/// Processo em andamento, para o cancelamento matar o filho na hora.
#[derive(Debug, Default)]
pub struct Running {
    pub cancel: AtomicBool,
    pid: Mutex<Option<u32>>,
}

impl Running {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
        if let Ok(slot) = self.pid.lock()
            && let Some(pid) = *slot
        {
            crate::group::kill(pid);
        }
    }

    pub(crate) fn remember(&self, pid: u32) {
        if let Ok(mut slot) = self.pid.lock() {
            *slot = Some(pid);
        }
    }

    pub(crate) fn clear(&self) {
        if let Ok(mut slot) = self.pid.lock() {
            *slot = None;
        }
    }

    #[cfg(test)]
    fn has_process(&self) -> bool {
        self.pid.lock().is_ok_and(|slot| slot.is_some())
    }
}

/// Gera a imagem. Se o processo morrer com o latente já no disco, só o decode é refeito.
///
/// # Errors
///
/// Falha se o binário, o dispositivo ou a imagem não existirem.
pub fn txt2img(
    binary: &Path,
    model: &Path,
    backend: &str,
    request: &Txt2ImgRequest,
    running: &Running,
    on_progress: impl FnMut(i64, i64, Option<PathBuf>) + Send + 'static,
) -> Result<PathBuf, String> {
    let output = PathBuf::from(&request.output_path);
    let device = listed_device(binary, backend)?;
    let work = work_for(&output, &request.job_id, device)?;
    let arguments = args::txt2img_args(model, &work.output, &work.preview, &work.device, request);
    finish(binary, model, &work, &arguments, running, on_progress)
}

/// Varia uma imagem já pronta. A intensidade vem em `--strength`.
///
/// # Errors
///
/// Falha se a origem, o binário ou a imagem resultante não existirem.
pub fn img2img(
    binary: &Path,
    model: &Path,
    backend: &str,
    request: &Img2ImgRequest,
    running: &Running,
    on_progress: impl FnMut(i64, i64, Option<PathBuf>) + Send + 'static,
) -> Result<PathBuf, String> {
    if !Path::new(&request.image_path).is_file() {
        return Err("imagem de origem ausente".to_owned());
    }
    let output = PathBuf::from(&request.output_path);
    let device = listed_device(binary, backend)?;
    let work = work_for(&output, &request.job_id, device)?;
    let arguments = args::img2img_args(model, &work.output, &work.preview, &work.device, request);
    finish(binary, model, &work, &arguments, running, on_progress)
}

/// Recria só a área branca da máscara.
///
/// # Errors
///
/// Falha se a origem, a máscara, o binário ou a imagem resultante não existirem.
pub fn inpaint(
    binary: &Path,
    model: &Path,
    backend: &str,
    request: &InpaintRequest,
    running: &Running,
    on_progress: impl FnMut(i64, i64, Option<PathBuf>) + Send + 'static,
) -> Result<PathBuf, String> {
    if !Path::new(&request.image_path).is_file() {
        return Err("imagem de origem ausente".to_owned());
    }
    if !Path::new(&request.mask_path).is_file() {
        return Err("máscara ausente".to_owned());
    }
    let output = PathBuf::from(&request.output_path);
    let device = listed_device(binary, backend)?;
    let work = work_for(&output, &request.job_id, device)?;
    let arguments = args::inpaint_args(model, &work.output, &work.preview, &work.device, request);
    finish(binary, model, &work, &arguments, running, on_progress)
}

struct Work {
    output: PathBuf,
    preview: PathBuf,
    latent: PathBuf,
    device: String,
}

fn work_for(output: &Path, job_id: &str, device: String) -> Result<Work, String> {
    let (output, preview, latent) = prepare(output, job_id)?;
    Ok(Work {
        output,
        preview,
        latent,
        device,
    })
}

fn prepare(output: &Path, job_id: &str) -> Result<(PathBuf, PathBuf, PathBuf), String> {
    if let Some(parent) = output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let work = output.parent().unwrap_or(Path::new(".")).to_path_buf();
    let preview = work.join(format!("{job_id}.preview.png"));
    let latent = work.join(format!("{job_id}.latent"));
    Ok((output.to_path_buf(), preview, latent))
}

fn finish(
    binary: &Path,
    model: &Path,
    work: &Work,
    arguments: &[String],
    running: &Running,
    mut on_progress: impl FnMut(i64, i64, Option<PathBuf>) + Send + 'static,
) -> Result<PathBuf, String> {
    on_progress(1, 0, None);
    crate::peft::prepare(model, &running.cancel)?;
    let status = spawn(
        binary,
        arguments,
        &[("VOXEL_LATENT_OUT", work.latent.to_str().unwrap_or_default())],
        running,
        &work.preview,
        on_progress,
    )?;
    if status.success() && is_png(&work.output) {
        crate::lora_log::write_sidecar(&work.output, &status.ignored_loras);
        return Ok(work.output.clone());
    }
    if running.cancel.load(Ordering::Relaxed) {
        return Err("cancelado".to_owned());
    }
    if !work.latent.is_file() {
        cli::persist_log(&work.latent, &status.detail);
        return Err(status.detail);
    }
    let decoded = decode_saved(
        binary,
        model,
        &work.output,
        &work.device,
        &work.latent,
        running,
    )?;
    crate::lora_log::write_sidecar(&work.output, &status.ignored_loras);
    Ok(decoded)
}

/// Decodifica um latente já gravado, na ordem de fallback.
///
/// # Errors
///
/// Falha se nenhum decode produzir um PNG.
pub fn decode_saved(
    binary: &Path,
    model: &Path,
    output: &Path,
    device: &str,
    latent: &Path,
    running: &Running,
) -> Result<PathBuf, String> {
    let mut last = "o decode do latente falhou".to_owned();
    for fallback in DECODE_FALLBACKS {
        let decoded = decode_once(binary, model, output, device, latent, *fallback, running)?;
        if decoded.success() && is_png(output) {
            return Ok(output.to_path_buf());
        }
        last.clone_from(&decoded.detail);
        if running.cancel.load(Ordering::Relaxed) {
            return Err("cancelado".to_owned());
        }
    }
    cli::persist_log(latent, &last);
    Err(last)
}

fn decode_once(
    binary: &Path,
    model: &Path,
    output: &Path,
    device: &str,
    latent: &Path,
    fallback: DecodeFallback,
    running: &Running,
) -> Result<cli::Finished, String> {
    let args = args::decode_args(model, output, device, fallback);
    spawn(
        binary,
        &args,
        &[("VOXEL_LATENT_IN", latent.to_str().unwrap_or_default())],
        running,
        Path::new(""),
        |_, _, _| {},
    )
}

fn is_png(path: &Path) -> bool {
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.len() > 1024
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;
    use voxel_protocol::Txt2ImgRequest;

    fn unique_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "voxel-sdcpp-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn script(dir: &Path, body: &str) -> PathBuf {
        let path = dir.join("sd-cli");
        std::fs::write(&path, body).unwrap();
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&path, permissions).unwrap();
        path
    }

    fn request(output: &Path) -> Txt2ImgRequest {
        Txt2ImgRequest {
            job_id: "job".to_owned(),
            prompt: "um quadrado".to_owned(),
            negative_prompt: None,
            model_id: "sd15".to_owned(),
            output_path: output.display().to_string(),
            steps: 2,
            width: 512,
            height: 512,
            seed: 1,
            cfg_scale: None,
            circular: None,
        }
    }

    #[test]
    fn publica_o_passo_e_grava_o_png() {
        let dir = unique_dir("ok");
        let binary = script(
            &dir,
            r#"#!/bin/sh
if [ "$1" = "--list-devices" ]; then printf 'Vulkan0\tGPU\n'; exit 0; fi
prev=""
for arg in "$@"; do
  if [ "$prev" = "--preview-path" ]; then
    printf '\x89PNG\r\n\x1a\n' > "$arg"
    dd if=/dev/zero bs=64 count=1 >> "$arg" 2>/dev/null
  fi
  if [ "$prev" = "-o" ]; then
    printf '\x89PNG\r\n\x1a\n' > "$arg"
    dd if=/dev/zero bs=1100 count=1 >> "$arg" 2>/dev/null
  fi
  prev="$arg"
done
printf '\r1/2 - 1.00it/s'
exit 0
"#,
        );
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let recorded = std::sync::Arc::clone(&seen);
        let output = dir.join("out.png");
        let path = txt2img(
            &binary,
            Path::new("modelo"),
            "vulkan",
            &request(&output),
            &Running::default(),
            move |step, total, preview| {
                recorded
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .push((step, total, preview.is_some()));
            },
        )
        .unwrap();
        assert_eq!(path, output);
        let seen = seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert!(seen.contains(&(1, 0, false)));
        assert!(seen.contains(&(1, 2, true)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn o_latente_gravado_pula_o_denoising() {
        let dir = unique_dir("latent");
        let binary = script(
            &dir,
            r#"#!/bin/sh
if [ "$1" = "--list-devices" ]; then printf 'Vulkan0\tGPU\n'; exit 0; fi
if [ -n "$VOXEL_LATENT_IN" ]; then
  printf '%s' "$*" > "$VOXEL_LATENT_IN.seen"
  prev=""
  for arg in "$@"; do
    if [ "$prev" = "-o" ]; then
      printf '\x89PNG\r\n\x1a\n' > "$arg"
      dd if=/dev/zero bs=1100 count=1 >> "$arg" 2>/dev/null
    fi
    prev="$arg"
  done
  exit 0
fi
printf latente > "$VOXEL_LATENT_OUT"
exit 134
"#,
        );
        let output = dir.join("out.png");
        txt2img(
            &binary,
            Path::new("modelo"),
            "vulkan",
            &request(&output),
            &Running::default(),
            |_, _, _| {},
        )
        .unwrap();
        let seen = std::fs::read_to_string(dir.join("job.latent.seen")).unwrap();
        assert!(seen.contains("--vae-tiling"));
        assert!(!seen.contains("um quadrado"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancelar_interrompe_a_espera() {
        let dir = unique_dir("cancel");
        let binary = script(
            &dir,
            "#!/bin/sh\nif [ \"$1\" = \"--list-devices\" ]; then printf 'Vulkan0\\tGPU\\n'; exit 0; fi\nexec sleep 30\n",
        );
        let running = Arc::new(Running::default());
        let flag = Arc::clone(&running);
        thread::spawn(move || {
            let deadline = std::time::Instant::now() + Duration::from_secs(2);
            while !flag.has_process() {
                if std::time::Instant::now() >= deadline {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
            flag.cancel();
        });
        let error = txt2img(
            &binary,
            Path::new("modelo"),
            "vulkan",
            &request(&dir.join("out.png")),
            &running,
            |_, _, _| {},
        )
        .unwrap_err();
        assert_eq!(error, "cancelado");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_falha_traz_codigo_sinal_e_o_banner_da_gpu() {
        let dir = unique_dir("ggml");
        let binary = script(
            &dir,
            r#"#!/bin/sh
if [ "$1" = "--list-devices" ]; then printf 'Vulkan0\tGPU\n'; exit 0; fi
printf 'ggml_cuda_init: found 1 ROCm devices (Total VRAM: 8176 MiB):\n' >&2
printf '  Device 0: AMD Radeon RX 7600, gfx1102 (0x1102), VMM: no, Wave Size: 32, VRAM: 8176 MiB\n' >&2
kill -ABRT $$
"#,
        );
        let error = txt2img(
            &binary,
            Path::new("modelo"),
            "vulkan",
            &request(&dir.join("out.png")),
            &Running::default(),
            |_, _, _| {},
        )
        .unwrap_err();
        assert!(error.contains("ggml_cuda_init"));
        assert!(error.contains("sinal: 6 (SIGABRT)"));
        assert!(error.contains("--- stderr ---"));
        assert!(error.contains("sd-cli falhou"));
        let log = dir.join("job.sd-cli.log");
        let saved = std::fs::read_to_string(&log).unwrap();
        assert!(saved.contains("ggml_cuda_init"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
