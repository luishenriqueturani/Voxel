mod background;
mod caption;
mod db;
mod debug_log;
mod diagnosis;
mod engines;
mod error_opinion;
mod error_search;
mod flows;
mod generate;
mod hardware_change;
mod history;
mod image_job;
mod inhibit;
mod live_job;
mod lora;
mod menu;
mod mesh;
mod models;
mod output;
pub mod paths;
mod probe;
mod python_env;
mod queue;
mod queue_finish;
mod queue_power;
mod queue_run;
mod setup;
mod status;
mod templates;
mod text_model;
mod upscale;

use std::collections::HashMap;
use std::sync::Mutex;

use background::{open_edit_image, remove_background};
use db::{Database, SettingsUpdate, UserSettings};
use history::{
    has_older_prompts, list_gallery, list_gallery_facets, list_older_prompts, list_prompt_images,
    list_recent_prompts, set_prompt_favorite,
};
use menu::{build_menu, default_labels};
use paths::AppPaths;
use probe::discover;
use setup::{SetupChoices, SetupConfirmation, SetupSnapshot};
use tauri::{AppHandle, Emitter, Manager, State};
use upscale::upscale_images;
use voxel_logging::{AppLog, DEFAULT_RETENTION_DAYS};
use voxel_models::{Catalog, Kind};

#[derive(Default)]
struct SetupGate(Mutex<()>);

/// Inicia a aplicação Tauri.
///
/// # Panics
///
/// Encerra o processo se o Tauri não conseguir inicializar a janela principal.
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| boot(app))
        .invoke_handler(tauri::generate_handler![
            set_menu_labels,
            get_settings,
            update_settings,
            power_limit_notice,
            setup_status,
            run_setup,
            confirm_setup,
            reset_setup,
            inspect_hardware,
            image_backend_choice,
            set_image_backend,
            restore_image_backend,
            generate_image,
            inspect_generation,
            cancel_generation,
            generation_defaults,
            open_edit_image,
            remove_background,
            upscale_images,
            list_recent_prompts,
            has_older_prompts,
            list_older_prompts,
            list_prompt_images,
            set_prompt_favorite,
            list_gallery,
            list_gallery_facets,
            machine_status,
            copy_generation,
            hf_token_status,
            set_hf_token,
            download_model,
            models::hub_cmd::search_hub_models,
            models::hub_cmd::download_hub_model,
            list_models,
            import_model,
            remove_model,
            move_model,
            models_directory,
            set_models_directory,
            models::dir::list_models_libraries,
            models::dir::add_models_library,
            models::dir::forget_models_library,
            models::dir::recommend_models_library,
            python_env::python_environment_status,
            python_env::note_3d_intent,
            python_env::await_python_environment,
            python_env::reinstall_python_environment,
            python_env::remove_python_environment,
            mesh::mesh_from_image,
            templates::list_templates,
            templates::create_template,
            templates::update_template,
            templates::duplicate_template,
            templates::rename_template,
            templates::delete_template,
            flows::list_flows,
            flows::create_flow,
            flows::update_flow,
            flows::delete_flow,
            flows::import_flow_file,
            flows::export_flow_file,
            queue::enqueue_flow,
            queue::active_queue_job,
            queue::unfinished_queue_job,
            queue::list_unfinished_queue_jobs,
            queue::pause_queue,
            queue::resume_queue,
            queue::resume_queue_job,
            queue::cancel_queue,
            queue::reorder_queue_items,
            queue::latest_queue_job,
            queue::enqueue_mesh_picks,
            queue::queue_thumbnails,
            queue::queue_preview,
            record_debug,
            error_search::search_error,
            error_opinion::error_opinion,
            diagnosis::diagnostic_snapshot
        ])
        .run(tauri::generate_context!())
        .expect("falha ao iniciar a aplicação Tauri");
}

fn boot(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let paths = AppPaths::from_env()?;
    paths.create_all()?;
    let app_log = AppLog::start(&paths.state.join("logs"), DEFAULT_RETENTION_DAYS)?;
    app.manage(app_log);
    let database = Database::open(&paths.data.join("voxel.db"))?;
    database.migrate()?;
    app.manage(database);
    app.manage(paths);
    app.manage(SetupGate::default());
    app.manage(live_job::LiveJobs::default());
    app.manage(python_env::Environment::default());
    app.manage(queue_run::QueuePump::default());
    let handle = app.handle().clone();
    app.manage(Mutex::new(
        std::thread::Builder::new()
            .name("voxel-queue".into())
            .spawn(move || queue_power::pump(&handle))?,
    ));
    let menu = build_menu(app.handle(), &default_labels())?;
    app.set_menu(menu)?;
    app.on_menu_event(|app, event| {
        if event.id.0 == "file.quit" {
            app.exit(0);
            return;
        }
        let _ = app.emit("menu://action", event.id.0.clone());
    });
    Ok(())
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn set_menu_labels(app: AppHandle, labels: HashMap<String, String>) -> Result<(), String> {
    let menu = build_menu(&app, &labels).map_err(|error| error.to_string())?;
    app.set_menu(menu).map_err(|error| error.to_string())?;
    Ok(())
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn get_settings(database: State<'_, Database>) -> Result<UserSettings, String> {
    database.settings().map_err(|error| error.to_string())
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn update_settings(
    database: State<'_, Database>,
    update: SettingsUpdate,
) -> Result<UserSettings, String> {
    database
        .update_settings(&update)
        .map_err(|error| error.to_string())
}

/// Nome da GPU que deve receber o aviso de power limit de 300 W, se houver.
#[tauri::command]
fn power_limit_notice() -> Option<String> {
    let machine = voxel_hardware::detect();
    let caps = voxel_hardware::read_power_caps(&machine.gpus);
    voxel_hardware::power_notice(&machine.gpus, &caps).map(|notice| notice.gpu_name)
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn setup_status(database: State<'_, Database>) -> Result<SetupSnapshot, String> {
    setup::status(&database)
}

/// Fora da thread da janela, para a lista de passos pintar durante os testes.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
async fn run_setup(app: AppHandle, database: State<'_, Database>) -> Result<SetupSnapshot, String> {
    let database = database.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let gate = app.state::<SetupGate>();
        let _hold = gate.0.lock().map_err(|_| "setup ocupado".to_owned())?;
        if setup::status(&database)?.completed {
            return setup::status(&database);
        }
        let prepared = setup::prepare(&database, |detail| {
            let _ = app.emit(
                "setup://progress",
                setup::SetupStep {
                    id: "engines".to_owned(),
                    state: "installing".to_owned(),
                    detail: detail.to_owned(),
                },
            );
        })?;
        let mut snapshot = setup::execute(&database, &prepared.bins, |step| {
            let _ = app.emit("setup://progress", step);
        })?;
        snapshot.steps.insert(1, prepared.engines);
        Ok(snapshot)
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Fora da thread da janela, para o progresso da imagem de teste pintar.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
async fn confirm_setup(
    app: AppHandle,
    database: State<'_, Database>,
    choices: SetupChoices,
) -> Result<SetupConfirmation, String> {
    let database = database.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let gate = app.state::<SetupGate>();
        let _hold = gate.0.lock().map_err(|_| "setup ocupado".to_owned())?;
        let prepared = setup::prepare(&database, |detail| {
            let _ = app.emit(
                "setup://progress",
                setup::SetupStep {
                    id: "engines".to_owned(),
                    state: "installing".to_owned(),
                    detail: detail.to_owned(),
                },
            );
        })?;
        setup::confirm(&database, &prepared.bins, &choices, |step| {
            let _ = app.emit("setup://progress", step);
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn reset_setup(database: State<'_, Database>) -> Result<(), String> {
    database.reset_setup().map_err(|error| error.to_string())
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn inspect_hardware(
    database: State<'_, Database>,
) -> Result<Option<hardware_change::HardwareChange>, String> {
    hardware_change::inspect(&database)
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn image_backend_choice(
    database: State<'_, Database>,
) -> Result<generate::ImageBackendChoice, String> {
    generate::backend_choice(&database)
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn set_image_backend(
    database: State<'_, Database>,
    backend: String,
) -> Result<generate::ImageBackendChoice, String> {
    generate::set_backend(&database, &backend)
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn record_debug(paths: State<'_, AppPaths>, body: String) -> Result<String, String> {
    debug_log::write_debug(&paths.state.join("debug"), &body)
        .map(|path| path.display().to_string())
        .map_err(|error| error.to_string())
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn restore_image_backend(
    database: State<'_, Database>,
) -> Result<generate::ImageBackendChoice, String> {
    generate::restore_backend(&database)
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn inspect_generation(
    database: State<'_, Database>,
    paths: State<'_, AppPaths>,
    model_id: String,
    family: String,
    backend: String,
) -> Result<generate::ModelCheck, String> {
    generate::inspect(&database, &paths, &model_id, &family, &backend)
}

/// Fora da thread da janela, para a prévia pintar a cada passo.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
async fn generate_image(
    app: AppHandle,
    database: State<'_, Database>,
    paths: State<'_, AppPaths>,
    request: generate::GenerateRequest,
) -> Result<generate::GeneratedImage, String> {
    let database = database.inner().clone();
    let paths = paths.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        generate::generate(&app, &database, &paths, &request, &mut |_| {})
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn generation_defaults(database: State<'_, Database>) -> voxel_hardware::GenerationDefaults {
    generate::generation_defaults(&database)
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn cancel_generation(jobs: State<'_, live_job::LiveJobs>) {
    jobs.request_stop();
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn machine_status(database: State<'_, Database>) -> Result<status::MachineStatus, String> {
    status::read_status(&database)
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn copy_generation(source: String, destination: String) -> Result<(), String> {
    output::copy_generation(
        std::path::Path::new(&source),
        std::path::Path::new(&destination),
    )
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn hf_token_status(database: State<'_, Database>) -> Result<bool, String> {
    models::token_configured(&database)
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn set_hf_token(database: State<'_, Database>, token: String) -> Result<bool, String> {
    models::store_token(&database, &token)
}

/// Fora da thread da janela, para o progresso pintar enquanto o arquivo chega.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
async fn download_model(
    app: AppHandle,
    database: State<'_, Database>,
    paths: State<'_, AppPaths>,
    model_id: String,
    confirmed: bool,
) -> Result<String, String> {
    let database = database.inner().clone();
    let paths = paths.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let saved = models::download(&app, &database, &paths, &model_id, confirmed)?;
        if Catalog::bundled().ok().is_some_and(|catalog| {
            catalog
                .get(&model_id)
                .is_some_and(|model| model.kind == Kind::Mesh)
        }) {
            app.state::<python_env::Environment>()
                .note(&app, python_env::Intent::ModelDownload);
        }
        Ok(saved)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn list_models(
    database: State<'_, Database>,
    paths: State<'_, AppPaths>,
) -> Result<Vec<models::ListedModel>, String> {
    let mut listed = models::list_models(
        &models::libraries(&paths, &database),
        &models::current_facts(),
    )?;
    if discover().model.is_some()
        && let Some(model) = listed.iter_mut().find(|model| model.id == "sd15")
    {
        model.installed = true;
    }
    Ok(listed)
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn import_model(
    database: State<'_, Database>,
    paths: State<'_, AppPaths>,
    path: String,
    library: Option<String>,
) -> Result<models::ListedModel, String> {
    let facts = models::current_facts();
    let dirs = models::libraries(&paths, &database);
    let last = database
        .models_library_last()
        .map_err(|error| error.to_string())?;
    let (listed, dest) = models::import_into(
        &dirs,
        std::path::Path::new(&path),
        library.as_deref(),
        last.as_deref(),
        &facts,
    )?;
    database
        .set_models_library_last(Some(&dest.display().to_string()))
        .map_err(|error| error.to_string())?;
    Ok(listed)
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn remove_model(
    database: State<'_, Database>,
    paths: State<'_, AppPaths>,
    filename: String,
) -> Result<(), String> {
    models::remove_from_any(&models::libraries(&paths, &database), &filename)
}

/// Fora da thread da janela, para o progresso pintar enquanto os arquivos passam.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
async fn move_model(
    app: AppHandle,
    database: State<'_, Database>,
    paths: State<'_, AppPaths>,
    filename: String,
    library: String,
) -> Result<(), String> {
    let database = database.inner().clone();
    let paths = paths.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        models::move_with_progress(&app, &database, &paths, &filename, &library)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
fn models_directory(
    database: State<'_, Database>,
    paths: State<'_, AppPaths>,
) -> Result<String, String> {
    models::ensure_models_dir(&models::folder(&paths, &database))
        .map(|path| path.display().to_string())
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
async fn set_models_directory(
    database: State<'_, Database>,
    paths: State<'_, AppPaths>,
    path: String,
    move_files: bool,
) -> Result<String, String> {
    let database = database.inner().clone();
    let paths = paths.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        models::set_folder(&paths, &database, std::path::Path::new(&path), move_files)
            .map(|folder| folder.display().to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}
