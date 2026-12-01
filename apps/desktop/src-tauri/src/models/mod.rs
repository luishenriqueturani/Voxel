pub(crate) mod dir;
pub(crate) mod hub_cmd;
mod library;
pub(crate) mod package_store;
mod place;
mod relocate;
mod view;

use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use voxel_models::{
    Catalog, Compatibility, MachineFacts, compatibility, fetch, prepare_download, prepare_sidecar,
};

pub use dir::{existing_file, folder, libraries, libraries_from, set_folder};
pub use library::{
    ListedModel, current_facts, ensure_models_dir, import_into, list_models, remove_from_any,
    resolve_weight,
};
pub use relocate::reclaim_sidecars;

use crate::db::Database;
use crate::paths::AppPaths;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DownloadProgress {
    model_id: String,
    received: u64,
    total: u64,
    phase: &'static str,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct MoveProgress {
    received: u64,
    total: u64,
}

/// Diz se o token está gravado, sem revelar o valor.
///
/// # Errors
///
/// Falha se a leitura do banco falhar.
pub fn token_configured(database: &Database) -> Result<bool, String> {
    database
        .hf_token_configured()
        .map_err(|error| error.to_string())
}

/// Grava o token ou apaga quando o texto vem vazio.
///
/// # Errors
///
/// Falha se a escrita do banco falhar.
pub fn store_token(database: &Database, token: &str) -> Result<bool, String> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        database
            .set_hf_token(None)
            .map_err(|error| error.to_string())?;
        Ok(false)
    } else {
        database
            .set_hf_token(Some(trimmed))
            .map_err(|error| error.to_string())?;
        Ok(true)
    }
}

/// Monta o pedido a partir do catálogo e do token local.
///
/// # Errors
///
/// Falha se o modelo não existe ou se um modelo restrito está sem token.
pub fn job_for(database: &Database, model_id: &str) -> Result<voxel_models::DownloadJob, String> {
    let catalog = Catalog::bundled().map_err(|error| error.to_string())?;
    let model = catalog.get(model_id).ok_or("modelo ausente")?;
    let token = database.hf_token().map_err(|error| error.to_string())?;
    prepare_download(model, token.as_deref()).map_err(|error| error.to_string())
}

/// Recusa baixar um modelo incompatível sem a confirmação explícita.
///
/// # Errors
///
/// Falha se o modelo não existe ou se a confirmação falta.
pub fn allow_download(model_id: &str, facts: &MachineFacts, confirmed: bool) -> Result<(), String> {
    let catalog = Catalog::bundled().map_err(|error| error.to_string())?;
    let model = catalog.get(model_id).ok_or("modelo ausente")?;
    if matches!(compatibility(model, facts), Compatibility::Incompatible(_)) && !confirmed {
        return Err("confirmação ausente".to_owned());
    }
    Ok(())
}

/// Baixa o modelo do catálogo para a pasta de dados e publica o progresso.
///
/// # Errors
///
/// Falha se o modelo, o token, a confirmação ou a rede não permitirem concluir o arquivo.
pub fn download(
    app: &AppHandle,
    database: &Database,
    paths: &AppPaths,
    model_id: &str,
    confirmed: bool,
) -> Result<String, String> {
    allow_download(model_id, &current_facts(), confirmed)?;
    let job = job_for(database, model_id)?;
    let dir = folder(paths, database);
    let destination = dir.join(file_name(model_id)?);
    let id = model_id.to_owned();
    let mut emitted: Option<Instant> = None;
    let mut on_progress = |phase: voxel_models::Transfer, received: u64, total: u64| {
        let finished = total > 0 && received >= total;
        let recent = emitted.is_some_and(|instant| instant.elapsed() < Duration::from_millis(200));
        if !finished && recent {
            return;
        }
        emitted = Some(Instant::now());
        let _ = app.emit(
            "model://progress",
            DownloadProgress {
                model_id: id.clone(),
                received,
                total,
                phase: match phase {
                    voxel_models::Transfer::Download => "download",
                    voxel_models::Transfer::Verify => "verify",
                },
            },
        );
    };
    fetch(&job, &destination, &mut on_progress).map_err(|error| error.to_string())?;
    let catalog = Catalog::bundled().map_err(|error| error.to_string())?;
    let model = catalog.get(model_id).ok_or("modelo ausente")?;
    let token = database.hf_token().map_err(|error| error.to_string())?;
    for sidecar in &model.sidecars {
        let extra =
            prepare_sidecar(model, sidecar, token.as_deref()).map_err(|error| error.to_string())?;
        fetch(&extra, &dir.join(&sidecar.filename), &mut on_progress)
            .map_err(|error| error.to_string())?;
    }
    Ok(destination.display().to_string())
}

/// Move um modelo já baixado e publica o progresso enquanto os arquivos passam.
///
/// # Errors
///
/// Falha se o destino não for uma biblioteca ou se a cópia falhar.
pub fn move_with_progress(
    app: &AppHandle,
    database: &Database,
    paths: &AppPaths,
    filename: &str,
    library: &str,
) -> Result<(), String> {
    let mut emitted: Option<Instant> = None;
    relocate::move_to_library(
        &libraries(paths, database),
        filename,
        std::path::Path::new(library),
        |received, total| {
            let finished = total > 0 && received >= total;
            let recent =
                emitted.is_some_and(|instant| instant.elapsed() < Duration::from_millis(200));
            if !finished && recent {
                return;
            }
            emitted = Some(Instant::now());
            let _ = app.emit("model://move-progress", MoveProgress { received, total });
        },
    )
}

fn file_name(model_id: &str) -> Result<String, String> {
    Catalog::bundled()
        .map_err(|error| error.to_string())?
        .get(model_id)
        .map(|model| model.filename.clone())
        .ok_or_else(|| "modelo ausente".to_owned())
}

#[cfg(test)]
mod tests {
    use super::{allow_download, job_for};
    use crate::db::Database;
    use voxel_models::MachineFacts;

    #[test]
    fn o_stable_fast_3d_exige_token_e_o_sd15_nao() {
        let database = Database::open_in_memory().unwrap();
        database.migrate().unwrap();
        assert_eq!(job_for(&database, "sf3d").unwrap_err(), "token ausente");
        let sd15 = job_for(&database, "sd15").unwrap();
        assert!(sd15.authorization.is_none());
        assert_eq!(
            job_for(&database, "nao-existe").unwrap_err(),
            "modelo ausente"
        );
        database.set_hf_token(Some("hf_teste")).unwrap();
        let restricted = job_for(&database, "sf3d").unwrap();
        assert!(restricted.authorization.is_some());
        assert!(!format!("{restricted:?}").contains("hf_teste"));
    }

    #[test]
    fn a_falta_de_vram_nao_bloqueia_o_download() {
        let facts = MachineFacts {
            vram_bytes: 0,
            ram_bytes: 0,
            vendor: None,
            vulkan: false,
            rocm: false,
            cuda: false,
        };
        assert!(allow_download("sd15", &facts, false).is_ok());
    }
}
