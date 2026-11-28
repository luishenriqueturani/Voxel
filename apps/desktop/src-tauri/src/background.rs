use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use voxel_models::Catalog;

use crate::paths::AppPaths;
use crate::setup::encode_base64;

const EDIT_EVENT: &str = "edit://image";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct EditEvent {
    preview: String,
    path: String,
    transparent: bool,
    mime: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditedImage {
    pub path: String,
    pub transparent: bool,
}

/// Fora da thread da janela: a imagem aberta vira PNG para a prévia.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub async fn open_edit_image(app: AppHandle, path: String) -> Result<EditedImage, String> {
    tauri::async_runtime::spawn_blocking(move || open_image(&app, &path))
        .await
        .map_err(|error| error.to_string())?
}

/// Fora da thread da janela: o U²-Net em CPU grava o PNG transparente.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub async fn remove_background(
    app: AppHandle,
    paths: State<'_, AppPaths>,
    source: String,
) -> Result<EditedImage, String> {
    let paths = paths.inner().clone();
    tauri::async_runtime::spawn_blocking(move || cut_image(&app, &paths, &source))
        .await
        .map_err(|error| error.to_string())?
}

fn open_image(app: &AppHandle, path: &str) -> Result<EditedImage, String> {
    emit_preview(app, Path::new(path))
}

fn cut_image(app: &AppHandle, paths: &AppPaths, source: &str) -> Result<EditedImage, String> {
    emit_preview(app, &cut_file(app, paths, Path::new(source))?)
}

pub(crate) fn cut_file(
    app: &AppHandle,
    paths: &AppPaths,
    source: &Path,
) -> Result<PathBuf, String> {
    let output = voxel_imaging::sibling_cutout(source);
    voxel_imaging::remove_background(&u2net_path(app, paths)?, source, &output)
        .map_err(|error| error.to_string())?;
    Ok(output)
}

fn emit_preview(app: &AppHandle, path: &Path) -> Result<EditedImage, String> {
    let (_preview, transparent, _mime) = send_preview(app, path)?;
    Ok(EditedImage {
        path: path.display().to_string(),
        transparent,
    })
}

/// Miniatura JPEG/PNG para a janela. O arquivo inteiro não cabe no IPC.
pub(crate) fn send_preview(app: &AppHandle, path: &Path) -> Result<(String, bool, String), String> {
    let preview =
        voxel_imaging::preview_for_ui(path, voxel_imaging::UI_PREVIEW_EDGE).map_err(|error| {
            let text = error.to_string();
            if voxel_imaging::looks_like_corrupt(&text) {
                "esta imagem está corrompida. Tente o upscale de novo em 4×.".to_owned()
            } else {
                text
            }
        })?;
    let encoded = encode_base64(&preview.bytes);
    let mime = preview.mime().to_owned();
    app.emit(
        EDIT_EVENT,
        EditEvent {
            preview: encoded.clone(),
            path: path.display().to_string(),
            transparent: preview.transparent,
            mime: mime.clone(),
        },
    )
    .map_err(|error| error.to_string())?;
    Ok((encoded, preview.transparent, mime))
}

fn u2net_path(app: &AppHandle, paths: &AppPaths) -> Result<PathBuf, String> {
    let folder = crate::models::folder_from(app, paths);
    if let Ok(catalog) = Catalog::bundled()
        && let Some(model) = catalog.models.iter().find(|model| model.id == "u2net")
    {
        let installed = folder.join(&model.filename);
        if installed.is_file() {
            return Ok(installed);
        }
    }
    let fallback = folder.join("u2net.onnx");
    if fallback.is_file() {
        return Ok(fallback);
    }
    Err("modelo u2net ausente".to_owned())
}
