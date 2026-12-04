//! Uma imagem do lote. Se ela falha, o item segue para a próxima.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use tauri::{AppHandle, Manager};
use voxel_protocol::{ImageBackend, WorkerEvent, WorkerProcess};

use super::{GenerateRequest, GeneratedFile, GeneratedImage, Limits, RenderCtx, keep_step};
use crate::db::GenerationRecord;
use crate::image_job::{self, ImageCall};
use crate::output::{self, ImageMetadata};

pub(super) fn render(
    ctx: &mut RenderCtx<'_>,
    backend: &str,
    worker: &WorkerProcess,
) -> Result<GeneratedImage, String> {
    let jobs = ctx.app.state::<crate::live_job::LiveJobs>();
    let folder = output::item_directory(
        &output::today_dir(&super::output_root_of(ctx.request)),
        &ctx.request.prompt,
    );
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let seed = ctx.request.seed.unwrap_or_else(super::random_seed);
    let mut last_path = String::new();
    let mut saved = Vec::new();
    let mut images = Vec::new();
    let mut last_error = None;
    let mut stopped = false;
    for index in 0..ctx.limits.count {
        let file = format!("imagem_{:02}.png", index + 1);
        let output = folder.join(&file);
        if jobs.stopped() {
            stopped = true;
            break;
        }
        let image_seed = seed.saturating_add(i64::from(index));
        let started = Instant::now();
        let ignored = match render_one(
            ctx.app, worker, ctx.tagged, ctx.limits, &output, image_seed, index,
        ) {
            Ok(()) => crate::lora::report_ignored(ctx.app, &output),
            Err(error) if error.contains("cancelado") => {
                stopped = true;
                break;
            }
            Err(error) => {
                note_skip(ctx, index, &error);
                last_error = Some(error);
                continue;
            }
        };
        let metadata = metadata_for(
            ctx.request,
            backend,
            ctx.limits,
            image_seed,
            &file,
            started,
            &ignored,
        );
        output::embed_metadata(&output, &metadata)?;
        ctx.database
            .record_generation(&record_of(&metadata, &output))
            .map_err(|error| error.to_string())?;
        if index == 0 {
            crate::caption::schedule(ctx.app, ctx.database, ctx.paths, &ctx.request.prompt);
        }
        let path = output.display().to_string();
        super::progress::emit_ready(
            ctx.app,
            ctx.limits.steps,
            super::progress::preview_base64(&output),
            index,
            ctx.limits.count,
            path.clone(),
            image_seed,
        );
        last_path.clone_from(&path);
        let saved_file = GeneratedFile {
            path,
            seed: image_seed,
        };
        (ctx.on_saved)(&saved_file);
        images.push(saved_file);
        saved.push(metadata);
        output::write_metadata(&folder, &saved)?;
    }
    let _ = worker.unload();
    if images.is_empty() {
        return Err(last_error
            .filter(|_| !stopped)
            .unwrap_or_else(|| "cancelado".to_owned()));
    }
    Ok(GeneratedImage {
        path: last_path,
        seed,
        model_id: ctx.request.model_id.clone(),
        images,
        finished: !stopped,
    })
}

fn note_skip(ctx: &RenderCtx<'_>, index: u32, error: &str) {
    let body = format!(
        "Imagem {} de {} falhou. O item segue para a próxima.\n{error}\n",
        index + 1,
        ctx.limits.count
    );
    let _ = crate::debug_log::write_debug(&ctx.paths.state.join("debug"), &body);
}

fn render_one(
    app: &AppHandle,
    worker: &WorkerProcess,
    request: &GenerateRequest,
    limits: &Limits,
    output: &Path,
    seed: i64,
    index: u32,
) -> Result<(), String> {
    let job_id = format!("gen-{}-{index}", std::process::id());
    let jobs = app.state::<crate::live_job::LiveJobs>();
    jobs.track(worker.port(), worker.token(), &job_id);
    if jobs.stopped() {
        return Err("cancelado".to_owned());
    }
    let port = worker.port();
    let token = worker.token().to_owned();
    let watched = job_id.clone();
    let emitter = app.clone();
    let expected = limits.steps;
    let image_count = limits.count;
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    let watch = std::thread::spawn(move || {
        let _ = WorkerProcess::watch_until(port, &token, &watched, &flag, |event| {
            if let WorkerEvent::Progress(step) = event {
                let preview = step
                    .preview_path
                    .as_deref()
                    .and_then(|path| super::progress::preview_base64(Path::new(path)));
                if !keep_step(step.total, expected, preview.is_some()) {
                    return;
                }
                super::progress::emit_step(
                    &emitter,
                    step.step,
                    step.total,
                    preview,
                    index,
                    image_count,
                );
            }
        });
    });
    super::progress::emit_phase(app, "model", index, image_count);
    let generated = image_job::submit(
        worker,
        &ImageCall {
            mode: request.mode.clone(),
            prompt: request.prompt.clone(),
            negative_prompt: request.negative_prompt.clone(),
            model_id: request.model_id.clone(),
            width: limits.width,
            height: limits.height,
            steps: limits.steps,
            cfg: limits.cfg,
            seed,
            strength: request.strength,
            source_path: request.source_path.clone(),
            mask_png: request.mask_png.clone(),
            output: output.to_path_buf(),
            job_id,
        },
    );
    stop.store(true, Ordering::Relaxed);
    let _ = watch.join();
    if let Err(error) = generated {
        if app.state::<crate::live_job::LiveJobs>().stopped() || error.contains("cancelado") {
            let _ = std::fs::remove_file(output);
            return Err("cancelado".to_owned());
        }
        let _ = std::fs::remove_file(output);
        return Err(error);
    }
    Ok(())
}

fn metadata_for(
    request: &GenerateRequest,
    backend: &str,
    limits: &Limits,
    seed: i64,
    file: &str,
    started: Instant,
    ignored: &[String],
) -> ImageMetadata {
    ImageMetadata {
        prompt: request.prompt.clone(),
        negative_prompt: request.negative_prompt.clone(),
        model_id: request.model_id.clone(),
        backend: backend.to_owned(),
        seed,
        steps: limits.steps,
        width: limits.width,
        height: limits.height,
        cfg: limits.cfg,
        elapsed_ms: i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX),
        created_at: output::utc_timestamp(output::unix_now()),
        file: file.to_owned(),
        loras: crate::lora::used(&request.loras, ignored),
    }
}

fn record_of(metadata: &ImageMetadata, output: &Path) -> GenerationRecord {
    GenerationRecord {
        path: output.display().to_string(),
        prompt: metadata.prompt.clone(),
        negative_prompt: metadata.negative_prompt.clone(),
        model_id: metadata.model_id.clone(),
        backend: metadata.backend.clone(),
        seed: metadata.seed,
        steps: metadata.steps,
        width: metadata.width,
        height: metadata.height,
        cfg: metadata.cfg,
        elapsed_ms: metadata.elapsed_ms,
        created_at: metadata.created_at.clone(),
    }
}
