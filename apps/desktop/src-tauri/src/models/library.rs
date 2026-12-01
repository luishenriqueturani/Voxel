use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::Serialize;
use voxel_hardware::{Vendor, detect};
use voxel_models::{
    Catalog, Compatibility, GpuVendor, MachineFacts, Reason, compatibility, estimate_by_size,
    inspect_file,
};

use super::package_store;

/// Modelo do catálogo ou importado, com o selo desta máquina.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedModel {
    pub id: String,
    pub name: String,
    pub license: String,
    pub bytes: u64,
    pub filename: String,
    pub installed: bool,
    pub catalog: bool,
    pub compatibility: &'static str,
    pub reason: Option<ListedReason>,
    pub architecture: Option<String>,
    pub kind: String,
    pub path: Option<String>,
}

/// Motivo traduzível do selo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedReason {
    pub code: &'static str,
    pub required_bytes: Option<u64>,
    pub available_bytes: Option<u64>,
    pub proven_bytes: Option<u64>,
}

/// Lê a máquina atual para o selo.
#[must_use]
pub fn current_facts() -> MachineFacts {
    let report = detect();
    let gpu = report.gpus.iter().max_by_key(|gpu| gpu.vram_bytes);
    MachineFacts {
        vram_bytes: gpu.map_or(0, |gpu| gpu.vram_bytes),
        ram_bytes: report.memory.total_bytes,
        vendor: gpu.and_then(|gpu| match gpu.vendor {
            Vendor::Amd => Some(GpuVendor::Amd),
            Vendor::Nvidia => Some(GpuVendor::Nvidia),
            Vendor::Intel => Some(GpuVendor::Intel),
            Vendor::Other(_) => None,
        }),
        vulkan: gpu.is_some(),
        rocm: report.rocm,
        cuda: report.cuda,
    }
}

/// Lista o catálogo e os arquivos das pastas de modelos.
///
/// # Errors
///
/// Falha se o catálogo ou a pasta não puderem ser lidos.
pub fn list_models(dirs: &[PathBuf], facts: &MachineFacts) -> Result<Vec<ListedModel>, String> {
    let catalog = Catalog::bundled().map_err(|error| error.to_string())?;
    for (index, dir) in dirs.iter().enumerate() {
        if index == 0 || dir.exists() {
            std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        }
    }
    let mut listed = Vec::new();
    let mut seen = HashSet::new();
    for model in &catalog.models {
        let filename = model.filename.clone();
        let found = dirs.iter().find_map(|dir| {
            let path = dir.join(&filename);
            let complete = path.is_file()
                && model
                    .sidecars
                    .iter()
                    .all(|sidecar| dir.join(&sidecar.filename).is_file());
            complete.then_some(path)
        });
        let installed = found.is_some();
        seen.insert(filename.clone());
        listed.push(describe(Entry {
            id: &model.id,
            name: &model.name,
            license: &model.license,
            bytes: model.bytes,
            filename: &filename,
            installed,
            catalog: true,
            seal: compatibility(model, facts),
            architecture: None,
            kind: kind_name(model.kind),
            path: found,
        }));
    }
    for dir in dirs {
        if !dir.exists() {
            continue;
        }
        append_extras(dir, &catalog, facts, &mut listed, &mut seen)?;
        append_packages(dir, facts, &mut listed, &mut seen)?;
    }
    Ok(listed)
}

/// Copia um `.safetensors` ou `.gguf` para a pasta de modelos.
///
/// # Errors
///
/// Falha se a extensão não servir, o arquivo já existir ou a cópia falhar.
pub fn import_model(
    dir: &Path,
    source: &Path,
    facts: &MachineFacts,
) -> Result<ListedModel, String> {
    if !is_weight(source) {
        return Err("extensão não suportada".to_owned());
    }
    let filename = source
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("nome inválido")?
        .to_owned();
    std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    let destination = dir.join(&filename);
    if destination.is_file() {
        return Err("arquivo já existe".to_owned());
    }
    let info = inspect_file(source).map_err(|error| error.to_string())?;
    std::fs::copy(source, &destination).map_err(|error| error.to_string())?;
    Ok(describe(Entry {
        id: &filename,
        name: &filename,
        license: "",
        bytes: info.bytes,
        filename: &filename,
        installed: true,
        catalog: false,
        seal: estimate_by_size(info.bytes, facts.vram_bytes),
        kind: listed_kind(&filename, Some(info.architecture.as_str())),
        architecture: Some(info.architecture),
        path: Some(destination),
    }))
}

/// Copia o peso para a biblioteca da família, ou para a pedida.
///
/// # Errors
///
/// Falha se a extensão não servir, o arquivo já existir ou a cópia falhar.
pub fn import_into(
    dirs: &[PathBuf],
    source: &Path,
    requested: Option<&str>,
    last: Option<&str>,
    facts: &MachineFacts,
) -> Result<(ListedModel, PathBuf), String> {
    let name = source
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    let hint = inspect_file(source).ok().map_or_else(
        || name.to_owned(),
        |info| format!("{name} {}", info.architecture),
    );
    let dir = super::place::pick_library(dirs, requested, &hint, last);
    let listed = import_model(&dir, source, facts)?;
    Ok((listed, dir))
}

/// Arquivo do catálogo ou pacote instalado em qualquer biblioteca.
///
/// # Errors
///
/// Falha se o id não estiver em nenhuma pasta.
pub fn resolve_weight(dirs: &[PathBuf], model_id: &str) -> Result<PathBuf, String> {
    let catalog = Catalog::bundled().ok();
    for folder in dirs {
        if let Some(model) = catalog
            .as_ref()
            .and_then(|catalog| catalog.models.iter().find(|model| model.id == model_id))
        {
            let installed = folder.join(&model.filename);
            if installed.is_file() {
                return Ok(installed);
            }
        }
        if let Ok(path) = super::package_store::resolve_installed(folder, model_id) {
            return Ok(path);
        }
    }
    Err("modelo ausente".to_owned())
}

/// Apaga o arquivo na biblioteca que o contém.
///
/// # Errors
///
/// Falha se nenhuma pasta tiver o arquivo.
pub fn remove_from_any(dirs: &[PathBuf], filename: &str) -> Result<(), String> {
    let mut last_error = "arquivo ausente".to_owned();
    for dir in dirs {
        match remove_model(dir, filename) {
            Ok(()) => return Ok(()),
            Err(error) => last_error = error,
        }
    }
    Err(last_error)
}

/// Apaga um arquivo da pasta de modelos.
///
/// # Errors
///
/// Falha se o nome sair da pasta ou se a remoção falhar.
pub fn remove_model(dir: &Path, filename: &str) -> Result<(), String> {
    if filename.contains('/') || filename.contains('\\') {
        return package_store::remove_stored_package(dir, filename);
    }
    let path = file_in_dir(dir, filename)?;
    if path.is_file() {
        std::fs::remove_file(&path).map_err(|error| error.to_string())?;
    } else {
        return Err("arquivo ausente".to_owned());
    }
    let partial = partial_path(&path);
    if partial.is_file() {
        std::fs::remove_file(partial).map_err(|error| error.to_string())?;
    }
    if let Ok(catalog) = Catalog::bundled()
        && let Some(model) = catalog
            .models
            .iter()
            .find(|model| model.filename == filename)
    {
        for sidecar in &model.sidecars {
            let extra = dir.join(&sidecar.filename);
            if extra.is_file() {
                std::fs::remove_file(extra).map_err(|error| error.to_string())?;
            }
        }
    }
    Ok(())
}

/// Cria a pasta de modelos e devolve o caminho.
///
/// # Errors
///
/// Falha se a pasta não puder ser criada.
pub fn ensure_models_dir(dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    Ok(dir.to_path_buf())
}

struct Entry<'a> {
    id: &'a str,
    name: &'a str,
    license: &'a str,
    bytes: u64,
    filename: &'a str,
    installed: bool,
    catalog: bool,
    seal: Compatibility,
    architecture: Option<String>,
    kind: &'static str,
    path: Option<PathBuf>,
}

fn describe(entry: Entry<'_>) -> ListedModel {
    let (compatibility, reason) = match entry.seal {
        Compatibility::Compatible => ("compatible", None),
        Compatibility::Caveat(reason) => ("caveat", Some(view_reason(reason))),
        Compatibility::Incompatible(reason) => ("incompatible", Some(view_reason(reason))),
    };
    ListedModel {
        id: entry.id.to_owned(),
        name: entry.name.to_owned(),
        license: entry.license.to_owned(),
        bytes: entry.bytes,
        filename: entry.filename.to_owned(),
        installed: entry.installed,
        catalog: entry.catalog,
        compatibility,
        reason,
        architecture: entry.architecture,
        kind: entry.kind.to_owned(),
        path: entry.path.map(|path| path.to_string_lossy().into_owned()),
    }
}

fn kind_name(kind: voxel_models::Kind) -> &'static str {
    match kind {
        voxel_models::Kind::Image => "image",
        voxel_models::Kind::Mesh => "mesh",
        voxel_models::Kind::Background => "background",
        voxel_models::Kind::Upscale => "upscale",
    }
}

fn import_kind(architecture: Option<&str>) -> &'static str {
    let name = architecture.unwrap_or("").to_ascii_lowercase();
    if name.contains("diffusion")
        || name.contains("stable")
        || name.contains("flux")
        || name.contains("image")
    {
        "image"
    } else {
        "unknown"
    }
}

fn view_reason(reason: Reason) -> ListedReason {
    let (code, required_bytes, available_bytes, proven_bytes) = match reason {
        Reason::RequiresCuda => ("requires_cuda", None, None, None),
        Reason::NeedsVram {
            required_bytes,
            available_bytes,
        } => (
            "needs_vram",
            Some(required_bytes),
            Some(available_bytes),
            None,
        ),
        Reason::NeedsRam {
            required_bytes,
            available_bytes,
        } => (
            "needs_ram",
            Some(required_bytes),
            Some(available_bytes),
            None,
        ),
        Reason::OffloadRam => ("offload_ram", None, None, None),
        Reason::CpuSlow => ("cpu_slow", None, None, None),
        Reason::ExperimentalAttention => ("experimental_attention", None, None, None),
        Reason::UnprovenVram {
            proven_bytes,
            available_bytes,
        } => (
            "unproven_vram",
            None,
            Some(available_bytes),
            Some(proven_bytes),
        ),
    };
    ListedReason {
        code,
        required_bytes,
        available_bytes,
        proven_bytes,
    }
}

fn append_extras(
    dir: &Path,
    catalog: &Catalog,
    facts: &MachineFacts,
    listed: &mut Vec<ListedModel>,
    seen: &mut HashSet<String>,
) -> Result<(), String> {
    let mut extras = std::fs::read_dir(dir)
        .map_err(|error| error.to_string())?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            is_weight(path)
                && !catalog
                    .models
                    .iter()
                    .any(|model| path.ends_with(&model.filename))
        })
        .collect::<Vec<_>>();
    extras.sort();
    for path in extras {
        let Some(filename) = path
            .file_name()
            .and_then(|name| name.to_str())
            .map(ToOwned::to_owned)
        else {
            continue;
        };
        if !seen.insert(filename.clone()) {
            continue;
        }
        let info = inspect_file(&path).ok();
        let bytes = info
            .as_ref()
            .map(|info| info.bytes)
            .or_else(|| path.metadata().ok().map(|meta| meta.len()))
            .unwrap_or(0);
        let architecture = info.map(|info| info.architecture);
        listed.push(describe(Entry {
            id: &filename,
            name: &filename,
            license: "",
            bytes,
            filename: &filename,
            installed: true,
            catalog: false,
            seal: estimate_by_size(bytes, facts.vram_bytes),
            kind: listed_kind(&filename, architecture.as_deref()),
            architecture,
            path: Some(path),
        }));
    }
    Ok(())
}

fn append_packages(
    dir: &Path,
    facts: &MachineFacts,
    listed: &mut Vec<ListedModel>,
    seen: &mut HashSet<String>,
) -> Result<(), String> {
    for stored in package_store::stored_packages(dir)? {
        if !seen.insert(stored.open.clone()) {
            continue;
        }
        let path = package_store::safe_relative(dir, &stored.open)?;
        let (architecture, kind) = listed_package(&path);
        listed.push(describe(Entry {
            id: &stored.open,
            name: &stored.name,
            license: &stored.license,
            bytes: stored.bytes,
            filename: &stored.open,
            installed: true,
            catalog: false,
            seal: estimate_by_size(stored.bytes, facts.vram_bytes),
            architecture,
            kind,
            path: Some(path),
        }));
    }
    Ok(())
}

fn listed_package(path: &Path) -> (Option<String>, &'static str) {
    if !path.is_file() {
        return (None, "image");
    }
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    match inspect_file(path) {
        Ok(info) => (
            Some(info.architecture.clone()),
            listed_kind(name, Some(info.architecture.as_str())),
        ),
        Err(_) => (None, listed_kind(name, None)),
    }
}

fn listed_kind(filename: &str, architecture: Option<&str>) -> &'static str {
    if filename.to_ascii_lowercase().contains("lora") {
        return "lora";
    }
    import_kind(architecture)
}

fn is_weight(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|value| value.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("safetensors" | "gguf")
    )
}

fn file_in_dir(dir: &Path, filename: &str) -> Result<PathBuf, String> {
    if filename.is_empty()
        || filename.contains('/')
        || filename.contains('\\')
        || filename.contains('\0')
        || filename == "."
        || filename == ".."
    {
        return Err("nome inválido".to_owned());
    }
    Ok(dir.join(filename))
}

fn partial_path(destination: &Path) -> PathBuf {
    let mut name = destination.as_os_str().to_os_string();
    name.push(".partial");
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::{import_kind, import_model, list_models, remove_model};
    use voxel_models::MachineFacts;

    fn facts(vram: u64) -> MachineFacts {
        MachineFacts {
            vram_bytes: vram,
            ram_bytes: 32 * 1024 * 1024 * 1024,
            vendor: None,
            vulkan: vram > 0,
            rocm: false,
            cuda: false,
        }
    }

    fn sample(dir: &std::path::Path) -> std::path::PathBuf {
        let header = br#"{"__metadata__":{"modelspec.architecture":"stable-diffusion-v1"},"weight":{"dtype":"F32","shape":[1],"data_offsets":[0,4]}}"#;
        let mut bytes = (header.len() as u64).to_le_bytes().to_vec();
        bytes.extend_from_slice(header);
        bytes.extend_from_slice(&[0, 0, 0, 0]);
        let path = dir.join("local.safetensors");
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn importa_mostra_a_arquitetura_e_remove() {
        let root = std::env::temp_dir().join(format!("voxel-models-{}", std::process::id()));
        let source_dir = root.join("origem");
        let models = root.join("models");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&source_dir).unwrap();
        let source = sample(&source_dir);
        let imported = import_model(&models, &source, &facts(10_000_000)).unwrap();
        assert_eq!(
            imported.architecture.as_deref(),
            Some("stable-diffusion-v1")
        );
        assert_eq!(imported.compatibility, "compatible");
        assert_eq!(imported.license, "");
        assert!(!imported.catalog);
        assert!(
            imported
                .path
                .as_deref()
                .is_some_and(|path| path.ends_with("local.safetensors"))
        );
        assert!(import_model(&models, &source, &facts(10_000_000)).is_err());
        let small = list_models(std::slice::from_ref(&models), &facts(1)).unwrap();
        let local = small
            .iter()
            .find(|model| model.id == "local.safetensors")
            .unwrap();
        assert_eq!(local.compatibility, "caveat");
        remove_model(&models, "local.safetensors").unwrap();
        assert!(remove_model(&models, "../local.safetensors").is_err());
        let after = list_models(std::slice::from_ref(&models), &facts(10_000_000)).unwrap();
        assert!(after.iter().all(|model| model.id != "local.safetensors"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn qwen_image_gera_imagem_e_um_modelo_de_texto_nao() {
        assert_eq!(import_kind(Some("qwen_image21")), "image");
        assert_eq!(import_kind(Some("stable-diffusion-xl")), "image");
        assert_eq!(import_kind(Some("qwen2")), "unknown");
        assert_eq!(import_kind(None), "unknown");
    }

    #[test]
    fn lista_as_duas_pastas_e_importa_qwen_na_certa() {
        let root = std::env::temp_dir().join(format!("voxel-libs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let primary = root.join("principal");
        let qwen = root.join("disco-qwen");
        let source_dir = root.join("origem");
        std::fs::create_dir_all(&source_dir).unwrap();
        std::fs::create_dir_all(&qwen).unwrap();
        let source = sample(&source_dir);
        let qwen_source = source_dir.join("qwen-image.safetensors");
        std::fs::copy(&source, &qwen_source).unwrap();
        std::fs::write(qwen.join("qwen-base.gguf"), b"x").unwrap();
        let listed = list_models(&[primary.clone(), qwen.clone()], &facts(10_000_000)).unwrap();
        assert!(listed.iter().any(|model| model.id == "qwen-base.gguf"));
        let (_, dest) = super::import_into(
            &[primary.clone(), qwen.clone()],
            &qwen_source,
            None,
            None,
            &facts(10_000_000),
        )
        .unwrap();
        assert_eq!(dest, qwen);
        assert!(qwen.join("qwen-image.safetensors").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }
}
