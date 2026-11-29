//! Checagens locais: família do arquivo vs preset, backend vs binário, parecer no log.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use voxel_hardware::MachineReport;
use voxel_models::{ImageFamily, family_of};

use crate::db::Database;
use crate::debug_log;
use crate::paths::AppPaths;
use crate::probe::{SdBinaries, discover};

use super::{backend_choice, resolve_model};

/// Resultado da inspeção, sem chamar o `sd-cli`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelCheck {
    pub family: Option<String>,
    pub available_backends: Vec<String>,
    pub backend_missing: bool,
    pub advice: Option<String>,
}

/// Lê o arquivo, a família e os binários presentes.
///
/// # Errors
///
/// Falha se o modelo não estiver na pasta.
pub fn inspect(
    database: &Database,
    paths: &AppPaths,
    model_id: &str,
    family: &str,
    backend: &str,
) -> Result<ModelCheck, String> {
    let bins = discover();
    let folders = crate::models::libraries(paths, database);
    let model = resolve_model(&folders, model_id, &bins)?;
    let chosen = if backend.is_empty() {
        backend_choice(database)?.current
    } else {
        backend.to_owned()
    };
    Ok(check(&model, family, &chosen, &bins))
}

#[must_use]
pub fn check(model: &Path, family: &str, backend: &str, bins: &SdBinaries) -> ModelCheck {
    let disk = family_of(model);
    let available = available_backends(bins);
    let backend_missing = super::binary_for(bins, backend).is_none();
    let advice = refuse_message(model, family, backend, bins);
    ModelCheck {
        family: disk.map(ImageFamily::as_str).map(str::to_owned),
        available_backends: available,
        backend_missing,
        advice,
    }
}

/// Classifica a falha e grava o log com o parecer local e a consulta.
#[must_use]
pub fn remember_fail(
    paths: &AppPaths,
    error: &str,
    model_id: &str,
    backend: &str,
    model: &Path,
    family: &str,
) -> String {
    let notes = failure_notes(
        error,
        model,
        family,
        backend,
        &discover(),
        &voxel_hardware::detect(),
    );
    debug_log::remember_generation(paths, error, model_id, backend, notes)
}

/// Recusa o pedido quando a família ou o binário não batem. `Ok` segue para o worker.
///
/// # Errors
///
/// Família divergente ou backend sem `sd-cli`.
pub fn refuse(model: &Path, family: &str, backend: &str, bins: &SdBinaries) -> Result<(), String> {
    match refuse_message(model, family, backend, bins) {
        Some(message) => Err(message),
        None => Ok(()),
    }
}

/// Linhas `configuração` e `consulta` gravadas no log da falha.
#[must_use]
pub fn failure_notes(
    error: &str,
    model: &Path,
    family: &str,
    backend: &str,
    bins: &SdBinaries,
    machine: &MachineReport,
) -> BTreeMap<String, String> {
    let mut notes = BTreeMap::new();
    let configuration = configuration_note(error, model, family, backend, bins);
    let search = if configuration == "ok" {
        search_query(machine, backend, error)
    } else {
        String::new()
    };
    notes.insert("configuração".to_owned(), configuration);
    if !search.is_empty() {
        notes.insert("consulta".to_owned(), search);
    }
    notes
}

#[must_use]
pub fn search_query(machine: &MachineReport, backend: &str, log: &str) -> String {
    let mut tokens = Vec::new();
    if !backend.is_empty() {
        tokens.push(backend.to_owned());
    }
    if machine.rocm {
        tokens.push("ROCm".to_owned());
    }
    if let Some(version) = &machine.rocm_version {
        tokens.push(version.clone());
    }
    if !machine.os.id.is_empty() {
        tokens.push(machine.os.id.clone());
    }
    if let Some(gpu) = machine.gpus.iter().max_by_key(|gpu| gpu.vram_bytes) {
        tokens.push(gpu.name.clone());
        if let Some(isa) = &gpu.isa {
            tokens.push(isa.clone());
        }
    }
    if let Some(signal) = signal_token(log) {
        tokens.push(signal);
    }
    let lower = log.to_ascii_lowercase();
    if lower.contains("libamdhip64") {
        tokens.push("libamdhip64".to_owned());
    }
    if lower.contains("hip-runtime") {
        tokens.push("hip-runtime-amd".to_owned());
    }
    tokens.into_iter().take(12).collect::<Vec<_>>().join(" ")
}

fn refuse_message(model: &Path, family: &str, backend: &str, bins: &SdBinaries) -> Option<String> {
    if let Some(message) = family_mismatch(model, family) {
        return Some(message);
    }
    if super::binary_for(bins, backend).is_none() {
        return Some(backend_message(backend, bins));
    }
    None
}

fn family_mismatch(model: &Path, family: &str) -> Option<String> {
    let wanted = ImageFamily::from_id(family)?;
    let disk = family_of(model)?;
    if disk == wanted {
        return None;
    }
    Some(format!(
        "Este arquivo é {}. O preset está como {}. Os flags da outra família não servem. \
         Corrija a família e gere de novo.",
        disk.label(),
        wanted.label()
    ))
}

fn configuration_note(
    error: &str,
    model: &Path,
    family: &str,
    backend: &str,
    bins: &SdBinaries,
) -> String {
    if let Some(message) = refuse_message(model, family, backend, bins) {
        return message;
    }
    if let Some(message) = parts_message(error) {
        return message;
    }
    "ok".to_owned()
}

fn parts_message(error: &str) -> Option<String> {
    let first = error.lines().next()?;
    if first.contains("Faltam na pasta") || first.contains("é um LoRA") {
        return Some(first.to_owned());
    }
    None
}

fn backend_message(backend: &str, bins: &SdBinaries) -> String {
    let available = available_backends(bins);
    if available.is_empty() {
        return format!(
            "O backend {backend} foi escolhido, mas o sd-cli correspondente não está neste computador."
        );
    }
    format!(
        "O backend {backend} foi escolhido, mas o sd-cli correspondente não está neste computador. \
         Disponíveis: {}.",
        available.join(", ")
    )
}

fn available_backends(bins: &SdBinaries) -> Vec<String> {
    let mut found = Vec::new();
    if bins.vulkan.is_some() {
        found.push("vulkan".to_owned());
    }
    if bins.rocm.is_some() {
        found.push("rocm".to_owned());
    }
    if bins.cuda.is_some() {
        found.push("cuda".to_owned());
    }
    if bins.cpu.is_some() {
        found.push("cpu".to_owned());
    }
    found
}

fn signal_token(log: &str) -> Option<String> {
    if log.contains("SIGSEGV") || log.contains("sinal: 11") {
        return Some("SIGSEGV".to_owned());
    }
    if log.contains("SIGABRT") || log.contains("sinal: 6") {
        return Some("SIGABRT".to_owned());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{check, failure_notes, refuse, search_query};
    use crate::probe::SdBinaries;
    use std::path::Path;
    use voxel_hardware::{Cpu, DiskSpace, Gpu, MachineReport, Memory, OperatingSystem, Vendor};
    use voxel_models::ImageFamily;

    fn bins(rocm: bool, vulkan: bool) -> SdBinaries {
        SdBinaries {
            vulkan: vulkan.then(|| std::path::PathBuf::from("/tmp/sd-vulkan")),
            rocm: rocm.then(|| std::path::PathBuf::from("/tmp/sd-rocm")),
            cuda: None,
            cpu: Some(std::path::PathBuf::from("/tmp/sd-cpu")),
            model: None,
        }
    }

    fn write_gguf(path: &std::path::Path, architecture: &str) {
        let mut data = b"GGUF".to_vec();
        data.extend_from_slice(&3_u32.to_le_bytes());
        data.extend_from_slice(&0_u64.to_le_bytes());
        data.extend_from_slice(&1_u64.to_le_bytes());
        let len = architecture.len() as u64;
        data.extend_from_slice(&("general.architecture".len() as u64).to_le_bytes());
        data.extend_from_slice(b"general.architecture");
        data.extend_from_slice(&8_u32.to_le_bytes());
        data.extend_from_slice(&len.to_le_bytes());
        data.extend_from_slice(architecture.as_bytes());
        std::fs::write(path, data).unwrap();
    }

    fn machine() -> MachineReport {
        MachineReport {
            os: OperatingSystem {
                name: "CachyOS".to_owned(),
                id: "cachyos".to_owned(),
                version: String::new(),
                kernel: String::new(),
                drivers: Vec::new(),
            },
            cpu: Cpu {
                model: String::new(),
                physical_cores: 1,
                logical_cores: 1,
                avx2: true,
                avx512: false,
            },
            memory: Memory {
                total_bytes: 0,
                available_bytes: 0,
            },
            disk: DiskSpace {
                path: std::path::PathBuf::from("/"),
                free_bytes: 0,
                total_bytes: 0,
            },
            gpus: vec![Gpu {
                vendor: Vendor::Amd,
                name: "AMD Radeon RX 7600".to_owned(),
                vram_bytes: 8 * 1024 * 1024 * 1024,
                device_id: 0,
                driver_name: String::new(),
                driver_version: String::new(),
                isa: Some("gfx1102".to_owned()),
            }],
            rocm: true,
            rocm_version: Some("10.1".to_owned()),
            cuda: false,
        }
    }

    #[test]
    fn o_qwen_com_preset_flux_e_recusado() {
        let root = std::env::temp_dir().join(format!("voxel-check-qwen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let gguf = root.join("qwen.gguf");
        write_gguf(&gguf, "qwen_image21");
        let bins = bins(true, true);
        let found = check(&gguf, "flux", "vulkan", &bins);
        assert_eq!(found.family.as_deref(), Some(ImageFamily::Qwen.as_str()));
        assert!(!found.backend_missing);
        let error = refuse(&gguf, "flux", "vulkan", &bins).unwrap_err();
        assert!(error.contains("Qwen Image"));
        assert!(error.contains("Flux"));
        assert!(refuse(&gguf, "qwen", "vulkan", &bins).is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn o_rocm_sem_binario_pede_o_que_existe() {
        let root = std::env::temp_dir().join(format!("voxel-check-rocm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("sd15.safetensors");
        std::fs::write(&file, "peso").unwrap();
        let error = refuse(&file, "", "rocm", &bins(false, true)).unwrap_err();
        assert!(error.contains("rocm"));
        assert!(error.contains("vulkan"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn o_segfault_com_lora_no_stdout_fica_ok() {
        let notes = failure_notes(
            "protocolo: 500 Internal Server Error: sd-cli falhou\n\
             sinal: 11 (SIGSEGV)\n\
             apply lora at runtime\n",
            Path::new("/mnt/LLMs/hub/chatrlabs/omni/lora.safetensors"),
            "qwen",
            "rocm",
            &bins(true, true),
            &machine(),
        );
        assert_eq!(notes.get("configuração").map(String::as_str), Some("ok"));
        assert!(
            notes
                .get("consulta")
                .is_some_and(|query| query.contains("SIGSEGV"))
        );
    }

    #[test]
    fn a_consulta_junta_gpu_isa_e_sinal() {
        let query = search_query(
            &machine(),
            "rocm",
            "sinal: 11 (SIGSEGV)\n--- stderr ---\nlibamdhip64.so",
        );
        assert!(query.contains("rocm"));
        assert!(query.contains("cachyos"));
        assert!(query.contains("RX 7600"));
        assert!(query.contains("gfx1102"));
        assert!(query.contains("SIGSEGV"));
        assert!(query.contains("libamdhip64"));
        assert!(!query.contains("um gato"));
    }
}
