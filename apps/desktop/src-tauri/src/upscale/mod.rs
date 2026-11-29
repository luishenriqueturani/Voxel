mod binary;
mod run;

use std::path::{Path, PathBuf};

use crate::background::send_preview;
use crate::db::Database;
use crate::live_job::LiveJobs;
use crate::paths::AppPaths;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use voxel_imaging::{
    UpscalePlan, UpscaleScale, UpscaleStyle, chosen_file_dest, chosen_folder_dest, fits_output,
    halve_png, is_image_file, list_images, plan, temp_native, temp_work,
};

const PROGRESS_EVENT: &str = "upscale://progress";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpscaleRequest {
    pub source: String,
    pub style: String,
    pub scale: u32,
    #[serde(default)]
    pub output: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpscaleResult {
    pub path: String,
    pub folder: bool,
    pub count: u32,
    pub preview: Option<String>,
    pub mime: Option<String>,
    pub transparent: bool,
}

#[derive(Clone, Serialize)]
struct ProgressEvent {
    percent: u32,
}

/// Fora da thread da janela: uma imagem ou uma pasta, 2× ou 4×.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub async fn upscale_images(
    app: AppHandle,
    paths: State<'_, AppPaths>,
    database: State<'_, Database>,
    request: UpscaleRequest,
) -> Result<UpscaleResult, String> {
    let paths = paths.inner().clone();
    let database = database.inner().clone();
    tauri::async_runtime::spawn_blocking(move || execute(&app, &paths, &database, &request))
        .await
        .map_err(|error| error.to_string())?
}

fn execute(
    app: &AppHandle,
    paths: &AppPaths,
    database: &Database,
    request: &UpscaleRequest,
) -> Result<UpscaleResult, String> {
    let jobs = app.state::<LiveJobs>();
    let _session = jobs.enter();
    if jobs.stopped() {
        return Err("cancelado".to_owned());
    }
    let style = UpscaleStyle::from_label(&request.style).ok_or("tipo de upscale inválido")?;
    let scale = UpscaleScale::from_u32(request.scale).ok_or("escala inválida")?;
    let planned = plan(style, scale);
    let dirs = crate::models::libraries(paths, database);
    let models_dir = dirs
        .iter()
        .find(|dir| {
            run::model_files(dir, planned.model_id).is_ok()
                && planned
                    .extra
                    .is_none_or(|extra| run::model_files(dir, extra.model_id).is_ok())
        })
        .cloned()
        .ok_or_else(|| format!("baixe o modelo {} em Modelos", planned.model_id))?;
    let binary = binary::discover().ok_or(
        "o binário realesrgan-ncnn-vulkan não está neste computador. Rode make build-realesrgan.",
    )?;
    let source = PathBuf::from(&request.source);
    let output = request.output.as_deref().map(Path::new);
    if source.is_file() {
        fits_output(&source, scale.factor()).map_err(|error| error.to_string())?;
    } else if source.is_dir() {
        for image in list_images(&source).map_err(|error| error.to_string())? {
            fits_output(&image, scale.factor()).map_err(|error| error.to_string())?;
        }
    }
    if source.is_dir() {
        upscale_folder(
            app,
            &jobs,
            &binary,
            &models_dir,
            &source,
            planned,
            scale,
            output,
        )
    } else if source.is_file() && is_image_file(&source) {
        upscale_file(
            app,
            &jobs,
            &binary,
            &models_dir,
            &source,
            planned,
            scale,
            output,
        )
    } else {
        Err("escolha uma imagem ou uma pasta".to_owned())
    }
}

#[allow(clippy::too_many_arguments)]
fn upscale_file(
    app: &AppHandle,
    jobs: &LiveJobs,
    binary: &Path,
    models_dir: &Path,
    source: &Path,
    planned: voxel_imaging::UpscalePlan,
    scale: UpscaleScale,
    output: Option<&Path>,
) -> Result<UpscaleResult, String> {
    let dest = chosen_file_dest(source, scale.factor(), output);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    upscale_one(
        app, jobs, binary, models_dir, source, &dest, planned, 0, 100,
    )?;
    let (preview, transparent, mime) = send_preview(app, &dest)?;
    Ok(UpscaleResult {
        path: dest.display().to_string(),
        folder: false,
        count: 1,
        preview: Some(preview),
        mime: Some(mime),
        transparent,
    })
}

#[allow(clippy::too_many_arguments)]
fn upscale_folder(
    app: &AppHandle,
    jobs: &LiveJobs,
    binary: &Path,
    models_dir: &Path,
    source: &Path,
    planned: voxel_imaging::UpscalePlan,
    scale: UpscaleScale,
    output: Option<&Path>,
) -> Result<UpscaleResult, String> {
    let images = list_images(source).map_err(|error| error.to_string())?;
    if images.is_empty() {
        return Err("a pasta não tem PNG, JPEG ou WebP".to_owned());
    }
    let dest = chosen_folder_dest(source, scale.factor(), output);
    std::fs::create_dir_all(&dest).map_err(|error| error.to_string())?;
    let total = u32::try_from(images.len()).unwrap_or(1).max(1);
    for (index, image) in images.iter().enumerate() {
        let from = u32::try_from(index).unwrap_or(0).saturating_mul(100) / total;
        let to = u32::try_from(index.saturating_add(1))
            .unwrap_or(total)
            .saturating_mul(100)
            / total;
        let span = to.saturating_sub(from).max(1);
        let name = image.file_stem().map_or_else(
            || "imagem.png".to_owned(),
            |stem| format!("{}.png", stem.to_string_lossy()),
        );
        upscale_one(
            app,
            jobs,
            binary,
            models_dir,
            image,
            &dest.join(name),
            planned,
            from,
            span,
        )?;
    }
    let count =
        u32::try_from(list_images(&dest).map_err(|error| error.to_string())?.len()).unwrap_or(0);
    Ok(UpscaleResult {
        path: dest.display().to_string(),
        folder: true,
        count,
        preview: None,
        mime: None,
        transparent: false,
    })
}

#[allow(clippy::too_many_arguments)]
fn upscale_one(
    app: &AppHandle,
    jobs: &LiveJobs,
    binary: &Path,
    models_dir: &Path,
    source: &Path,
    dest: &Path,
    planned: voxel_imaging::UpscalePlan,
    from: u32,
    span: u32,
) -> Result<(), String> {
    if let Some(extra) = planned.extra {
        let mid_span = span.div_ceil(2);
        let rest = span.saturating_sub(mid_span);
        let mid = temp_work(source, "mid");
        run_mapped(
            app, jobs, binary, models_dir, source, &mid, planned, from, mid_span, false,
        )?;
        let second = UpscalePlan {
            model_id: extra.model_id,
            model_name: extra.model_name,
            native_scale: extra.native_scale,
            downscale: false,
            extra: None,
        };
        run_mapped(
            app,
            jobs,
            binary,
            models_dir,
            &mid,
            dest,
            second,
            from.saturating_add(mid_span),
            rest,
            true,
        )?;
        let _ = std::fs::remove_file(&mid);
    } else if planned.downscale {
        let native = temp_native(source);
        run_mapped(
            app, jobs, binary, models_dir, source, &native, planned, from, span, false,
        )?;
        halve_png(&native, dest).map_err(|error| error.to_string())?;
        let _ = std::fs::remove_file(&native);
    } else {
        run_mapped(
            app, jobs, binary, models_dir, source, dest, planned, from, span, false,
        )?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn run_mapped(
    app: &AppHandle,
    jobs: &LiveJobs,
    binary: &Path,
    models_dir: &Path,
    input: &Path,
    output: &Path,
    planned: voxel_imaging::UpscalePlan,
    from: u32,
    span: u32,
    tight: bool,
) -> Result<(), String> {
    let mut last = from;
    run::run(
        &run::RunJob {
            binary,
            input,
            output,
            models_dir,
            model_name: planned.model_name,
            scale: planned.native_scale,
            tight_tiles: tight,
            jobs,
        },
        &mut |percent| {
            let mapped = from
                .saturating_add(percent.saturating_mul(span) / 100)
                .min(100);
            if mapped > last {
                last = mapped;
                emit_progress(app, mapped);
            }
        },
    )
}

fn emit_progress(app: &AppHandle, percent: u32) {
    let _ = app.emit(PROGRESS_EVENT, ProgressEvent { percent });
}

#[cfg(test)]
mod tests {
    use voxel_models::Catalog;

    #[test]
    fn o_catalogo_tem_os_modelos_de_upscale() {
        let catalog = Catalog::bundled().unwrap();
        for id in [
            "realesrgan-x4plus",
            "realesrgan-x4plus-anime",
            "realesr-animevideov3-x2",
            "realesr-animevideov3-x4",
        ] {
            let model = catalog.get(id).unwrap();
            assert_eq!(model.kind, voxel_models::Kind::Upscale);
            assert_eq!(model.sidecars.len(), 1);
        }
    }
}
