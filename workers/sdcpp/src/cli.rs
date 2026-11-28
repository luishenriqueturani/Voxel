//! Executa o `sd-cli` e formata a falha com código, sinal, stdout e stderr.

use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use crate::args;
use crate::run::Running;

const TAIL: usize = 16_384;

pub(crate) struct Finished {
    pub code: Option<i32>,
    pub signal: Option<i32>,
    pub detail: String,
}

impl Finished {
    pub(crate) fn success(&self) -> bool {
        self.code == Some(0)
    }
}

pub(crate) fn listed_device(binary: &Path, backend: &str) -> Result<String, String> {
    let output = Command::new(binary)
        .arg("--list-devices")
        .env_remove("HSA_OVERRIDE_GFX_VERSION")
        .env_remove("PYTORCH_ROCM_ARCH")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|error| error.to_string())?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}\n{stderr}");
    if let Some(device) = args::device_for(backend, &args::parse_devices(&combined)) {
        return Ok(device);
    }
    let finished = Finished {
        code: output.status.code(),
        signal: unix_signal(output.status),
        detail: String::new(),
    };
    Err(format_failure(
        binary,
        &["--list-devices".to_owned()],
        &finished,
        &stdout,
        &stderr,
    ))
}

pub(crate) fn persist_log(marker: &Path, detail: &str) {
    if detail.is_empty() {
        return;
    }
    let _ = std::fs::write(marker.with_extension("sd-cli.log"), detail);
}

pub(crate) fn spawn(
    binary: &Path,
    args: &[String],
    env: &[(&str, &str)],
    running: &Running,
    preview: &Path,
    on_progress: &mut impl FnMut(i64, i64, Option<PathBuf>),
) -> Result<Finished, String> {
    if running.cancel.load(std::sync::atomic::Ordering::Relaxed) {
        return Err("cancelado".to_owned());
    }
    let mut command = Command::new(binary);
    command
        .args(args)
        .env_remove("HSA_OVERRIDE_GFX_VERSION")
        .env_remove("PYTORCH_ROCM_ARCH")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in env {
        command.env(key, value);
    }
    let mut child = command.spawn().map_err(|error| error.to_string())?;
    running.remember(child.id());
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let logged = Arc::new(Mutex::new(String::new()));
    let stderr_log = Arc::clone(&logged);
    let stderr_thread = thread::spawn(move || {
        if let Some(stderr) = stderr {
            let mut reader = BufReader::new(stderr);
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap_or(0) > 0 {
                if let Ok(mut slot) = stderr_log.lock() {
                    push_tail(&mut slot, &line);
                }
                line.clear();
            }
        }
    });
    let mut stdout_tail = String::new();
    if let Some(stdout) = stdout {
        read_progress(stdout, running, preview, on_progress, &mut stdout_tail);
    }
    let status = child.wait().map_err(|error| error.to_string())?;
    running.clear();
    let _ = stderr_thread.join();
    let stderr_text = logged
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let finished = Finished {
        code: status.code(),
        signal: unix_signal(status),
        detail: String::new(),
    };
    let detail = format_failure(binary, args, &finished, &stdout_tail, &stderr_text);
    Ok(Finished { detail, ..finished })
}

fn read_progress(
    stdout: impl Read,
    running: &Running,
    preview: &Path,
    on_progress: &mut impl FnMut(i64, i64, Option<PathBuf>),
    stdout_tail: &mut String,
) {
    let mut reader = BufReader::new(stdout);
    let mut pending = String::new();
    let mut buffer = [0_u8; 256];
    loop {
        if running.cancel.load(std::sync::atomic::Ordering::Relaxed) {
            running.cancel();
            break;
        }
        let read = reader.read(&mut buffer).unwrap_or(0);
        if read == 0 {
            break;
        }
        let chunk = String::from_utf8_lossy(&buffer[..read]);
        pending.push_str(&chunk);
        push_tail(stdout_tail, &chunk);
        if let Some((step, total)) = args::parse_progress(&pending) {
            let preview_path = preview.is_file().then(|| preview.to_path_buf());
            on_progress(step, total, preview_path);
            pending.clear();
        }
    }
}

fn format_failure(
    binary: &Path,
    args: &[String],
    finished: &Finished,
    stdout: &str,
    stderr: &str,
) -> String {
    let mut text = String::from("sd-cli falhou\n");
    text.push_str("código: ");
    text.push_str(&display_code(finished.code));
    text.push('\n');
    text.push_str("sinal: ");
    text.push_str(&display_signal(finished.signal));
    text.push('\n');
    text.push_str("binário: ");
    text.push_str(&binary.display().to_string());
    text.push('\n');
    text.push_str("argumentos:");
    for arg in args {
        text.push(' ');
        text.push_str(&clip(arg, 240));
    }
    text.push('\n');
    push_stream(&mut text, "stdout", stdout);
    push_stream(&mut text, "stderr", stderr);
    text
}

fn push_stream(text: &mut String, name: &str, body: &str) {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return;
    }
    text.push_str("--- ");
    text.push_str(name);
    text.push_str(" ---\n");
    text.push_str(trimmed);
    text.push('\n');
}

fn push_tail(slot: &mut String, chunk: &str) {
    slot.push_str(chunk);
    if slot.len() <= TAIL {
        return;
    }
    let overflow = slot.len() - TAIL / 2;
    let at = slot
        .char_indices()
        .map(|(index, _)| index)
        .find(|index| *index >= overflow)
        .unwrap_or(0);
    slot.drain(..at);
}

fn clip(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        return value.to_owned();
    }
    let clipped: String = value.chars().take(max).collect();
    format!("{clipped}…")
}

fn display_code(code: Option<i32>) -> String {
    code.map_or_else(|| "—".to_owned(), |value| value.to_string())
}

fn display_signal(signal: Option<i32>) -> String {
    match signal {
        None => "—".to_owned(),
        Some(6) => "6 (SIGABRT)".to_owned(),
        Some(7) => "7 (SIGBUS)".to_owned(),
        Some(8) => "8 (SIGFPE)".to_owned(),
        Some(9) => "9 (SIGKILL)".to_owned(),
        Some(11) => "11 (SIGSEGV)".to_owned(),
        Some(15) => "15 (SIGTERM)".to_owned(),
        Some(value) => value.to_string(),
    }
}

fn unix_signal(status: ExitStatus) -> Option<i32> {
    #[cfg(unix)]
    {
        std::os::unix::process::ExitStatusExt::signal(&status)
    }
    #[cfg(not(unix))]
    {
        let _ = status;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn script(dir: &Path, body: &str) -> PathBuf {
        let path = dir.join("sd-cli");
        std::fs::write(&path, body).unwrap();
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&path, permissions).unwrap();
        path
    }

    #[test]
    fn o_list_devices_no_stderr_ainda_escolhe_o_rocm() {
        let dir = std::env::temp_dir().join(format!("voxel-cli-stderr-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let binary = script(
            &dir,
            "#!/bin/sh\necho 'ggml_cuda_init: found 1 ROCm devices' >&2\nprintf 'ROCm0\\tAMD\\n' >&2\nexit 0\n",
        );
        let device = listed_device(&binary, "rocm").unwrap();
        assert_eq!(device, "ROCm0");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn o_list_devices_que_cai_traz_o_banner_da_gpu() {
        let dir = std::env::temp_dir().join(format!("voxel-cli-fail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let binary = script(
            &dir,
            "#!/bin/sh\necho 'ggml_cuda_init: found 1 ROCm devices (Total VRAM: 8176 MiB):' >&2\nexit 1\n",
        );
        let error = listed_device(&binary, "rocm").unwrap_err();
        assert!(error.contains("ggml_cuda_init"));
        assert!(error.contains("código: 1"));
        assert!(error.contains("--- stderr ---"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn formata_sinal_abort() {
        let finished = Finished {
            code: None,
            signal: Some(6),
            detail: String::new(),
        };
        let text = format_failure(
            Path::new("/opt/sd-cli"),
            &["-p".to_owned(), "um".to_owned()],
            &finished,
            "",
            "ggml_cuda_init: found 1 ROCm devices\n",
        );
        assert!(text.contains("sinal: 6 (SIGABRT)"));
        assert!(text.contains("ggml_cuda_init"));
        assert!(text.contains("binário: /opt/sd-cli"));
    }
}
