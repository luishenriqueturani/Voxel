use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use voxel_hardware::{GenerationDefaults, Profile, defaults_for};
use voxel_models::{clamp_cfg, family_of};
use voxel_protocol::{ImageBackend, LoadModelRequest, ModelKind, WorkerEvent, WorkerProcess};

use crate::image_job::{self, ImageCall};

use crate::db::{Database, GenerationRecord};
use crate::output::{self, ImageMetadata};
use crate::paths::AppPaths;
use crate::probe::{SdBinaries, discover};

mod config;
mod fallback;
mod progress;

pub use config::{ModelCheck, inspect};

const BACKENDS: [&str; 4] = ["vulkan", "rocm", "cuda", "cpu"];
const SIDE_MIN: u32 = 256;
const SIDE_MAX: u32 = 1024;
const SIDE_STEP: u32 = 64;

/// Escolha mostrada nas configurações.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageBackendChoice {
    pub current: String,
    pub recommended: Option<String>,
}

/// Pedido de geração vindo da interface.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateRequest {
    pub prompt: String,
    pub negative_prompt: Option<String>,
    pub model_id: String,
    pub width: u32,
    pub height: u32,
    pub steps: u32,
    pub cfg: f64,
    pub seed: Option<i64>,
    pub count: u32,
    #[serde(default)]
    pub mode: String,
    #[serde(default = "default_strength")]
    pub strength: f64,
    #[serde(default)]
    pub source_path: Option<String>,
    #[serde(default)]
    pub mask_png: Option<String>,
    #[serde(default)]
    pub backend: String,
    #[serde(default)]
    pub family: String,
    #[serde(default)]
    pub output_dir: Option<String>,
    #[serde(default)]
    pub loras: Vec<crate::lora::LoraPick>,
}

fn default_strength() -> f64 {
    0.75
}

/// Imagem pronta e a seed usada. A interface lê o arquivo pelo protocolo de assets.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedImage {
    pub path: String,
    pub seed: i64,
    pub model_id: String,
    pub images: Vec<GeneratedFile>,
}

/// Uma imagem já gravada nesta geração.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedFile {
    pub path: String,
    pub seed: i64,
}

/// Backend em uso: a escolha manual, senão o recomendado pelo setup.
///
/// # Errors
///
/// Falha se o banco não puder ser lido.
pub fn backend_choice(database: &Database) -> Result<ImageBackendChoice, String> {
    let recommended = database
        .setup_flag("recommended")
        .map_err(|error| error.to_string())?
        .or(database
            .setup_flag("backend")
            .map_err(|error| error.to_string())?);
    let current = database
        .image_backend_override()
        .map_err(|error| error.to_string())?
        .filter(|value| BACKENDS.contains(&value.as_str()))
        .or_else(|| recommended.clone())
        .unwrap_or_else(|| "vulkan".to_owned());
    Ok(ImageBackendChoice {
        current,
        recommended,
    })
}

/// Grava a escolha manual.
///
/// # Errors
///
/// Falha se o backend não existir ou o banco não puder ser gravado.
pub fn set_backend(database: &Database, backend: &str) -> Result<ImageBackendChoice, String> {
    if !BACKENDS.contains(&backend) {
        return Err("backend desconhecido".to_owned());
    }
    database
        .set_image_backend_override(Some(backend))
        .map_err(|error| error.to_string())?;
    backend_choice(database)
}

/// Apaga a escolha manual e volta ao backend do setup.
///
/// # Errors
///
/// Falha se o banco não puder ser gravado.
pub fn restore_backend(database: &Database) -> Result<ImageBackendChoice, String> {
    database
        .set_image_backend_override(None)
        .map_err(|error| error.to_string())?;
    backend_choice(database)
}

/// Parâmetros iniciais do painel, lidos do perfil gravado no setup.
#[must_use]
pub fn generation_defaults(database: &Database) -> GenerationDefaults {
    let profile = database
        .setup_flag("profile")
        .ok()
        .flatten()
        .as_deref()
        .and_then(Profile::from_id)
        .unwrap_or(Profile::Intermediario);
    defaults_for(profile)
}

/// Roda um txt2img no worker e publica passo e prévia.
///
/// # Errors
///
/// Falha se o modelo, o binário ou o worker não estiverem disponíveis.
pub fn generate(
    app: &AppHandle,
    database: &Database,
    paths: &AppPaths,
    request: &GenerateRequest,
    on_saved: &mut dyn FnMut(&GeneratedFile),
) -> Result<GeneratedImage, String> {
    let jobs = app.state::<crate::live_job::LiveJobs>();
    let _session = jobs.enter();
    if jobs.stopped() {
        return Err("cancelado".to_owned());
    }
    progress::emit_phase(app, "engine", 0, request.count.max(1));
    let choice = backend_choice(database)?;
    let backend = if BACKENDS.contains(&request.backend.as_str()) {
        request.backend.as_str()
    } else {
        choice.current.as_str()
    };
    let bins = discover();
    let folders = crate::models::libraries(paths, database);
    let model = resolve_model(&folders, &request.model_id, &bins)?;
    config::refuse(&model, &request.family, backend, &bins)?;
    let adapters = crate::lora::resolve(&folders, &request.loras, &bins)?;
    let mut tagged = request.clone();
    tagged.prompt = crate::lora::tagged_prompt(&request.prompt, &model, &adapters);
    let mut cfg_request = request.clone();
    if let Some(found) = family_of(&model) {
        found.as_str().clone_into(&mut cfg_request.family);
    }
    let limits = limits_of(&cfg_request);
    let mut ctx = RenderCtx {
        app,
        database,
        paths,
        request,
        tagged: &tagged,
        model: &model,
        limits: &limits,
        on_saved,
    };
    match ctx.run(backend, &bins) {
        Ok(image) => Ok(image),
        Err(error) if error.contains("cancelado") => Err(error),
        Err(error) => {
            if fallback::is_native_crash(&error) {
                fallback::wait_vram_release();
                if let Some(next) = fallback::retry_backend(backend, &bins)
                    && let Ok(image) = ctx.run(next, &bins)
                {
                    return Ok(image);
                }
                fallback::wait_vram_release();
            }
            Err(config::remember_fail(
                paths,
                &error,
                &request.model_id,
                backend,
                &model,
                &request.family,
            ))
        }
    }
}

struct RenderCtx<'a> {
    app: &'a AppHandle,
    database: &'a Database,
    paths: &'a AppPaths,
    request: &'a GenerateRequest,
    tagged: &'a GenerateRequest,
    model: &'a Path,
    limits: &'a Limits,
    on_saved: &'a mut dyn FnMut(&GeneratedFile),
}

impl RenderCtx<'_> {
    fn run(&mut self, backend: &str, bins: &SdBinaries) -> Result<GeneratedImage, String> {
        let jobs = self.app.state::<crate::live_job::LiveJobs>();
        if jobs.stopped() {
            return Err("cancelado".to_owned());
        }
        let cli = binary_for(bins, backend).ok_or("sd-cli ausente")?;
        let cli_path = cli.display().to_string();
        progress::emit_phase(self.app, "engine", 0, self.limits.count);
        let worker = WorkerProcess::spawn_with(
            &worker_binary()?,
            "ok",
            &[
                ("VOXEL_SD_CLI", cli_path.as_str()),
                ("VOXEL_IMAGE_BACKEND", backend),
            ],
            Duration::from_mins(3),
        )
        .map_err(|error| error.to_string())?;
        progress::emit_phase(self.app, "model", 0, self.limits.count);
        worker
            .load_model(&LoadModelRequest {
                model_id: self.request.model_id.clone(),
                model_path: self.model.display().to_string(),
                kind: ModelKind::Image,
            })
            .map_err(|error| error.to_string())?;
        if jobs.stopped() {
            return Err("cancelado".to_owned());
        }
        self.render_images(backend, &worker)
    }

    fn render_images(
        &mut self,
        backend: &str,
        worker: &WorkerProcess,
    ) -> Result<GeneratedImage, String> {
        let jobs = self.app.state::<crate::live_job::LiveJobs>();
        let folder = output::item_directory(
            &output::today_dir(&output_root_of(self.request)),
            &self.request.prompt,
        );
        std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        let seed = self.request.seed.unwrap_or_else(random_seed);
        let mut last_path = String::new();
        let mut saved = Vec::new();
        let mut images = Vec::new();
        for index in 0..self.limits.count {
            let file = format!("imagem_{:02}.png", index + 1);
            let output = folder.join(&file);
            if jobs.stopped() {
                break;
            }
            let image_seed = seed.saturating_add(i64::from(index));
            let started = Instant::now();
            let ignored = match render_one(
                self.app,
                worker,
                self.tagged,
                self.limits,
                &output,
                image_seed,
                index,
            ) {
                Ok(()) => crate::lora::report_ignored(self.app, &output),
                Err(error) if error.contains("cancelado") => break,
                Err(error) => return Err(error),
            };
            let metadata = metadata_for(
                self.request,
                backend,
                self.limits,
                image_seed,
                &file,
                started,
                &ignored,
            );
            output::embed_metadata(&output, &metadata)?;
            self.database
                .record_generation(&record_of(&metadata, &output))
                .map_err(|error| error.to_string())?;
            if index == 0 {
                crate::caption::schedule(self.app, self.database, self.paths, &self.request.prompt);
            }
            let path = output.display().to_string();
            progress::emit_ready(
                self.app,
                self.limits.steps,
                progress::preview_base64(&output),
                index,
                self.limits.count,
                path.clone(),
                image_seed,
            );
            last_path.clone_from(&path);
            let saved_file = GeneratedFile {
                path,
                seed: image_seed,
            };
            (self.on_saved)(&saved_file);
            images.push(saved_file);
            saved.push(metadata);
            output::write_metadata(&folder, &saved)?;
        }
        let _ = worker.unload();
        if images.is_empty() {
            return Err("cancelado".to_owned());
        }
        Ok(GeneratedImage {
            path: last_path,
            seed,
            model_id: self.request.model_id.clone(),
            images,
        })
    }
}

struct Limits {
    width: i64,
    height: i64,
    steps: i64,
    cfg: f64,
    count: u32,
}

fn snap_side(value: u32) -> i64 {
    let clamped = value.clamp(SIDE_MIN, SIDE_MAX);
    let rounded = clamped.saturating_add(SIDE_STEP / 2) / SIDE_STEP * SIDE_STEP;
    i64::from(rounded.clamp(SIDE_MIN, SIDE_MAX))
}

fn limits_of(request: &GenerateRequest) -> Limits {
    Limits {
        width: snap_side(request.width),
        height: snap_side(request.height),
        steps: i64::from(request.steps.clamp(1, 500)),
        cfg: clamp_cfg(&request.family, request.cfg),
        count: request.count.max(1),
    }
}

pub(crate) use progress::keep_step;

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
                    .and_then(|path| progress::preview_base64(Path::new(path)));
                // O img2img anda menos passos que o pedido. O decode em tiles não traz prévia.
                if !keep_step(step.total, expected, preview.is_some()) {
                    return;
                }
                progress::emit_step(&emitter, step.step, step.total, preview, index, image_count);
            }
        });
    });
    progress::emit_phase(app, "model", index, image_count);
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

fn resolve_model(
    folders: &[PathBuf],
    model_id: &str,
    bins: &SdBinaries,
) -> Result<PathBuf, String> {
    if let Ok(path) = crate::models::resolve_weight(folders, model_id) {
        crate::models::reclaim_sidecars(folders, model_id);
        return Ok(path);
    }
    if model_id == "sd15"
        && let Some(path) = &bins.model
    {
        return Ok(path.clone());
    }
    Err("modelo ausente".to_owned())
}

fn output_root() -> PathBuf {
    let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from);
    let text = std::fs::read_to_string(home.join(".config/user-dirs.dirs")).unwrap_or_default();
    output::pictures_root(&home, &text)
}

pub(crate) fn output_root_of(request: &GenerateRequest) -> PathBuf {
    match request
        .output_dir
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(path) => {
            let folder = PathBuf::from(path);
            if folder.is_absolute() {
                folder
            } else {
                output_root()
            }
        }
        None => output_root(),
    }
}

fn random_seed() -> i64 {
    let mut bytes = [0_u8; 8];
    let opened = std::fs::File::open("/dev/urandom").and_then(|mut file| {
        use std::io::Read;
        file.read_exact(&mut bytes)
    });
    if opened.is_err() {
        return 1;
    }
    i64::from_le_bytes(bytes) & 0x7fff_ffff
}

fn binary_for(bins: &SdBinaries, backend: &str) -> Option<PathBuf> {
    match backend {
        "rocm" => bins.rocm.clone(),
        "cuda" => bins.cuda.clone(),
        "cpu" => bins.cpu.clone(),
        _ => bins.vulkan.clone(),
    }
}

fn worker_binary() -> Result<PathBuf, String> {
    if let Ok(path) = std::env::var("VOXEL_SDCPP_WORKER") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Ok(path);
        }
    }
    let mut starts = Vec::new();
    if let Ok(current) = std::env::current_dir() {
        starts.push(current);
    }
    if let Ok(executable) = std::env::current_exe()
        && let Some(parent) = executable.parent()
    {
        starts.push(parent.to_path_buf());
    }
    for start in starts {
        let mut dir = Some(start.as_path());
        for _ in 0..8 {
            let Some(current) = dir else { break };
            for relative in ["target/debug/voxel-sdcpp", "target/release/voxel-sdcpp"] {
                let candidate = current.join(relative);
                if candidate.is_file() {
                    return Ok(candidate);
                }
            }
            dir = current.parent();
        }
    }
    Err("worker voxel-sdcpp ausente".to_owned())
}

#[cfg(test)]
mod tests;
