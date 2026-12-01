//! Compara o hardware gravado no setup com o que a máquina tem agora.

use serde::Serialize;
use voxel_hardware::{HardwareSignature, profile_for, shift};

use crate::db::Database;

const HARDWARE_KEY: &str = "hardware";

/// Mudança que a interface mostra no aviso e na tela de setup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareChange {
    pub gpu: Option<String>,
    pub driver: Option<String>,
    pub rocm: Option<String>,
    pub profile: String,
    pub previous_profile: Option<String>,
}

/// Grava o retrato atual para a próxima abertura.
///
/// # Errors
///
/// Falha se o JSON ou o banco não puderem ser gravados.
pub fn store(database: &Database, machine: &voxel_hardware::MachineReport) -> Result<(), String> {
    let encoded = serde_json::to_string(&HardwareSignature::from_machine(machine))
        .map_err(|error| error.to_string())?;
    database
        .set_setup_flag(HARDWARE_KEY, &encoded)
        .map_err(|error| error.to_string())
}

/// Se o setup já terminou e GPU, driver ou `ROCm` mudaram, devolve o aviso.
///
/// Sem retrato gravado, registra o atual e não avisa: instalações antigas não devem
/// pedir para refazer só porque o campo ainda não existia.
///
/// # Errors
///
/// Falha se o banco não puder ser lido ou gravado.
pub fn inspect(database: &Database) -> Result<Option<HardwareChange>, String> {
    let completed = database
        .setup_flag("completed")
        .map_err(|error| error.to_string())?
        .as_deref()
        == Some("1");
    if !completed {
        return Ok(None);
    }
    let machine = voxel_hardware::detect();
    let current = HardwareSignature::from_machine(&machine);
    let stored = database
        .setup_flag(HARDWARE_KEY)
        .map_err(|error| error.to_string())?;
    let Some(stored) = stored else {
        store(database, &machine)?;
        return Ok(None);
    };
    let previous = serde_json::from_str(&stored).unwrap_or_default();
    let Some(found) = shift(&previous, &current) else {
        return Ok(None);
    };
    Ok(Some(HardwareChange {
        gpu: found.gpu,
        driver: found.driver.filter(|value| !value.is_empty()),
        rocm: found.rocm.filter(|value| !value.is_empty()),
        profile: profile_for(&machine.gpus).id().to_owned(),
        previous_profile: database
            .setup_flag("profile")
            .map_err(|error| error.to_string())?,
    }))
}

#[cfg(test)]
mod tests {
    use super::{inspect, store};
    use crate::db::Database;

    fn open() -> Database {
        let database = Database::open_in_memory().unwrap();
        database.migrate().unwrap();
        database
    }

    #[test]
    fn sem_setup_concluido_nao_avisa() {
        let database = open();
        assert!(inspect(&database).unwrap().is_none());
    }

    #[test]
    fn retrato_igual_nao_avisa_e_retrato_antigo_avisa() {
        let database = open();
        database.set_setup_flag("completed", "1").unwrap();
        database.set_setup_flag("profile", "intermediario").unwrap();
        let machine = voxel_hardware::detect();
        store(&database, &machine).unwrap();
        assert!(inspect(&database).unwrap().is_none());

        database
            .set_setup_flag(
                "hardware",
                r#"{"gpus":[{"name":"GPU antiga","device_id":1}],"drivers":[],"rocm_version":null}"#,
            )
            .unwrap();
        let change = inspect(&database).unwrap().expect("mudança");
        assert_eq!(change.previous_profile.as_deref(), Some("intermediario"));
        assert!(
            change.gpu.is_some() || change.driver.is_some() || change.rocm.is_some(),
            "{change:?}"
        );
    }
}
