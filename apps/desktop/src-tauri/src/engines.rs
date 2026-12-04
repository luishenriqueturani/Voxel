//! Instala o `sd-cli` oficial quando a máquina não tem o binário do repositório.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use voxel_hardware::{MachineReport, Vendor};

const TAG: &str = "master-1187-5fdf590";
const BASE: &str =
    "https://github.com/leejet/stable-diffusion.cpp/releases/download/master-1187-5fdf590";
const VULKAN_ZIP: &str = "sd-master-5fdf590-bin-Linux-Ubuntu-26.04-x86_64-vulkan.zip";
const ROCM_ZIP: &str = "sd-master-5fdf590-bin-Linux-Ubuntu-24.04-x86_64-rocm-10.1.0.zip";
const LIST_LIMIT: Duration = Duration::from_secs(20);

struct Package {
    id: &'static str,
    label: &'static str,
    file: &'static str,
    need_bytes: u64,
}

const VULKAN: Package = Package {
    id: "vulkan",
    label: "Vulkan",
    file: VULKAN_ZIP,
    need_bytes: 400_000_000,
};

const ROCM: Package = Package {
    id: "rocm",
    label: "ROCm",
    file: ROCM_ZIP,
    need_bytes: 2_500_000_000,
};

/// O que o setup conseguiu deixar pronto e o que não baixou.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct EngineReport {
    pub failed: Vec<(String, String)>,
}

impl EngineReport {
    /// Linha da boas-vindas. `bins` já inclui o que a descoberta encontrou.
    #[must_use]
    pub fn summary(&self, names: &[&str], has_model: bool) -> String {
        let mut parts = Vec::new();
        if names.is_empty() {
            parts.push("nenhum motor instalado".to_owned());
        } else {
            parts.push(format!("{} prontos", names.join(", ")));
        }
        for (id, error) in &self.failed {
            parts.push(format!("{id} não instalou: {error}"));
        }
        if !has_model {
            parts.push("Falta um modelo SD 1.5 para o teste".to_owned());
        }
        parts.join(". ")
    }
}

/// Pacotes que esta máquina precisa. `CPU` sai do próprio pacote `Vulkan`.
#[must_use]
pub fn package_ids(machine: &MachineReport) -> Vec<&'static str> {
    let mut ids = vec!["vulkan"];
    let amd = machine.gpus.iter().any(|gpu| gpu.vendor == Vendor::Amd);
    if amd && machine.rocm {
        ids.push("rocm");
    }
    ids
}

/// `sd-cli` já extraído deste lançamento, com a biblioteca ao lado.
#[must_use]
pub fn installed(data: &Path, id: &str) -> Option<PathBuf> {
    let dir = data.join("engines").join(id);
    let binary = dir.join("sd-cli");
    let ready = binary.is_file()
        && dir.join("libstable-diffusion.so").is_file()
        && fs::read_to_string(dir.join("release"))
            .ok()
            .is_some_and(|text| text.trim() == TAG);
    ready.then_some(binary)
}

/// Baixa o que falta e troca a cópia que não chega a listar dispositivos.
pub fn ensure(
    data: &Path,
    machine: &MachineReport,
    mut located: impl FnMut(&str) -> Option<PathBuf>,
    mut note: impl FnMut(&str),
) -> EngineReport {
    let mut report = EngineReport::default();
    for id in package_ids(machine) {
        let Some(package) = package(id) else {
            continue;
        };
        if let Some(path) = located(id)
            && launches(&path).is_ok()
        {
            note(&format!("{} já responde", package.label));
            continue;
        }
        if let Err(error) = refresh(data, machine, &package, &mut note) {
            report.failed.push((package.label.to_owned(), clip(&error)));
        }
    }
    report
}

fn package(id: &str) -> Option<Package> {
    match id {
        "vulkan" => Some(VULKAN),
        "rocm" => Some(ROCM),
        _ => None,
    }
}

fn refresh(
    data: &Path,
    machine: &MachineReport,
    package: &Package,
    note: &mut impl FnMut(&str),
) -> Result<(), String> {
    if machine.disk.free_bytes < package.need_bytes {
        return Err("pouco espaço em disco".to_owned());
    }
    let dest = data.join("engines").join(package.id);
    let _ = fs::remove_dir_all(&dest);
    note(&format!("baixando {}", package.label));
    let root = data.join("engines");
    fs::create_dir_all(&root).map_err(|error| error.to_string())?;
    let archive = root.join(format!(".{}.zip", package.id));
    download(&archive_url(package.file), &archive, package.label, note)?;
    let staging = root.join(format!(".{}.partial", package.id));
    let _ = fs::remove_dir_all(&staging);
    extract(&archive, &staging)?;
    place(package, &staging, &dest)?;
    let _ = fs::remove_dir_all(&staging);
    let _ = fs::remove_file(&archive);
    let binary = dest.join("sd-cli");
    launches(&binary)
}

fn place(package: &Package, staging: &Path, dest: &Path) -> Result<(), String> {
    let cli = find_cli(staging)
        .ok_or_else(|| format!("o pacote de {} não trouxe o sd-cli", package.label))?;
    let home = cli
        .parent()
        .ok_or_else(|| "pacote sem pasta".to_owned())?
        .to_path_buf();
    if !home.join("libstable-diffusion.so").is_file() {
        return Err(format!(
            "o pacote de {} não trouxe as bibliotecas",
            package.label
        ));
    }
    let mut permissions = fs::metadata(&cli)
        .map_err(|error| error.to_string())?
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&cli, permissions).map_err(|error| error.to_string())?;
    fs::write(home.join("release"), TAG).map_err(|error| error.to_string())?;
    let _ = fs::remove_dir_all(dest);
    if home == dest {
        return Ok(());
    }
    fs::rename(&home, dest).map_err(|error| error.to_string())
}

fn find_cli(dir: &Path) -> Option<PathBuf> {
    find_named(dir, "sd-cli", 0)
}

fn find_named(dir: &Path, name: &str, depth: u8) -> Option<PathBuf> {
    let direct = dir.join(name);
    if direct.is_file() {
        return Some(direct);
    }
    if depth >= 4 {
        return None;
    }
    fs::read_dir(dir).ok()?.flatten().find_map(|entry| {
        let path = entry.path();
        path.is_dir()
            .then(|| find_named(&path, name, depth + 1))
            .flatten()
    })
}

fn archive_url(file: &str) -> String {
    format!("{BASE}/{file}")
}

fn download(
    url: &str,
    dest: &Path,
    label: &str,
    note: &mut impl FnMut(&str),
) -> Result<(), String> {
    let client = reqwest::blocking::Client::builder()
        .user_agent("voxel")
        .timeout(Duration::from_mins(10))
        .build()
        .map_err(|error| error.to_string())?;
    let mut response = client
        .get(url)
        .send()
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?;
    let total = response.content_length().unwrap_or(0);
    let mut file = File::create(dest).map_err(|error| error.to_string())?;
    let mut got = 0_u64;
    let mut last_mb = 0_u64;
    let mut buf = vec![0_u8; 64 * 1024];
    loop {
        let read = response.read(&mut buf).map_err(|error| error.to_string())?;
        if read == 0 {
            break;
        }
        file.write_all(&buf[..read])
            .map_err(|error| error.to_string())?;
        got += u64::try_from(read).unwrap_or(0);
        let mb = got / 1_000_000;
        if mb != last_mb {
            last_mb = mb;
            note(&progress(label, got, total));
        }
    }
    file.flush().map_err(|error| error.to_string())
}

fn progress(label: &str, got: u64, total: u64) -> String {
    let done = got / 1_000_000;
    if total == 0 {
        return format!("{label} {done} MB");
    }
    format!("{label} {done}/{} MB", total / 1_000_000)
}

fn extract(archive: &Path, dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|error| error.to_string())?;
    if tool(
        "unzip",
        &[
            "-o",
            "-q",
            &archive.display().to_string(),
            "-d",
            &dest.display().to_string(),
        ],
    ) || tool(
        "python3",
        &[
            "-m",
            "zipfile",
            "-e",
            &archive.display().to_string(),
            &dest.display().to_string(),
        ],
    ) {
        return Ok(());
    }
    Err("não achei unzip nem python3 para abrir o pacote".to_owned())
}

fn tool(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn launches(binary: &Path) -> Result<(), String> {
    let mut command = Command::new(binary);
    command
        .arg("--list-devices")
        .env_remove("HSA_OVERRIDE_GFX_VERSION")
        .env_remove("PYTORCH_ROCM_ARCH")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = binary.parent()
        && dir.join("libstable-diffusion.so").is_file()
    {
        command.env("LD_LIBRARY_PATH", dir);
    }
    let mut child = command.spawn().map_err(|error| error.to_string())?;
    let started = Instant::now();
    loop {
        if started.elapsed() > LIST_LIMIT {
            let _ = child.kill();
            return Err("não respondeu".to_owned());
        }
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(_)) => {
                let mut detail = String::new();
                if let Some(mut stderr) = child.stderr.take() {
                    let _ = stderr.read_to_string(&mut detail);
                }
                let detail = detail.trim();
                if detail.is_empty() {
                    return Err("não listou os dispositivos".to_owned());
                }
                return Err(clip(detail));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(error) => return Err(error.to_string()),
        }
    }
}

fn clip(text: &str) -> String {
    let mut out: String = text.chars().take(180).collect();
    if text.chars().count() > 180 {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;
    use voxel_hardware::{Cpu, DiskSpace, Gpu, Memory, OperatingSystem};

    fn machine(vendor: Vendor, rocm: bool, free: u64) -> MachineReport {
        MachineReport {
            os: OperatingSystem {
                name: "test".to_owned(),
                id: "test".to_owned(),
                version: "0".to_owned(),
                kernel: "0".to_owned(),
                drivers: Vec::new(),
            },
            cpu: Cpu {
                model: "test".to_owned(),
                physical_cores: 1,
                logical_cores: 1,
                avx2: true,
                avx512: false,
            },
            memory: Memory {
                total_bytes: 1,
                available_bytes: 1,
            },
            disk: DiskSpace {
                path: PathBuf::from("/tmp"),
                free_bytes: free,
                total_bytes: free,
            },
            gpus: vec![Gpu {
                vendor,
                name: "gpu".to_owned(),
                vram_bytes: 1,
                device_id: 1,
                driver_name: "radv".to_owned(),
                driver_version: "1".to_owned(),
                isa: Some("gfx1102".to_owned()),
            }],
            rocm,
            rocm_version: None,
            cuda: false,
        }
    }

    #[test]
    fn amd_com_rocm_pede_os_dois_pacotes() {
        let report = machine(Vendor::Amd, true, 9_000_000_000);
        assert_eq!(package_ids(&report), ["vulkan", "rocm"]);
        let nvidia = machine(Vendor::Nvidia, false, 9_000_000_000);
        assert_eq!(package_ids(&nvidia), ["vulkan"]);
    }

    #[test]
    fn so_conta_como_instalado_com_biblioteca_e_lancamento() {
        let root = std::env::temp_dir().join(format!("voxel-engine-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dir = root.join("engines").join("vulkan");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("sd-cli"), "x").unwrap();
        assert!(installed(&root, "vulkan").is_none());
        fs::write(dir.join("libstable-diffusion.so"), "").unwrap();
        fs::write(dir.join("release"), format!("{TAG}\n")).unwrap();
        assert_eq!(
            installed(&root, "vulkan").as_deref(),
            Some(dir.join("sd-cli").as_path())
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn nao_baixa_de_novo_quando_o_binario_responde() {
        let data = std::env::temp_dir().join(format!("voxel-engine-skip-{}", std::process::id()));
        let _ = fs::remove_dir_all(&data);
        fs::create_dir_all(&data).unwrap();
        let binary = data.join("sd-cli");
        fs::write(
            &binary,
            "#!/bin/sh\nif [ \"$1\" = \"--list-devices\" ]; then exit 0; fi\nexit 1\n",
        )
        .unwrap();
        let mut permissions = fs::metadata(&binary).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&binary, permissions).unwrap();
        let report = ensure(
            &data,
            &machine(Vendor::Amd, true, 9_000_000_000),
            |_| Some(binary.clone()),
            |_| {},
        );
        assert!(report.failed.is_empty());
        assert!(!data.join("engines").exists());
        let _ = fs::remove_dir_all(&data);
    }

    #[test]
    fn acha_o_sd_cli_dentro_de_build_bin() {
        let root = std::env::temp_dir().join(format!("voxel-rocm-zip-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let bin = root.join("build").join("bin");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join("sd-cli"), "x").unwrap();
        assert_eq!(
            find_cli(&root).as_deref(),
            Some(bin.join("sd-cli").as_path())
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn o_resumo_cita_o_modelo_que_falta() {
        let report = EngineReport {
            failed: vec![("ROCm".to_owned(), "pouco espaço em disco".to_owned())],
        };
        let text = report.summary(&["Vulkan", "CPU"], false);
        assert!(text.contains("Vulkan, CPU prontos"));
        assert!(text.contains("ROCm não instalou"));
        assert!(text.contains("SD 1.5"));
    }
}
