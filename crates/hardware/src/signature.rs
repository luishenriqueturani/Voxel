//! Retrato curto da GPU, do driver e do `ROCm`, para perceber troca de máquina.

use serde::{Deserialize, Serialize};

use crate::report::MachineReport;

/// GPU usada na comparação: o nome que o usuário vê e o id que distingue placas iguais.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuKey {
    pub name: String,
    pub device_id: u32,
}

/// O que estava na máquina quando o setup foi concluído.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct HardwareSignature {
    pub gpus: Vec<GpuKey>,
    pub drivers: Vec<String>,
    pub rocm_version: Option<String>,
}

impl HardwareSignature {
    /// Monta o retrato a partir da detecção atual.
    #[must_use]
    pub fn from_machine(machine: &MachineReport) -> Self {
        Self {
            gpus: machine
                .gpus
                .iter()
                .map(|gpu| GpuKey {
                    name: gpu.name.clone(),
                    device_id: gpu.device_id,
                })
                .collect(),
            drivers: machine
                .os
                .drivers
                .iter()
                .map(|driver| format!("{} {}", driver.name, driver.version))
                .collect(),
            rocm_version: machine.rocm_version.clone(),
        }
    }
}

/// O que mudou entre dois retratos. Campo ausente significa que aquele item ficou igual.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardwareShift {
    pub gpu: Option<String>,
    pub driver: Option<String>,
    pub rocm: Option<String>,
}

/// Diferença visível entre o setup gravado e o hardware de agora.
#[must_use]
pub fn shift(previous: &HardwareSignature, current: &HardwareSignature) -> Option<HardwareShift> {
    let gpu = (previous.gpus != current.gpus).then(|| gpu_label(&current.gpus));
    let driver = (previous.drivers != current.drivers).then(|| current.drivers.join(", "));
    let rocm = (previous.rocm_version != current.rocm_version)
        .then(|| current.rocm_version.clone().unwrap_or_default());
    if gpu.is_none() && driver.is_none() && rocm.is_none() {
        None
    } else {
        Some(HardwareShift { gpu, driver, rocm })
    }
}

fn gpu_label(gpus: &[GpuKey]) -> String {
    let names: Vec<&str> = gpus
        .iter()
        .map(|gpu| gpu.name.as_str())
        .filter(|name| !name.is_empty())
        .collect();
    if names.is_empty() {
        "CPU".to_owned()
    } else {
        names.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::{GpuKey, HardwareSignature, shift};

    fn key(name: &str, device_id: u32) -> GpuKey {
        GpuKey {
            name: name.to_owned(),
            device_id,
        }
    }

    #[test]
    fn gpu_nova_aparece_no_desvio() {
        let previous = HardwareSignature {
            gpus: vec![key("RX 7600", 1)],
            drivers: vec!["radv Mesa 26".to_owned()],
            rocm_version: Some("6.3".to_owned()),
        };
        let current = HardwareSignature {
            gpus: vec![key("RTX 4070", 2)],
            drivers: previous.drivers.clone(),
            rocm_version: previous.rocm_version.clone(),
        };
        let found = shift(&previous, &current).expect("mudança");
        assert_eq!(found.gpu.as_deref(), Some("RTX 4070"));
        assert!(found.driver.is_none());
        assert!(found.rocm.is_none());
        assert!(shift(&previous, &previous).is_none());
    }

    #[test]
    fn driver_e_rocm_novos_entram_no_desvio() {
        let previous = HardwareSignature {
            gpus: vec![key("RX 7600", 1)],
            drivers: vec!["radv Mesa 26".to_owned()],
            rocm_version: Some("6.3".to_owned()),
        };
        let current = HardwareSignature {
            gpus: previous.gpus.clone(),
            drivers: vec!["radv Mesa 27".to_owned()],
            rocm_version: Some("6.4".to_owned()),
        };
        let found = shift(&previous, &current).expect("mudança");
        assert!(found.gpu.is_none());
        assert_eq!(found.driver.as_deref(), Some("radv Mesa 27"));
        assert_eq!(found.rocm.as_deref(), Some("6.4"));
    }
}
