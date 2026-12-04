use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use voxel_hardware::{
    ImageBackend, ProbeVerdict, device_for, generation_args, parse_devices, parse_probe_line,
};

const LIST_LIMIT: Duration = Duration::from_secs(30);
const GENERATE_LIMIT: Duration = Duration::from_mins(3);

/// Binários do stable-diffusion.cpp e o modelo da geração mínima.
#[derive(Debug, Clone, Default)]
pub struct SdBinaries {
    pub vulkan: Option<PathBuf>,
    pub rocm: Option<PathBuf>,
    pub cuda: Option<PathBuf>,
    pub cpu: Option<PathBuf>,
    pub model: Option<PathBuf>,
}

impl SdBinaries {
    #[must_use]
    pub fn for_backend(&self, backend: ImageBackend) -> Option<&Path> {
        match backend {
            ImageBackend::Vulkan => self.vulkan.as_deref(),
            ImageBackend::Rocm => self.rocm.as_deref(),
            ImageBackend::Cuda => self.cuda.as_deref(),
            ImageBackend::Cpu => self.cpu.as_deref(),
        }
    }
}

/// Procura os binários no ambiente e subindo a partir dos diretórios informados.
#[must_use]
pub fn discover_from(starts: &[PathBuf], env: impl Fn(&str) -> Option<String>) -> SdBinaries {
    let file = |key: &str, relative: &str| -> Option<PathBuf> {
        if let Some(path) = env(key) {
            let path = PathBuf::from(path);
            return path.is_file().then_some(path);
        }
        starts.iter().find_map(|start| find_up(start, relative))
    };
    SdBinaries {
        vulkan: file("VOXEL_SD_VULKAN", "workers/sdcpp/build/vulkan/bin/sd-cli"),
        rocm: file("VOXEL_SD_ROCM", "workers/sdcpp/build/hip/bin/sd-cli"),
        cuda: file("VOXEL_SD_CUDA", "workers/sdcpp/build/cuda/bin/sd-cli"),
        cpu: file("VOXEL_SD_CPU", "workers/sdcpp/build/cpu/bin/sd-cli"),
        model: file(
            "VOXEL_SD_MODEL",
            "models/sd15/v1-5-pruned-emaonly.safetensors",
        ),
    }
}

#[must_use]
pub fn discover() -> SdBinaries {
    let mut starts = Vec::new();
    if let Ok(current) = std::env::current_dir() {
        starts.push(current);
    }
    if let Ok(executable) = std::env::current_exe()
        && let Some(parent) = executable.parent()
    {
        starts.push(parent.to_owned());
    }
    let mut bins = discover_from(&starts, |key| std::env::var(key).ok());
    if let Ok(paths) = crate::paths::AppPaths::from_env() {
        adopt_installed(&mut bins, &paths.data);
    }
    share_cpu(&mut bins);
    bins
}

/// Preenche com o `sd-cli` instalado pelo setup, sem cobrir o do repositório.
pub fn adopt_installed(bins: &mut SdBinaries, data: &Path) {
    let fill = |slot: &mut Option<PathBuf>, id: &str| {
        if slot.is_none() {
            *slot = crate::engines::installed(data, id);
        }
    };
    fill(&mut bins.vulkan, "vulkan");
    fill(&mut bins.rocm, "rocm");
    fill(&mut bins.cpu, "cpu");
}

/// O pacote `Vulkan` também lista um dispositivo `CPU`.
pub fn share_cpu(bins: &mut SdBinaries) {
    if bins.cpu.is_none() {
        bins.cpu.clone_from(&bins.vulkan);
    }
}

/// Usa um SD 1.5 da biblioteca quando o caminho fixo do repositório não existe.
pub fn adopt_model(bins: &mut SdBinaries, dirs: &[PathBuf]) {
    if bins.model.as_ref().is_some_and(|path| path.is_file()) {
        return;
    }
    bins.model = dirs.iter().find_map(|dir| sd15_in(dir, 0));
}

fn sd15_in(dir: &Path, depth: u8) -> Option<PathBuf> {
    if depth > 6 {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    let mut nested = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            nested.push(path);
            continue;
        }
        if is_sd15_file(&path) {
            return Some(path);
        }
    }
    nested
        .into_iter()
        .find_map(|path| sd15_in(&path, depth + 1))
}

fn is_sd15_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    if lower.contains("lora") {
        return false;
    }
    if lower == "v1-5-pruned-emaonly.safetensors" {
        return true;
    }
    let Some(extension) = path.extension() else {
        return false;
    };
    if !extension.eq_ignore_ascii_case("safetensors") && !extension.eq_ignore_ascii_case("gguf") {
        return false;
    }
    voxel_models::family_of(path) == Some(voxel_models::ImageFamily::Sd15)
}

/// O pacote oficial carrega `libstable-diffusion.so` da própria pasta.
pub(crate) fn share_library(command: &mut Command, binary: &Path) {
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

/// Roda a geração mínima num processo próprio. O override de ISA não chega no filho.
#[must_use]
pub fn run_probe(binary: &Path, model: &Path, backend: ImageBackend, work: &Path) -> ProbeVerdict {
    run_probe_with(binary, model, backend, work, |_| {})
}

/// Igual a [`run_probe`], avisando cada fase da listagem e da geração.
#[must_use]
pub fn run_probe_with(
    binary: &Path,
    model: &Path,
    backend: ImageBackend,
    work: &Path,
    mut note: impl FnMut(&str),
) -> ProbeVerdict {
    if let Err(error) = std::fs::create_dir_all(work) {
        return ProbeVerdict::Failed(error.to_string());
    }
    note("devices");
    let listed = match command_output(
        binary,
        &["--list-devices".to_owned()],
        work,
        LIST_LIMIT,
        |_| {},
    ) {
        Ok(output) => output,
        Err(detail) => return ProbeVerdict::Failed(detail),
    };
    if !listed.status.success() {
        return ProbeVerdict::Failed(failure_detail(&listed));
    }
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&listed.stdout),
        String::from_utf8_lossy(&listed.stderr)
    );
    let Some(device) = device_for(backend, &parse_devices(&text)) else {
        return ProbeVerdict::Unavailable;
    };
    let output_path = work.join("output.png");
    let args = generation_args(model, &output_path, &device);
    note("model");
    let generated = match command_output(binary, &args, work, GENERATE_LIMIT, |line| {
        if let Some(parsed) = parse_probe_line(line) {
            note(&parsed);
        }
    }) {
        Ok(output) => output,
        Err(detail) => return ProbeVerdict::Failed(detail),
    };
    if !generated.status.success() {
        return ProbeVerdict::Failed(failure_detail(&generated));
    }
    match std::fs::read(&output_path) {
        Ok(bytes) if is_png(&bytes) => ProbeVerdict::Passed,
        Ok(_) => ProbeVerdict::Failed("a saída não é um png".to_owned()),
        Err(error) => ProbeVerdict::Failed(error.to_string()),
    }
}

/// Tira do filho as variáveis que fariam o `ROCm` anunciar outra ISA.
pub fn isolate(command: &mut Command) {
    command.env_remove("HSA_OVERRIDE_GFX_VERSION");
    command.env_remove("PYTORCH_ROCM_ARCH");
}

fn find_up(start: &Path, relative: &str) -> Option<PathBuf> {
    let mut current = Some(start);
    for _ in 0..8 {
        let dir = current?;
        let candidate = dir.join(relative);
        if candidate.is_file() {
            return Some(candidate);
        }
        current = dir.parent();
    }
    None
}

fn command_output(
    binary: &Path,
    args: &[String],
    work: &Path,
    limit: Duration,
    mut on_line: impl FnMut(&str),
) -> Result<Output, String> {
    let mut command = Command::new(binary);
    command
        .args(args)
        .current_dir(work)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    isolate(&mut command);
    share_library(&mut command, binary);
    let mut child = command.spawn().map_err(|error| error.to_string())?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let (tx, rx) = std::sync::mpsc::channel();
    let tx_err = tx.clone();
    let stdout_handle = std::thread::spawn(move || read_pipe_lines(stdout, &tx));
    let stderr_handle = std::thread::spawn(move || read_pipe_lines(stderr, &tx_err));
    let status = wait_for(&mut child, limit, &rx, &mut on_line)?;
    let stdout = stdout_handle.join().unwrap_or_default();
    let stderr = stderr_handle.join().unwrap_or_default();
    while let Ok(line) = rx.try_recv() {
        on_line(&line);
    }
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

fn read_pipe_lines(pipe: Option<impl Read>, tx: &std::sync::mpsc::Sender<String>) -> Vec<u8> {
    let mut buffer = Vec::new();
    let Some(mut pipe) = pipe else {
        return buffer;
    };
    let mut leftover = Vec::new();
    let mut chunk = [0_u8; 4096];
    loop {
        match pipe.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                buffer.extend_from_slice(&chunk[..n]);
                leftover.extend_from_slice(&chunk[..n]);
                flush_lines(&mut leftover, tx, false);
            }
        }
    }
    flush_lines(&mut leftover, tx, true);
    buffer
}

fn flush_lines(leftover: &mut Vec<u8>, tx: &std::sync::mpsc::Sender<String>, finish: bool) {
    let mut start = 0;
    for index in 0..leftover.len() {
        if leftover[index] == b'\n' || leftover[index] == b'\r' {
            if index > start {
                let _ = tx.send(String::from_utf8_lossy(&leftover[start..index]).into_owned());
            }
            start = index + 1;
        }
    }
    if finish {
        if start < leftover.len() {
            let _ = tx.send(String::from_utf8_lossy(&leftover[start..]).into_owned());
        }
        leftover.clear();
        return;
    }
    leftover.drain(..start);
}

fn wait_for(
    child: &mut std::process::Child,
    limit: Duration,
    lines: &std::sync::mpsc::Receiver<String>,
    on_line: &mut impl FnMut(&str),
) -> Result<std::process::ExitStatus, String> {
    let started = Instant::now();
    loop {
        while let Ok(line) = lines.try_recv() {
            on_line(&line);
        }
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) if started.elapsed() > limit => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("tempo esgotado".to_owned());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(error) => return Err(error.to_string()),
        }
    }
}

fn failure_detail(output: &Output) -> String {
    let code = output
        .status
        .code()
        .map_or_else(|| "sinal".to_owned(), |code| code.to_string());
    let stderr = String::from_utf8_lossy(&output.stderr);
    let tail: String = stderr
        .trim()
        .chars()
        .rev()
        .take(300)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    if tail.is_empty() {
        format!("saída {code}")
    } else {
        format!("saída {code}: {tail}")
    }
}

fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.len() > 1024
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, body).unwrap();
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&path, permissions).unwrap();
        path
    }

    #[test]
    fn o_filho_nao_herda_o_override_de_isa() {
        let mut command = Command::new("sh");
        command
            .arg("-c")
            .arg("printf %s \"$HSA_OVERRIDE_GFX_VERSION$PYTORCH_ROCM_ARCH\"")
            .env("HSA_OVERRIDE_GFX_VERSION", "11.0.0")
            .env("PYTORCH_ROCM_ARCH", "gfx1100");
        isolate(&mut command);
        let output = command.output().unwrap();
        assert_eq!(output.stdout, b"");
    }

    #[test]
    fn processo_isolado_exige_png_e_dispositivo() {
        let dir = std::env::temp_dir().join(format!("voxel-probe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ok = script(
            &dir,
            "ok",
            r#"#!/bin/sh
if [ "$1" = "--list-devices" ]; then
  printf 'Vulkan0\tGPU\n'
  exit 0
fi
printf 'loading model from modelo\n'
printf '|==== 2/4 - 1.50it/s\r'
prev=""
for arg in "$@"; do
  if [ "$prev" = "-o" ]; then
    printf '\x89PNG\r\n\x1a\n' > "$arg"
    dd if=/dev/zero bs=1100 count=1 >> "$arg" 2>/dev/null
  fi
  prev="$arg"
done
exit 0
"#,
        );
        let mut notes = Vec::new();
        let passed = run_probe_with(
            &ok,
            Path::new("modelo"),
            ImageBackend::Vulkan,
            &dir.join("ok-work"),
            |note| notes.push(note.to_owned()),
        );
        assert_eq!(passed, ProbeVerdict::Passed);
        assert!(notes.iter().any(|note| note == "devices"));
        assert!(notes.iter().any(|note| note == "model"));
        assert!(notes.iter().any(|note| note == "sample:2/4"));

        let missing = script(
            &dir,
            "missing",
            "#!/bin/sh\nprintf 'CPU\\tCPU\\n'\nexit 0\n",
        );
        let unavailable = run_probe(
            &missing,
            Path::new("modelo"),
            ImageBackend::Vulkan,
            &dir.join("missing-work"),
        );
        assert_eq!(unavailable, ProbeVerdict::Unavailable);

        let broken = script(
            &dir,
            "broken",
            "#!/bin/sh\nif [ \"$1\" = \"--list-devices\" ]; then printf 'Vulkan0\\tGPU\\n'; exit 0; fi\necho quebrou >&2\nexit 134\n",
        );
        let failed = run_probe(
            &broken,
            Path::new("modelo"),
            ImageBackend::Vulkan,
            &dir.join("broken-work"),
        );
        assert!(matches!(failed, ProbeVerdict::Failed(detail) if detail.contains("quebrou")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn descobre_o_binario_subindo_diretorios_ou_pelo_ambiente() {
        let root = std::env::temp_dir().join(format!("voxel-discover-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let binary = root.join("workers/sdcpp/build/vulkan/bin");
        std::fs::create_dir_all(&binary).unwrap();
        std::fs::write(binary.join("sd-cli"), "x").unwrap();
        let nested = root.join("apps/desktop");
        std::fs::create_dir_all(&nested).unwrap();
        let found = discover_from(&[nested], |_| None);
        assert_eq!(
            found.vulkan.as_deref(),
            Some(binary.join("sd-cli").as_path())
        );
        assert!(found.model.is_none());

        let forced = discover_from(&[], |key| {
            (key == "VOXEL_SD_MODEL").then(|| binary.join("sd-cli").display().to_string())
        });
        assert!(forced.model.is_some());
        assert!(forced.vulkan.is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn o_sd15_da_biblioteca_entra_no_lugar_do_caminho_fixo() {
        let root = std::env::temp_dir().join(format!("voxel-sd15-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let model = root.join("hub").join("alguem").join("sd15");
        std::fs::create_dir_all(&model).unwrap();
        let file = model.join("v1-5-pruned-emaonly.safetensors");
        std::fs::write(&file, "pesos").unwrap();
        std::fs::write(model.join("lora.safetensors"), "lora").unwrap();
        let mut bins = SdBinaries::default();
        adopt_model(&mut bins, std::slice::from_ref(&root));
        assert_eq!(bins.model.as_deref(), Some(file.as_path()));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn o_motor_oficial_enxerga_as_bibliotecas_ao_lado() {
        let dir = std::env::temp_dir().join(format!("voxel-libpath-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("libstable-diffusion.so"), "").unwrap();
        let binary = dir.join("sd-cli");
        std::fs::write(&binary, "").unwrap();
        let mut command = Command::new("sh");
        command.arg("-c").arg("printf %s \"$LD_LIBRARY_PATH\"");
        share_library(&mut command, &binary);
        let output = command.output().unwrap();
        let expected = std::env::var("LD_LIBRARY_PATH").map_or_else(
            |_| dir.display().to_string(),
            |old| format!("{}:{old}", dir.display()),
        );
        assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "gera uma imagem real com o VAE em fp16"]
    fn cada_backend_presente_gera_um_png() {
        let bins = discover();
        let model = bins.model.clone().expect("modelo sd15");
        let work = std::env::temp_dir().join("voxel-probe-real");
        let mut ran = 0;
        for backend in [ImageBackend::Vulkan, ImageBackend::Rocm, ImageBackend::Cpu] {
            let Some(binary) = bins.for_backend(backend) else {
                continue;
            };
            ran += 1;
            let verdict = run_probe(binary, &model, backend, &work.join(backend.id()));
            assert_eq!(verdict, ProbeVerdict::Passed, "{backend:?}");
        }
        assert!(ran >= 1, "nenhum binário encontrado");
    }
}
