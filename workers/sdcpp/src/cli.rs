//! Executa o `sd-cli` e formata a falha com código, sinal, stdout e stderr.

use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use crate::args;
use crate::lora_log::LoraScan;
use crate::run::Running;

const TAIL: usize = 16_384;

pub(crate) struct Finished {
    pub code: Option<i32>,
    pub signal: Option<i32>,
    pub detail: String,
    pub ignored_loras: Vec<String>,
}

impl Finished {
    pub(crate) fn success(&self) -> bool {
        self.code == Some(0)
    }
}

pub(crate) fn listed_device(binary: &Path, backend: &str) -> Result<String, String> {
    let mut command = Command::new(binary);
    command
        .arg("--list-devices")
        .env_remove("HSA_OVERRIDE_GFX_VERSION")
        .env_remove("PYTORCH_ROCM_ARCH")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    library_env(&mut command, binary);
    let output = output_with_retry(&mut command)?;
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
        ignored_loras: Vec::new(),
    };
    Err(format_failure(
        binary,
        &["--list-devices".to_owned()],
        &finished,
        &stdout,
        &stderr,
    ))
}

fn output_with_retry(command: &mut Command) -> Result<std::process::Output, String> {
    let mut last = String::from("não foi possível iniciar o processo");
    for _ in 0..5 {
        match command.output() {
            Ok(output) => return Ok(output),
            Err(error) if error.raw_os_error() == Some(26) => {
                last = error.to_string();
                thread::sleep(std::time::Duration::from_millis(20));
            }
            Err(error) => return Err(error.to_string()),
        }
    }
    Err(last)
}

pub(crate) fn persist_log(marker: &Path, detail: &str) {
    if detail.is_empty() {
        return;
    }
    let _ = std::fs::write(marker.with_extension("sd-cli.log"), detail);
}

type ProgressFn = Box<dyn FnMut(i64, i64, Option<PathBuf>) + Send>;

struct ProgressSink {
    callback: Mutex<ProgressFn>,
    last_phase: AtomicI64,
    sampling: AtomicBool,
}

impl ProgressSink {
    fn new(callback: impl FnMut(i64, i64, Option<PathBuf>) + Send + 'static) -> Arc<Self> {
        Arc::new(Self {
            callback: Mutex::new(Box::new(callback)),
            last_phase: AtomicI64::new(0),
            sampling: AtomicBool::new(false),
        })
    }

    fn phase(&self, step: i64) {
        if self.sampling.load(Ordering::Relaxed) {
            return;
        }
        let prev = self.last_phase.load(Ordering::Relaxed);
        if step <= prev {
            return;
        }
        self.last_phase.store(step, Ordering::Relaxed);
        self.emit(step, 0, None);
    }

    fn sample(&self, step: i64, total: i64, preview: Option<PathBuf>) {
        self.sampling.store(true, Ordering::Relaxed);
        self.emit(step, total, preview);
    }

    fn emit(&self, step: i64, total: i64, preview: Option<PathBuf>) {
        let mut callback = self.callback.lock().unwrap_or_else(PoisonError::into_inner);
        callback(step, total, preview);
    }
}

pub(crate) fn spawn(
    binary: &Path,
    args: &[String],
    env: &[(&str, &str)],
    running: &Running,
    preview: &Path,
    on_progress: impl FnMut(i64, i64, Option<PathBuf>) + Send + 'static,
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
    library_env(&mut command, binary);
    crate::group::isolate(&mut command);
    let mut child = crate::group::spawn(&mut command)?;
    let pgid = child.id();
    running.remember(pgid);
    let guard = crate::group::Guard::new(pgid);
    let stop_watch = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let watching = Arc::clone(&stop_watch);
    let group_watch = thread::spawn(move || {
        while !watching.load(std::sync::atomic::Ordering::Relaxed) {
            if crate::group::leader_finished(pgid) {
                crate::group::kill(pgid);
                return;
            }
            thread::sleep(std::time::Duration::from_millis(50));
        }
    });
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let logged = Arc::new(Mutex::new(String::new()));
    let stderr_log = Arc::clone(&logged);
    let sink = ProgressSink::new(on_progress);
    sink.phase(1);
    let stderr_sink = Arc::clone(&sink);
    let stderr_thread = thread::spawn(move || {
        if let Some(stderr) = stderr {
            let mut reader = BufReader::new(stderr);
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap_or(0) > 0 {
                if let Some(phase) = args::parse_load_phase(&line) {
                    stderr_sink.phase(phase.step());
                }
                if let Ok(mut slot) = stderr_log.lock() {
                    push_tail(&mut slot, &line);
                }
                line.clear();
            }
        }
    });
    let mut stdout_tail = String::new();
    let mut scan = LoraScan::default();
    let saved = if let Some(stdout) = stdout {
        read_progress(stdout, running, preview, &sink, &mut stdout_tail, &mut scan)
    } else {
        false
    };
    stop_watch.store(true, std::sync::atomic::Ordering::Relaxed);
    // O PNG já está no disco. O destrutor do ROCm segura a VRAM por minutos e,
    // se o worker morrer antes, o grupo do `sd-cli` fica órfão. Mata agora.
    drop(guard);
    let status = child.wait().map_err(|error| error.to_string())?;
    let _ = group_watch.join();
    running.clear();
    let _ = stderr_thread.join();
    let stderr_text = logged
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let finished = Finished {
        code: if saved { Some(0) } else { status.code() },
        signal: if saved { None } else { unix_signal(status) },
        detail: String::new(),
        ignored_loras: scan.ignored,
    };
    let detail = format_failure(binary, args, &finished, &stdout_tail, &stderr_text);
    Ok(Finished { detail, ..finished })
}

fn image_was_saved(text: &str) -> bool {
    text.contains("save result image") && text.contains("(success)")
}

fn read_progress(
    stdout: impl Read,
    running: &Running,
    preview: &Path,
    sink: &ProgressSink,
    stdout_tail: &mut String,
    scan: &mut LoraScan,
) -> bool {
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
        scan.push(&chunk);
        if image_was_saved(stdout_tail) {
            return true;
        }
        if let Some(phase) = args::parse_load_phase(&pending) {
            sink.phase(phase.step());
        }
        if let Some((step, total)) = args::parse_progress(&pending) {
            let preview_path = preview.is_file().then(|| preview.to_path_buf());
            sink.sample(step, total, preview_path);
            pending.clear();
        }
    }
    false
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

fn library_env(command: &mut Command, binary: &Path) {
    let Some(dir) = binary.parent() else {
        return;
    };
    if !dir.join("libstable-diffusion.so").is_file() {
        return;
    }
    let dir = dir.to_string_lossy().into_owned();
    let value =
        std::env::var("LD_LIBRARY_PATH").map_or_else(|_| dir.clone(), |old| format!("{dir}:{old}"));
    command.env("LD_LIBRARY_PATH", value);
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
    fn o_segfault_mata_o_neto_do_grupo() {
        use std::path::Path;
        use std::time::{Duration, Instant};

        use crate::run::Running;

        let dir = std::env::temp_dir().join(format!(
            "voxel-cli-tree-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let neto = dir.join("neto.pid");
        let neto_path = neto.display().to_string();
        let binary = script(
            &dir,
            r#"#!/bin/sh
sleep 30 >/dev/null 2>&1 &
echo $! > "$VOXEL_NETO"
kill -SEGV $$
"#,
        );
        let running = Running::default();
        let finished = spawn(
            &binary,
            &[],
            &[("VOXEL_NETO", neto_path.as_str())],
            &running,
            &dir.join("preview.png"),
            |_, _, _| {},
        )
        .unwrap();
        assert_eq!(finished.signal, Some(11));
        let pid: u32 = std::fs::read_to_string(&neto)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while Path::new(&format!("/proc/{pid}")).exists() {
            assert!(
                Instant::now() < deadline,
                "o neto {pid} ainda está vivo depois do SIGSEGV"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_imagem_salva_mata_o_sd_cli_sem_esperar_o_destrutor() {
        use std::time::{Duration, Instant};

        use crate::run::Running;

        let dir = std::env::temp_dir().join(format!(
            "voxel-cli-save-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let marker = dir.join("destrutor");
        let binary = script(
            &dir,
            &format!(
                "#!/bin/sh\necho \"[I] save result image 0 to '/tmp/x.png' (success)\"\nsleep 30\ntouch '{}'\n",
                marker.display()
            ),
        );
        let running = Running::default();
        let started = Instant::now();
        let finished = spawn(
            &binary,
            &[],
            &[],
            &running,
            &dir.join("preview.png"),
            |_, _, _| {},
        )
        .unwrap();
        assert!(started.elapsed() < Duration::from_secs(3));
        assert_eq!(finished.code, Some(0));
        assert!(finished.signal.is_none());
        assert!(!marker.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn formata_sinal_abort() {
        let finished = Finished {
            code: None,
            signal: Some(6),
            detail: String::new(),
            ignored_loras: Vec::new(),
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
