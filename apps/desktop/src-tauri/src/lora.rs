//! Adaptadores `LoRA` de estilo, sem alterar o protocolo HTTP do worker.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::models;
use crate::probe::SdBinaries;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoraPick {
    pub id: String,
    #[serde(default = "one")]
    pub strength: f64,
}

fn one() -> f64 {
    1.0
}

/// Resolve os IDs para arquivos no disco.
///
/// # Errors
///
/// Falha se algum adaptador não estiver na pasta de modelos.
pub fn resolve(
    folders: &[PathBuf],
    picks: &[LoraPick],
    bins: &SdBinaries,
) -> Result<Vec<(PathBuf, f64)>, String> {
    let mut found = Vec::new();
    for pick in picks {
        let id = pick.id.trim();
        if id.is_empty() {
            continue;
        }
        let path = resolve_one(folders, id, bins)?;
        found.push((path, clamp_strength(pick.strength)));
        if found.len() >= 4 {
            break;
        }
    }
    Ok(found)
}

/// Prefixa o prompt com `<lora:caminho:força>` para o worker achar o arquivo.
#[must_use]
pub fn tagged_prompt(prompt: &str, model: &Path, adapters: &[(PathBuf, f64)]) -> String {
    let mut prefix = String::new();
    for (path, strength) in adapters {
        if path == model {
            continue;
        }
        let _ = write!(prefix, "<lora:{}:{strength}> ", path.display());
    }
    prefix.push_str(prompt);
    prefix
}

fn resolve_one(folders: &[PathBuf], model_id: &str, bins: &SdBinaries) -> Result<PathBuf, String> {
    if let Ok(path) = models::resolve_weight(folders, model_id) {
        return Ok(path);
    }
    if model_id == "sd15"
        && let Some(path) = &bins.model
    {
        return Ok(path.clone());
    }
    Err(format!("LoRA ausente: {model_id}"))
}

/// Item com `None` herda os do fluxo; `Some([])` zera; `Some([...])` substitui.
#[must_use]
pub fn inherit(item: Option<&[LoraPick]>, flow: &[LoraPick]) -> Vec<LoraPick> {
    let source = item.unwrap_or(flow);
    source
        .iter()
        .filter(|pick| !pick.id.trim().is_empty())
        .take(4)
        .map(|pick| LoraPick {
            id: pick.id.clone(),
            strength: clamp_strength(pick.strength),
        })
        .collect()
}

/// Lê o JSON da coluna ou de um arquivo de fluxo.
#[must_use]
pub fn from_json(text: &str) -> Vec<LoraPick> {
    serde_json::from_str(text).unwrap_or_default()
}

/// Grava o JSON da coluna.
///
/// # Errors
///
/// Falha se a lista não puder ser serializada.
pub fn to_json(picks: &[LoraPick]) -> Result<String, String> {
    serde_json::to_string(picks).map_err(|_| "LoRA inválido".to_owned())
}

fn clamp_strength(value: f64) -> f64 {
    if !value.is_finite() {
        return 1.0;
    }
    (value.clamp(0.0, 2.0) * 20.0).round() / 20.0
}

#[cfg(test)]
mod tests {
    use super::{LoraPick, tagged_prompt};
    use std::path::{Path, PathBuf};

    #[test]
    fn ignora_o_adaptador_que_ja_e_o_modelo() {
        let model = Path::new("/tmp/omni-lora.safetensors");
        let adapters = vec![(model.to_path_buf(), 1.0)];
        assert_eq!(tagged_prompt("um gato", model, &adapters), "um gato");
    }

    #[test]
    fn prefixa_o_caminho_absoluto() {
        let model = Path::new("/tmp/v1-5.safetensors");
        let lora = PathBuf::from("/models/estilo.safetensors");
        let text = tagged_prompt("um gato", model, &[(lora, 0.8)]);
        assert_eq!(text, "<lora:/models/estilo.safetensors:0.8> um gato");
    }

    #[test]
    fn o_item_herda_ou_zera_os_do_fluxo() {
        let flow = [LoraPick {
            id: "estilo".to_owned(),
            strength: 0.8,
        }];
        assert_eq!(super::inherit(None, &flow), flow.to_vec());
        assert!(super::inherit(Some(&[]), &flow).is_empty());
        let own = [LoraPick {
            id: "outro".to_owned(),
            strength: 1.5,
        }];
        assert_eq!(super::inherit(Some(&own), &flow), own.to_vec());
    }

    #[test]
    fn o_id_vazio_nao_entra() {
        let bins = crate::probe::SdBinaries {
            vulkan: None,
            rocm: None,
            cuda: None,
            cpu: None,
            model: None,
        };
        let picks = [LoraPick {
            id: "  ".to_owned(),
            strength: 1.0,
        }];
        assert!(super::resolve(&[], &picks, &bins).unwrap().is_empty());
    }
}
