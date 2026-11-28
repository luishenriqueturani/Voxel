//! Relatório copiável da máquina e lista dos arquivos de log.

use std::fs;
use std::path::Path;

use serde::Serialize;
use tauri::State;
use voxel_hardware::{MachineReport, Vendor};

use crate::db::{CompatibilityRow, Database};
use crate::generate;
use crate::paths::AppPaths;

const TAIL_BYTES: usize = 8 * 1024;
const LOG_LIMIT: usize = 20;

/// Texto para colar numa issue e os arquivos recentes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticSnapshot {
    pub report: String,
    pub logs: Vec<LogFile>,
    pub logs_dir: String,
    pub debug_dir: String,
}

/// Um arquivo em `state/logs` ou `state/debug`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogFile {
    pub name: String,
    pub path: String,
    pub kind: String,
    pub tags: Vec<String>,
    pub bytes: u64,
}

/// Monta o retrato atual: hardware, backend, falhas e logs.
///
/// # Errors
///
/// Falha se o banco não puder ser lido.
pub fn snapshot(paths: &AppPaths, database: &Database) -> Result<DiagnosticSnapshot, String> {
    let logs_dir = paths.state.join("logs");
    let debug_dir = paths.state.join("debug");
    let logs = list_files(&logs_dir, &debug_dir);
    let choice = generate::backend_choice(database)?;
    let failures = database
        .compatibility_failures()
        .map_err(|error| error.to_string())?;
    Ok(DiagnosticSnapshot {
        report: render(&ReportParts {
            version: env!("CARGO_PKG_VERSION"),
            machine: &voxel_hardware::detect(),
            backend: &choice.current,
            recommended: choice.recommended.as_deref(),
            failures: &failures,
            logs_dir: &logs_dir,
            debug_dir: &debug_dir,
            logs: &logs,
        }),
        logs,
        logs_dir: logs_dir.display().to_string(),
        debug_dir: debug_dir.display().to_string(),
    })
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub fn diagnostic_snapshot(
    paths: State<'_, AppPaths>,
    database: State<'_, Database>,
) -> Result<DiagnosticSnapshot, String> {
    snapshot(&paths, &database)
}

struct ReportParts<'a> {
    version: &'a str,
    machine: &'a MachineReport,
    backend: &'a str,
    recommended: Option<&'a str>,
    failures: &'a [CompatibilityRow],
    logs_dir: &'a Path,
    debug_dir: &'a Path,
    logs: &'a [LogFile],
}

fn render(parts: &ReportParts<'_>) -> String {
    let mut text = format!(
        "Voxel — diagnóstico\nVersão: {}\nArquitetura: {}-{}\n\n",
        parts.version,
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    push_machine(&mut text, parts.machine);
    text.push_str("\nBackend de imagem: ");
    text.push_str(parts.backend);
    if let Some(recommended) = parts.recommended {
        text.push_str("\nRecomendado pelo setup: ");
        text.push_str(recommended);
    }
    text.push_str("\n\nCombinações que falharam:\n");
    if parts.failures.is_empty() {
        text.push_str("(nenhuma)\n");
    } else {
        for row in parts.failures {
            let _ = std::fmt::Write::write_fmt(
                &mut text,
                format_args!(
                    "- {} / {} / {}: {}\n",
                    row.model, row.backend, row.configuration, row.detail
                ),
            );
        }
    }
    text.push_str("\nPasta de logs: ");
    text.push_str(&parts.logs_dir.display().to_string());
    text.push_str("\nPasta de erros: ");
    text.push_str(&parts.debug_dir.display().to_string());
    text.push('\n');
    push_recent(&mut text, parts.logs);
    if let Some(app) = parts.logs.iter().find(|file| file.kind == "app") {
        let tail = tail_file(Path::new(&app.path), TAIL_BYTES);
        if !tail.is_empty() {
            text.push_str("\n--- log recente do aplicativo ---\n");
            text.push_str(&tail);
            if !tail.ends_with('\n') {
                text.push('\n');
            }
        }
    }
    if let Some(error) = parts.logs.iter().find(|file| file.kind == "error") {
        let excerpt = head_file(Path::new(&error.path), TAIL_BYTES);
        if !excerpt.is_empty() {
            text.push_str("\n--- último erro ---\n");
            text.push_str(&excerpt);
            if !excerpt.ends_with('\n') {
                text.push('\n');
            }
        }
    }
    text
}

fn push_machine(text: &mut String, machine: &MachineReport) {
    let _ = std::fmt::Write::write_fmt(
        text,
        format_args!(
            "Sistema: {} {}\nKernel: {}\nCPU: {} ({}c/{}t, AVX2={}, AVX512={})\nRAM: {} GiB ({} GiB disponíveis)\n",
            machine.os.name,
            machine.os.version,
            machine.os.kernel,
            machine.cpu.model,
            machine.cpu.physical_cores,
            machine.cpu.logical_cores,
            machine.cpu.avx2,
            machine.cpu.avx512,
            gib(machine.memory.total_bytes),
            gib(machine.memory.available_bytes),
        ),
    );
    if machine.gpus.is_empty() {
        text.push_str("GPU: (nenhuma detectada)\n");
    } else {
        for (index, gpu) in machine.gpus.iter().enumerate() {
            let _ = std::fmt::Write::write_fmt(
                text,
                format_args!(
                    "GPU {index}: {} ({})\n  VRAM: {} GiB\n  ISA: {}\n  Driver: {} {}\n",
                    gpu.name,
                    vendor_name(gpu.vendor),
                    gib(gpu.vram_bytes),
                    gpu.isa.as_deref().unwrap_or("—"),
                    gpu.driver_name,
                    gpu.driver_version
                ),
            );
        }
    }
    text.push_str("Drivers: ");
    if machine.os.drivers.is_empty() {
        text.push_str("(nenhum)\n");
    } else {
        let line = machine
            .os
            .drivers
            .iter()
            .map(|driver| format!("{} {}", driver.name, driver.version))
            .collect::<Vec<_>>()
            .join(", ");
        text.push_str(&line);
        text.push('\n');
    }
    text.push_str("ROCm: ");
    match machine.rocm_version.as_deref() {
        Some(version) if machine.rocm => {
            text.push_str(version);
            text.push('\n');
        }
        _ if machine.rocm => text.push_str("sim\n"),
        _ => text.push_str("não\n"),
    }
    text.push_str("CUDA: ");
    text.push_str(if machine.cuda { "sim\n" } else { "não\n" });
}

fn push_recent(text: &mut String, logs: &[LogFile]) {
    text.push_str("\nArquivos recentes:\n");
    if logs.is_empty() {
        text.push_str("(nenhum)\n");
        return;
    }
    for file in logs.iter().take(LOG_LIMIT) {
        let _ = std::fmt::Write::write_fmt(
            text,
            format_args!("- {} ({}, {} B)\n", file.name, file.kind, file.bytes),
        );
    }
}

fn vendor_name(vendor: Vendor) -> &'static str {
    match vendor {
        Vendor::Amd => "AMD",
        Vendor::Nvidia => "NVIDIA",
        Vendor::Intel => "Intel",
        Vendor::Other(_) => "outro",
    }
}

fn gib(bytes: u64) -> u64 {
    bytes / (1024 * 1024 * 1024)
}

fn is_log(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("log"))
}

fn tags_of(kind: &str, path: &Path) -> Vec<String> {
    if kind == "app" {
        return vec!["app".to_owned()];
    }
    let text = head_file(path, TAIL_BYTES);
    vec![voxel_logging::kind_from_log(&text).id().to_owned()]
}

fn list_files(logs_dir: &Path, debug_dir: &Path) -> Vec<LogFile> {
    let mut files = Vec::new();
    collect_dir(&mut files, logs_dir, "app", |name| {
        name.starts_with("voxel.") && is_log(name)
    });
    collect_dir(&mut files, debug_dir, "error", |name| {
        name.starts_with("erro_") && is_log(name)
    });
    files.sort_by(|left, right| right.path.cmp(&left.path));
    files.truncate(LOG_LIMIT);
    files
}

fn collect_dir(
    files: &mut Vec<LogFile>,
    directory: &Path,
    kind: &str,
    wanted: impl Fn(&str) -> bool,
) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !wanted(&name) {
            continue;
        }
        let bytes = fs::metadata(&path).map_or(0, |meta| meta.len());
        files.push(LogFile {
            name,
            path: path.display().to_string(),
            kind: kind.to_owned(),
            tags: tags_of(kind, &path),
            bytes,
        });
    }
}

fn tail_file(path: &Path, max_bytes: usize) -> String {
    let Ok(bytes) = fs::read(path) else {
        return String::new();
    };
    let start = bytes.len().saturating_sub(max_bytes);
    String::from_utf8_lossy(&bytes[start..]).into_owned()
}

fn head_file(path: &Path, max_bytes: usize) -> String {
    let Ok(bytes) = fs::read(path) else {
        return String::new();
    };
    let end = max_bytes.min(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{LogFile, ReportParts, list_files, render};
    use crate::db::CompatibilityRow;
    use voxel_hardware::{Cpu, DiskSpace, Gpu, MachineReport, Memory, OperatingSystem, Vendor};

    fn machine() -> MachineReport {
        MachineReport {
            os: OperatingSystem {
                name: "CachyOS".into(),
                id: "cachyos".into(),
                version: "2026".into(),
                kernel: "6.17.0".into(),
                drivers: vec![voxel_hardware::Driver {
                    name: "amdgpu".into(),
                    version: "Mesa 26".into(),
                }],
            },
            cpu: Cpu {
                model: "Ryzen".into(),
                physical_cores: 8,
                logical_cores: 16,
                avx2: true,
                avx512: false,
            },
            memory: Memory {
                total_bytes: 32 * 1024 * 1024 * 1024,
                available_bytes: 10 * 1024 * 1024 * 1024,
            },
            disk: DiskSpace {
                path: PathBuf::from("/data"),
                free_bytes: 100,
                total_bytes: 200,
            },
            gpus: vec![Gpu {
                vendor: Vendor::Amd,
                name: "Radeon RX 7600".into(),
                vram_bytes: 8 * 1024 * 1024 * 1024,
                device_id: 1,
                driver_name: "radv".into(),
                driver_version: "Mesa 26".into(),
                isa: Some("gfx1102".into()),
            }],
            rocm: true,
            rocm_version: Some("6.3".into()),
            cuda: false,
        }
    }

    #[test]
    fn o_relatorio_traz_hardware_backend_e_falhas() {
        let failures = [CompatibilityRow {
            model: "sd15".into(),
            backend: "rocm".into(),
            configuration: "default".into(),
            detail: "SIGSEGV 11".into(),
        }];
        let logs = [LogFile {
            name: "erro_1.log".into(),
            path: "/tmp/erro_1.log".into(),
            kind: "error".into(),
            tags: vec!["native-crash".into()],
            bytes: 12,
        }];
        let text = render(&ReportParts {
            version: "0.1.0",
            machine: &machine(),
            backend: "vulkan",
            recommended: Some("vulkan"),
            failures: &failures,
            logs_dir: Path::new("/state/logs"),
            debug_dir: Path::new("/state/debug"),
            logs: &logs,
        });
        assert!(text.contains("Versão: 0.1.0"));
        assert!(text.contains("Radeon RX 7600"));
        assert!(text.contains("ISA: gfx1102"));
        assert!(text.contains("Backend de imagem: vulkan"));
        assert!(text.contains("sd15 / rocm / default: SIGSEGV 11"));
        assert!(text.contains("ROCm: 6.3"));
    }

    #[test]
    fn lista_so_os_logs_do_aplicativo_e_dos_erros() {
        let root =
            std::env::temp_dir().join(format!("voxel-diag-{}-{}", std::process::id(), "lista"));
        let logs = root.join("logs");
        let debug = root.join("debug");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&logs).unwrap();
        fs::create_dir_all(&debug).unwrap();
        fs::write(logs.join("voxel.2026-11-28.log"), "info").unwrap();
        fs::write(logs.join("notes.txt"), "ignora").unwrap();
        fs::write(
            debug.join("erro_99.log"),
            "Classificação: out-of-memory\nSinal: —\n",
        )
        .unwrap();
        fs::write(debug.join("outro.log"), "ignora").unwrap();
        let files = list_files(&logs, &debug);
        let names: Vec<_> = files.iter().map(|file| file.name.as_str()).collect();
        assert!(names.contains(&"voxel.2026-11-28.log"));
        assert!(names.contains(&"erro_99.log"));
        assert_eq!(files.len(), 2);
        let app = files
            .iter()
            .find(|file| file.name.starts_with("voxel."))
            .expect("log do app");
        assert_eq!(app.tags, ["app"]);
        let error = files
            .iter()
            .find(|file| file.name.starts_with("erro_"))
            .expect("log de erro");
        assert_eq!(error.tags, ["out-of-memory"]);
        let _ = fs::remove_dir_all(&root);
    }
}
