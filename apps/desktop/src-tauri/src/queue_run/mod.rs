//! Executa a fila: um passo por vez, loga falha isolada, nunca abre o modal.

use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use tauri::AppHandle;

use crate::db::{Database, QueueItem, QueueJob, QueueOutput, QueueResolved};
use crate::generate::{self, GenerateRequest};
use crate::mesh::{self, MeshOptimize};
use crate::paths::AppPaths;
use voxel_queue::{
    Action, cancelled, close_image_phase, job_finished, lighten_mesh, lighten_resolution,
    next_action, record_failure, record_images, record_mesh, vram_error,
};

const SIDE_MIN: u32 = 256;
const SIDE_MAX: u32 = 1024;
const SIDE_STEP: u32 = 64;

/// Acorda o laço da fila depois de enfileirar um fluxo.
#[derive(Default)]
pub struct QueuePump {
    lock: Mutex<()>,
    wake: Condvar,
}

impl QueuePump {
    /// Acorda o worker da fila.
    pub fn notify(&self) {
        self.wake.notify_one();
    }

    /// Espera o próximo enfileiramento ou o intervalo de varredura.
    pub fn wait(&self, timeout: Duration) {
        let guard = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = self.wake.wait_timeout(guard, timeout);
    }
}

/// Worker real: gera no sd-cli e na malha, e grava log sem abrir o modal.
pub struct LiveExecutor<'a> {
    app: &'a AppHandle,
    database: &'a Database,
    paths: &'a AppPaths,
}

impl<'a> LiveExecutor<'a> {
    /// Liga o worker ao app, ao banco e aos caminhos da sessão.
    #[must_use]
    pub fn new(app: &'a AppHandle, database: &'a Database, paths: &'a AppPaths) -> Self {
        Self {
            app,
            database,
            paths,
        }
    }
}

impl QueueExecutor for LiveExecutor<'_> {
    fn generate(
        &self,
        item_id: &str,
        resolved: &QueueResolved,
        start: u32,
        remaining: u32,
    ) -> Result<ImageBatch, String> {
        let (width, height) = frame_size(resolved.resolution, &resolved.aspect);
        let seed = parse_seed(&resolved.seed).map(|value| value.saturating_add(i64::from(start)));
        let database = self.database.clone();
        let item = item_id.to_owned();
        let mut done = start;
        let image = generate::generate(
            self.app,
            self.database,
            self.paths,
            &GenerateRequest {
                prompt: resolved.prompt.clone(),
                negative_prompt: if resolved.negative.is_empty() {
                    None
                } else {
                    Some(resolved.negative.clone())
                },
                model_id: resolved.model_2d.clone(),
                width,
                height,
                steps: u32::try_from(resolved.steps).unwrap_or(20),
                cfg: resolved.cfg,
                seed,
                count: remaining.max(1),
                mode: String::new(),
                strength: 0.75,
                source_path: None,
                mask_png: None,
                backend: String::new(),
                family: String::new(),
                output_dir: resolved.output_dir.clone(),
                loras: resolved.loras.clone(),
            },
            &mut |file| {
                done = done.saturating_add(1);
                let _ = database.note_queue_image(
                    &item,
                    &QueueOutput {
                        path: file.path.clone(),
                        seed: Some(file.seed),
                    },
                    done,
                );
            },
        )?;
        Ok(ImageBatch {
            finished: image.finished,
            outputs: image
                .images
                .into_iter()
                .map(|file| QueueOutput {
                    path: file.path,
                    seed: Some(file.seed),
                })
                .collect(),
        })
    }

    fn mesh(&self, image: &str, optimize: bool) -> Result<QueueOutput, String> {
        let options = optimize.then_some(MeshOptimize {
            triangles: 10_000,
            texture_size: 1024,
        });
        let files = mesh::from_image(
            self.app,
            self.paths,
            &[image.to_owned()],
            image,
            options,
            "triposr",
            false,
        )?;
        Ok(QueueOutput {
            path: files.glb_path,
            seed: None,
        })
    }

    fn write_log(&self, summary: &str, detail: &str) -> Result<String, String> {
        // Sem `error://show`: o relatório da fila lê estes arquivos depois.
        let body = format!("Fila\nItem: {summary}\n{detail}\n");
        crate::debug_log::write_debug(&self.paths.state.join("debug"), &body)
            .map(|path| path.display().to_string())
            .map_err(|error| error.to_string())
    }
}

fn parse_seed(value: &str) -> Option<i64> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        trimmed.parse().ok()
    }
}

fn frame_size(resolution: i64, aspect: &str) -> (u32, u32) {
    let (width_ratio, height_ratio) = match aspect {
        "4:3" => (4, 3),
        "3:2" => (3, 2),
        "16:9" => (16, 9),
        "21:9" => (21, 9),
        "3:4" => (3, 4),
        "2:3" => (2, 3),
        "9:16" => (9, 16),
        "9:21" => (9, 21),
        _ => (1, 1),
    };
    let long_side = width_ratio.max(height_ratio);
    let resolution = u32::try_from(resolution).unwrap_or(512);
    (
        snap_side(resolution * width_ratio / long_side),
        snap_side(resolution * height_ratio / long_side),
    )
}

fn snap_side(value: u32) -> u32 {
    let clamped = value.clamp(SIDE_MIN, SIDE_MAX);
    let rounded = clamped.saturating_add(SIDE_STEP / 2) / SIDE_STEP * SIDE_STEP;
    rounded.clamp(SIDE_MIN, SIDE_MAX)
}

/// Quem gera imagem e malha. Os testes usam um dublê; o app usa o worker real.
pub trait QueueExecutor {
    /// Gera as imagens que ainda faltam neste item.
    ///
    /// # Errors
    ///
    /// Falha se o worker recusar o pedido.
    fn generate(
        &self,
        item_id: &str,
        resolved: &QueueResolved,
        start: u32,
        remaining: u32,
    ) -> Result<ImageBatch, String>;

    /// Gera a malha de uma variação já pronta.
    ///
    /// # Errors
    ///
    /// Falha se o worker 3D recusar o pedido.
    fn mesh(&self, image: &str, optimize: bool) -> Result<QueueOutput, String>;

    /// Grava o log da falha isolada, sem emitir o evento do modal.
    ///
    /// # Errors
    ///
    /// Falha se o arquivo de log não puder ser criado.
    fn write_log(&self, summary: &str, detail: &str) -> Result<String, String>;
}

/// Imagens que saíram e se o lote tentou todas as posições pedidas.
pub struct ImageBatch {
    pub outputs: Vec<QueueOutput>,
    pub finished: bool,
}

enum Step {
    Outputs {
        outputs: Vec<QueueOutput>,
        close_images: bool,
    },
    Failed(String),
    Stopped,
}

/// Roda o próximo passo do job ativo. `false` quando a fila está ociosa.
///
/// # Errors
///
/// Falha se o banco recusar a escrita.
pub fn drive_step(database: &Database, executor: &dyn QueueExecutor) -> Result<bool, String> {
    let Some(job) = database
        .active_queue_job()
        .map_err(|error| error.to_string())?
    else {
        return Ok(false);
    };
    let mut progress = Database::queue_progress(&job);
    let Some((index, action)) = next_action(&progress) else {
        return close_or_retry(database, &job);
    };
    let item = job
        .items
        .get(index)
        .ok_or_else(|| "item de fila ausente".to_owned())?;
    database
        .mark_queue_running(&job.id)
        .map_err(|error| error.to_string())?;
    database
        .mark_queue_item_busy(&item.id, action)
        .map_err(|error| error.to_string())?;
    let current = progress.get(index).ok_or("item de fila ausente")?;
    match run_action(database, executor, item, action, current)? {
        Step::Stopped => {
            database
                .release_unstarted_item(&item.id)
                .map_err(|error| error.to_string())?;
            return Ok(false);
        }
        Step::Outputs {
            outputs,
            close_images,
        } => {
            let added = u32::try_from(outputs.len()).unwrap_or(0);
            if let Some(state) = progress.get_mut(index) {
                match action {
                    Action::Images => {
                        record_images(state, added);
                        if close_images {
                            close_image_phase(state);
                        }
                    }
                    Action::Mesh => record_mesh(state),
                }
            }
            let state = progress.get(index).ok_or("item de fila ausente")?;
            database
                .record_queue_success(&item.id, action, &outputs, state)
                .map_err(|error| error.to_string())?;
        }
        Step::Failed(error) => {
            let log = executor.write_log(&item.prompt, &error)?;
            if let Some(state) = progress.get_mut(index) {
                record_failure(state);
            }
            database
                .record_queue_failure(&item.id, &log, &error)
                .map_err(|error| error.to_string())?;
        }
    }
    let updated = database
        .queue_job(&job.id)
        .map_err(|error| error.to_string())?;
    if job_finished(&Database::queue_progress(&updated), updated.end_retry) {
        database
            .finish_queue_job(&job.id)
            .map_err(|error| error.to_string())?;
    }
    Ok(true)
}

fn close_or_retry(database: &Database, job: &QueueJob) -> Result<bool, String> {
    if !job.end_retry {
        let retried = database
            .apply_end_retry(&job.id)
            .map_err(|error| error.to_string())?;
        if next_action(&Database::queue_progress(&retried)).is_some() {
            return Ok(true);
        }
    }
    database
        .finish_queue_job(&job.id)
        .map_err(|error| error.to_string())?;
    Ok(false)
}

fn run_action(
    database: &Database,
    executor: &dyn QueueExecutor,
    item: &QueueItem,
    action: Action,
    current: &voxel_queue::ItemProgress,
) -> Result<Step, String> {
    let mut resolved = item.resolved.clone();
    let mut remaining = current.count.saturating_sub(current.images).max(1);
    loop {
        let result = match action {
            Action::Images => executor.generate(&item.id, &resolved, current.images, remaining),
            Action::Mesh => {
                let image = item
                    .image_paths
                    .get(usize::try_from(current.meshes).unwrap_or(0))
                    .ok_or_else(|| "imagem ausente".to_owned())?;
                executor
                    .mesh(image, resolved.postprocess)
                    .map(|output| ImageBatch {
                        outputs: vec![output],
                        finished: true,
                    })
            }
        };
        match result {
            Ok(batch) => {
                let saved = u32::try_from(batch.outputs.len()).unwrap_or(0);
                let close_images =
                    matches!(action, Action::Images) && batch.finished && saved < remaining;
                return Ok(Step::Outputs {
                    outputs: batch.outputs,
                    close_images,
                });
            }
            Err(error) if cancelled(&error) => return Ok(Step::Stopped),
            Err(error) if vram_error(&error) && lighten(&mut resolved, action, &mut remaining) => {
                database
                    .update_queue_resolved(&item.id, &resolved)
                    .map_err(|err| err.to_string())?;
            }
            Err(error) => return Ok(Step::Failed(error)),
        }
    }
}

fn lighten(resolved: &mut QueueResolved, action: Action, remaining: &mut u32) -> bool {
    match action {
        Action::Images => {
            let Some(next) = lighten_resolution(u32::try_from(resolved.resolution).unwrap_or(512))
            else {
                return false;
            };
            resolved.resolution = i64::from(next);
            *remaining = 1;
            true
        }
        Action::Mesh => {
            let Some(next) = lighten_mesh(resolved.postprocess) else {
                return false;
            };
            resolved.postprocess = next;
            true
        }
    }
}

/// Roda até acabar o job ativo.
///
/// # Errors
///
/// Falha se um passo não puder ser gravado.
pub fn drive_until_idle(database: &Database, executor: &dyn QueueExecutor) -> Result<(), String> {
    while drive_step(database, executor)? {}
    Ok(())
}

#[cfg(test)]
mod tests;
