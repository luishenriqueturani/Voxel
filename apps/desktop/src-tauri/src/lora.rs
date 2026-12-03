//! Adaptadores `LoRA` de estilo, sem alterar o protocolo HTTP do worker.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::models;
use crate::output::UsedLora;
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

const IGNORED_EVENT: &str = "generation://lora-ignored";

#[derive(Debug, Clone, Serialize)]
struct IgnoredLoras {
    files: Vec<String>,
}

/// Avisa a janela dos `LoRA`s que o motor carregou sem aplicar nada nesta imagem.
pub fn report_ignored(app: &AppHandle, output: &Path) -> Vec<String> {
    let files = take_ignored(output);
    if !files.is_empty() {
        let _ = app.emit(
            IGNORED_EVENT,
            IgnoredLoras {
                files: files.clone(),
            },
        );
    }
    files
}

/// `LoRA`s do pedido para os metadados, marcando os que o motor ignorou.
#[must_use]
pub fn used(picks: &[LoraPick], ignored: &[String]) -> Vec<UsedLora> {
    picks
        .iter()
        .filter(|pick| !pick.id.trim().is_empty())
        .map(|pick| {
            let stem = Path::new(&pick.id)
                .file_stem()
                .and_then(|stem| stem.to_str());
            UsedLora {
                id: pick.id.clone(),
                strength: clamp_strength(pick.strength),
                ignored: stem.is_some_and(|stem| ignored.iter().any(|name| name == stem)),
            }
        })
        .collect()
}

/// Lê e apaga o aviso que o worker deixa ao lado da imagem.
fn take_ignored(output: &Path) -> Vec<String> {
    // Mesmo nome de `workers/sdcpp/src/lora_log.rs`.
    let sidecar = PathBuf::from(format!("{}.lora-ignorado", output.display()));
    let Ok(text) = std::fs::read_to_string(&sidecar) else {
        return Vec::new();
    };
    let _ = std::fs::remove_file(&sidecar);
    text.lines()
        .filter_map(|line| {
            Path::new(line.trim())
                .file_stem()?
                .to_str()
                .map(ToOwned::to_owned)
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
    fn le_e_apaga_o_aviso_do_worker() {
        let dir = std::env::temp_dir().join(format!("voxel-lora-aviso-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let output = dir.join("imagem_01.png");
        let sidecar = dir.join("imagem_01.png.lora-ignorado");
        std::fs::write(
            &sidecar,
            "/m/Kafka_honkai_flux.safetensors\n/tmp/b/estilo.safetensors",
        )
        .unwrap();
        assert_eq!(
            super::take_ignored(&output),
            ["Kafka_honkai_flux", "estilo"]
        );
        assert!(!sidecar.exists());
        assert!(super::take_ignored(&output).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn os_metadados_marcam_o_lora_ignorado() {
        let picks = [
            LoraPick {
                id: "hub/Naznut/Pony_LORAs/Kafka_honkai_flux.safetensors".to_owned(),
                strength: 0.8,
            },
            LoraPick {
                id: "hub/WarmBloodAban/Qwen2.1_Anime_consistency.safetensors".to_owned(),
                strength: 1.0,
            },
        ];
        let used = super::used(&picks, &["Kafka_honkai_flux".to_owned()]);
        assert!(used[0].ignored);
        assert!(!used[1].ignored);
        assert!((used[0].strength - 0.8).abs() < f64::EPSILON);
        let json = serde_json::to_value(&used).unwrap();
        assert_eq!(json[0]["ignored"], true);
        assert!(json[1].get("ignored").is_none());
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
