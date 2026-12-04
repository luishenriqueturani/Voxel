use serde::{Deserialize, Serialize};
use voxel_hardware::{
    AttemptState, Combination, CompatibilityMemory, ImageBackend, ImageSetup, ModelSuggestion,
    ProbeVerdict, Profile, SETUP_CONFIGURATION, SETUP_MODEL, hardware_line, image_setup,
    suggestions_for,
};

use crate::db::Database;
use crate::probe::{SdBinaries, run_probe, run_probe_with};

/// Um passo mostrado na tela de boas-vindas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupStep {
    pub id: String,
    pub state: String,
    pub detail: String,
}

/// Estado do setup para a interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupSnapshot {
    pub completed: bool,
    pub profile: Option<String>,
    pub backend: Option<String>,
    pub steps: Vec<SetupStep>,
    pub catalog: Vec<ProfileCatalog>,
}

/// Modelos sugeridos para um perfil.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileCatalog {
    pub profile: String,
    pub models: Vec<ModelSuggestion>,
}

/// Escolha confirmada na boas-vindas. Perfil e backend vazios mantêm o que o teste escolheu.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupChoices {
    pub models: Vec<String>,
    pub profile: Option<String>,
    pub backend: Option<String>,
}

/// Resultado da geração de teste que encerra o setup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupConfirmation {
    pub completed: bool,
    /// PNG em base64, presente quando a geração passou.
    pub image: Option<String>,
    pub outcome: String,
    pub detail: String,
}

/// Lê se o setup já foi concluído.
///
/// # Errors
///
/// Falha se o banco não puder ser lido.
pub fn status(database: &Database) -> Result<SetupSnapshot, String> {
    Ok(SetupSnapshot {
        completed: database
            .setup_flag("completed")
            .map_err(|error| error.to_string())?
            .as_deref()
            == Some("1"),
        profile: database
            .setup_flag("profile")
            .map_err(|error| error.to_string())?,
        backend: database
            .setup_flag("backend")
            .map_err(|error| error.to_string())?,
        steps: Vec::new(),
        catalog: catalog(),
    })
}

/// Motores prontos para o teste e a linha que a boas-vindas mostra.
pub struct PreparedSetup {
    pub bins: SdBinaries,
    pub engines: SetupStep,
}

/// Baixa o `sd-cli` que falta e aponta o teste para um SD 1.5 da biblioteca.
///
/// # Errors
///
/// Falha se os diretórios do aplicativo não puderem ser resolvidos.
pub fn prepare(database: &Database, mut note: impl FnMut(&str)) -> Result<PreparedSetup, String> {
    let app_paths = crate::paths::AppPaths::from_env().map_err(|error| error.to_string())?;
    let machine = voxel_hardware::detect();
    let found = crate::probe::discover();
    let report = crate::engines::ensure(
        &app_paths.data,
        &machine,
        |id| match id {
            "vulkan" => found.vulkan.clone(),
            "rocm" => found.rocm.clone(),
            "cpu" => found.cpu.clone(),
            _ => None,
        },
        &mut note,
    );
    let mut bins = crate::probe::discover();
    crate::probe::adopt_model(&mut bins, &crate::models::libraries(&app_paths, database));
    let names = ready_names(&bins);
    let has_model = bins.model.as_ref().is_some_and(|path| path.is_file());
    let detail = report.summary(&names, has_model);
    let state = if report.failed.iter().any(|(id, _)| id == "Vulkan") {
        "failed"
    } else {
        "done"
    };
    Ok(PreparedSetup {
        bins,
        engines: SetupStep {
            id: "engines".to_owned(),
            state: state.to_owned(),
            detail,
        },
    })
}

fn ready_names(bins: &SdBinaries) -> Vec<&str> {
    let mut names = Vec::new();
    if bins.vulkan.is_some() {
        names.push("Vulkan");
    }
    if bins.rocm.is_some() {
        names.push("ROCm");
    }
    if bins.cpu.is_some() {
        names.push("CPU");
    }
    names
}

/// Detecta o hardware, testa os backends em processo isolado e grava o que quebrou.
///
/// # Errors
///
/// Falha se o banco não puder ser lido ou gravado.
pub fn execute(
    database: &Database,
    paths: &SdBinaries,
    mut emit: impl FnMut(&SetupStep),
) -> Result<SetupSnapshot, String> {
    let machine = voxel_hardware::detect();
    let line = hardware_line(&machine);
    emit(&SetupStep {
        id: "hardware".to_owned(),
        state: "done".to_owned(),
        detail: line.clone(),
    });

    let mut memory = CompatibilityMemory::default();
    for row in database
        .compatibility_failures()
        .map_err(|error| error.to_string())?
    {
        memory.record_failure(
            Combination {
                model: row.model,
                backend: row.backend,
                configuration: row.configuration,
            },
            row.detail,
        );
    }

    let work_root = std::env::temp_dir().join("voxel-setup");
    let model = paths.model.clone();
    let outcome = image_setup(
        &machine,
        &mut memory,
        SETUP_MODEL,
        SETUP_CONFIGURATION,
        |backend| {
            emit(&SetupStep {
                id: backend.id().to_owned(),
                state: "running".to_owned(),
                detail: String::new(),
            });
            let verdict = match (model.as_deref(), paths.for_backend(backend)) {
                (Some(model_path), Some(binary)) => {
                    run_probe(binary, model_path, backend, &work_root.join(backend.id()))
                }
                _ => ProbeVerdict::Unavailable,
            };
            if let ProbeVerdict::Failed(detail) = &verdict {
                let _ =
                    database.record_failure(SETUP_MODEL, backend.id(), SETUP_CONFIGURATION, detail);
            }
            emit(&step_for(backend, &verdict));
            verdict
        },
    );

    if let Some(backend) = outcome.chosen {
        database
            .set_setup_flag("backend", backend.id())
            .map_err(|error| error.to_string())?;
        database
            .set_setup_flag("recommended", backend.id())
            .map_err(|error| error.to_string())?;
    }
    database
        .set_setup_flag("profile", outcome.profile.id())
        .map_err(|error| error.to_string())?;
    Ok(snapshot(false, &line, &outcome))
}

/// Grava a escolha do usuário e gera uma imagem pequena no backend confirmado.
///
/// # Errors
///
/// Falha se o banco não puder ser gravado ou se o perfil e o backend não existirem.
pub fn confirm(
    database: &Database,
    paths: &SdBinaries,
    choices: &SetupChoices,
    mut emit: impl FnMut(&SetupStep),
) -> Result<SetupConfirmation, String> {
    let profile = chosen_profile(database, choices)?;
    let backend = chosen_backend(database, choices)?;
    let models = accepted_models(profile, &choices.models);
    database
        .set_setup_flag("profile", profile.id())
        .map_err(|error| error.to_string())?;
    database
        .set_setup_flag("models", &models)
        .map_err(|error| error.to_string())?;
    let Some(backend) = backend else {
        return Ok(finished(false, None, "no_backend", String::new()));
    };
    database
        .set_setup_flag("backend", backend.id())
        .map_err(|error| error.to_string())?;
    let (Some(binary), Some(model)) = (paths.for_backend(backend), paths.model.as_deref()) else {
        return Ok(finished(false, None, "missing", String::new()));
    };
    let work = std::env::temp_dir()
        .join("voxel-setup-final")
        .join(backend.id());
    emit(&test_step("running", "devices"));
    match run_probe_with(binary, model, backend, &work, |note| {
        emit(&test_step("running", note));
    }) {
        ProbeVerdict::Passed => {
            let bytes =
                std::fs::read(work.join("output.png")).map_err(|error| error.to_string())?;
            database
                .set_setup_flag("completed", "1")
                .map_err(|error| error.to_string())?;
            crate::hardware_change::store(database, &voxel_hardware::detect())?;
            emit(&test_step("passed", ""));
            Ok(finished(
                true,
                Some(encode_base64(&bytes)),
                "passed",
                String::new(),
            ))
        }
        ProbeVerdict::Failed(detail) => {
            database
                .record_failure(SETUP_MODEL, backend.id(), SETUP_CONFIGURATION, &detail)
                .map_err(|error| error.to_string())?;
            emit(&test_step("failed", ""));
            Ok(finished(false, None, "failed", detail))
        }
        ProbeVerdict::Unavailable => {
            emit(&test_step("unavailable", ""));
            Ok(finished(false, None, "missing", String::new()))
        }
    }
}

fn snapshot(completed: bool, hardware: &str, outcome: &ImageSetup) -> SetupSnapshot {
    let mut steps = vec![SetupStep {
        id: "hardware".to_owned(),
        state: "done".to_owned(),
        detail: hardware.to_owned(),
    }];
    for attempt in &outcome.attempts {
        let (state, detail) = match &attempt.state {
            AttemptState::Unavailable => ("unavailable", String::new()),
            AttemptState::Passed => ("passed", String::new()),
            AttemptState::Failed(detail) => ("failed", detail.clone()),
            AttemptState::Skipped => ("skipped", String::new()),
            AttemptState::NotNeeded => ("not_needed", String::new()),
        };
        steps.push(SetupStep {
            id: attempt.backend.id().to_owned(),
            state: state.to_owned(),
            detail,
        });
    }
    steps.push(SetupStep {
        id: "profile".to_owned(),
        state: "done".to_owned(),
        detail: outcome.profile.id().to_owned(),
    });
    SetupSnapshot {
        completed,
        profile: Some(outcome.profile.id().to_owned()),
        backend: outcome.chosen.map(|backend| backend.id().to_owned()),
        steps,
        catalog: catalog(),
    }
}

fn catalog() -> Vec<ProfileCatalog> {
    [
        Profile::Minimo,
        Profile::Basico,
        Profile::Intermediario,
        Profile::Avancado,
        Profile::Alto,
    ]
    .into_iter()
    .map(|profile| ProfileCatalog {
        profile: profile.id().to_owned(),
        models: suggestions_for(profile).to_vec(),
    })
    .collect()
}

fn chosen_profile(database: &Database, choices: &SetupChoices) -> Result<Profile, String> {
    let stored = database
        .setup_flag("profile")
        .map_err(|error| error.to_string())?;
    let id = choices
        .profile
        .as_deref()
        .or(stored.as_deref())
        .ok_or("perfil desconhecido")?;
    Profile::from_id(id).ok_or_else(|| "perfil desconhecido".to_owned())
}

fn chosen_backend(
    database: &Database,
    choices: &SetupChoices,
) -> Result<Option<ImageBackend>, String> {
    let stored = database
        .setup_flag("backend")
        .map_err(|error| error.to_string())?;
    let Some(id) = choices.backend.as_deref().or(stored.as_deref()) else {
        return Ok(None);
    };
    ImageBackend::from_id(id)
        .map(Some)
        .ok_or_else(|| "backend desconhecido".to_owned())
}

fn accepted_models(profile: Profile, requested: &[String]) -> String {
    suggestions_for(profile)
        .iter()
        .filter(|model| requested.iter().any(|id| id == model.id))
        .map(|model| model.id)
        .collect::<Vec<_>>()
        .join(",")
}

fn finished(
    completed: bool,
    image: Option<String>,
    outcome: &str,
    detail: String,
) -> SetupConfirmation {
    SetupConfirmation {
        completed,
        image,
        outcome: outcome.to_owned(),
        detail,
    }
}

pub(crate) fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    let mut index = 0;
    while index + 3 <= bytes.len() {
        let chunk = (u32::from(bytes[index]) << 16)
            | (u32::from(bytes[index + 1]) << 8)
            | u32::from(bytes[index + 2]);
        push_chunk(&mut out, TABLE, chunk, 4);
        index += 3;
    }
    let rest = &bytes[index..];
    if rest.len() == 1 {
        push_chunk(&mut out, TABLE, u32::from(rest[0]) << 16, 2);
        out.push_str("==");
    } else if rest.len() == 2 {
        let chunk = (u32::from(rest[0]) << 16) | (u32::from(rest[1]) << 8);
        push_chunk(&mut out, TABLE, chunk, 3);
        out.push('=');
    }
    out
}

fn push_chunk(out: &mut String, table: &[u8; 64], chunk: u32, chars: usize) {
    for shift in [18, 12, 6, 0].into_iter().take(chars) {
        let index = usize::try_from((chunk >> shift) & 63).unwrap_or(0);
        out.push(char::from(table[index]));
    }
}

fn step_for(backend: ImageBackend, verdict: &ProbeVerdict) -> SetupStep {
    let (state, detail) = match verdict {
        ProbeVerdict::Unavailable => ("unavailable", String::new()),
        ProbeVerdict::Passed => ("passed", String::new()),
        ProbeVerdict::Failed(detail) => ("failed", detail.clone()),
    };
    SetupStep {
        id: backend.id().to_owned(),
        state: state.to_owned(),
        detail,
    }
}

fn test_step(state: &str, detail: &str) -> SetupStep {
    SetupStep {
        id: "test".to_owned(),
        state: state.to_owned(),
        detail: detail.to_owned(),
    }
}

#[cfg(test)]
#[path = "setup_tests.rs"]
mod tests;
