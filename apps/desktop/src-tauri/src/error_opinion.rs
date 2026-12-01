//! Parecer local do erro: GGUF/Ollama lê o log sanitizado e devolve causa e ação.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error_search::SearchHit;
use crate::paths::AppPaths;
use crate::text_model;

const TIMEOUT: Duration = Duration::from_secs(45);
const LOG_LIMIT: usize = 4_000;
const STDERR_LINES: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorOpinion {
    pub causa: String,
    #[serde(default)]
    pub driver: String,
    pub acao: String,
    #[serde(default)]
    pub confianca: String,
}

#[derive(Deserialize)]
struct ModelOpinion {
    #[serde(alias = "cause")]
    causa: String,
    #[serde(default, alias = "gpu")]
    driver: String,
    #[serde(alias = "action")]
    acao: String,
    #[serde(default, alias = "confidence")]
    confianca: String,
}

/// Lê o log e as fontes no modelo de texto local. Só corre no clique.
///
/// # Errors
///
/// Falha se não houver modelo ≥ 3B, se o JSON for inválido ou se o processo recusar.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub async fn error_opinion(
    log: String,
    hits: Vec<SearchHit>,
    database: tauri::State<'_, Database>,
    paths: tauri::State<'_, AppPaths>,
) -> Result<ErrorOpinion, String> {
    let database = database.inner().clone();
    let paths = paths.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let sanitized = sanitize_log(&log);
        if sanitized.is_empty() {
            return Err("log vazio".to_owned());
        }
        let cache = cache_path(&paths.state.join("debug"), &sanitized, &hits);
        if let Some(stored) = read_cache(&cache) {
            return Ok(stored);
        }
        let models = crate::models::libraries(&paths, &database);
        let opinion =
            generate(&sanitized, &hits, &models).ok_or_else(|| "sem parecer".to_owned())?;
        let _ = write_cache(&cache, &opinion);
        Ok(opinion)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn generate(log: &str, hits: &[SearchHit], models: &[PathBuf]) -> Option<ErrorOpinion> {
    let prompt = instruction(log, hits);
    let raw = if let Some(command) = text_model::caption_cmd() {
        text_model::complete(&command, &[], &prompt, TIMEOUT)?
    } else if let Some(model) = text_model::listed_ollama()
        .as_deref()
        .and_then(text_model::opinion_ollama_model)
    {
        ollama_complete(&model, &prompt)?
    } else {
        let binary = text_model::llama_binary()?;
        let gguf = text_model::opinion_gguf(models)?;
        text_model::complete(
            &binary,
            &[
                "-m",
                gguf.to_str()?,
                "-n",
                "400",
                "--no-display-prompt",
                "-p",
                &prompt,
            ],
            "",
            TIMEOUT,
        )?
    };
    parse_opinion(&raw)
}

fn ollama_complete(model: &str, prompt: &str) -> Option<String> {
    let quiet = [
        "run",
        "--nowordwrap",
        "--think=false",
        "--hidethinking",
        model,
        prompt,
    ];
    if let Some(raw) = text_model::complete("ollama", &quiet, "", TIMEOUT) {
        return Some(raw);
    }
    text_model::complete(
        "ollama",
        &["run", "--nowordwrap", "--think=false", model, prompt],
        "",
        TIMEOUT,
    )
}

fn instruction(log: &str, hits: &[SearchHit]) -> String {
    let mut text = String::from(
        "Analise este erro técnico de geração local de imagem. Não invente. \
Se não souber, use confianca baixa. Responda só JSON: \
{\"causa\":\"...\",\"driver\":\"...\",\"acao\":\"...\",\"confianca\":\"baixa|media|alta\"}. \
Não use prompt nem arquivo de imagem. Só o log e as fontes.\n\nLog:\n",
    );
    text.push_str(log);
    text.push_str("\n\nFontes:\n");
    if hits.is_empty() {
        text.push_str("(nenhuma)\n");
    } else {
        for (index, hit) in hits.iter().enumerate() {
            text.push_str(&(index + 1).to_string());
            text.push_str(". ");
            text.push_str(&hit.title);
            text.push_str(" — ");
            text.push_str(&hit.url);
            text.push('\n');
        }
    }
    text
}

fn sanitize_log(log: &str) -> String {
    let mut header = Vec::new();
    let mut stderr = Vec::new();
    let mut in_stderr = false;
    for line in log.lines() {
        if line.contains("--- stderr") {
            in_stderr = true;
            continue;
        }
        if line.contains("--- stdout") {
            in_stderr = false;
            continue;
        }
        if !keep_line(line) {
            continue;
        }
        if in_stderr {
            stderr.push(line);
        } else {
            header.push(line);
        }
    }
    let start = stderr.len().saturating_sub(STDERR_LINES);
    let mut out = header.join("\n");
    if start < stderr.len() {
        if !out.is_empty() {
            out.push_str("\n--- stderr ---\n");
        }
        out.push_str(&stderr[start..].join("\n"));
    }
    out.chars().take(LOG_LIMIT).collect()
}

fn keep_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    if lower.contains("prompt") || lower.contains("negative") {
        return false;
    }
    ![".png", ".jpg", ".jpeg", ".webp", ".bmp"]
        .iter()
        .any(|ext| lower.contains(ext))
}

fn parse_opinion(raw: &str) -> Option<ErrorOpinion> {
    let stripped = text_model::strip_think(raw);
    let json = json_object(&stripped)?;
    let parsed: ModelOpinion = serde_json::from_str(&json).ok()?;
    let causa = parsed.causa.trim().to_owned();
    let acao = parsed.acao.trim().to_owned();
    if causa.is_empty() || acao.is_empty() {
        return None;
    }
    let confianca = match parsed.confianca.trim().to_ascii_lowercase().as_str() {
        "alta" | "high" => "alta",
        "media" | "média" | "medium" => "media",
        _ => "baixa",
    };
    Some(ErrorOpinion {
        causa,
        driver: parsed.driver.trim().to_owned(),
        acao,
        confianca: confianca.to_owned(),
    })
}

fn json_object(raw: &str) -> Option<String> {
    let start = raw.find('{')?;
    let end = raw.rfind('}')?;
    if end <= start {
        return None;
    }
    Some(raw[start..=end].to_owned())
}

fn cache_path(directory: &Path, log: &str, hits: &[SearchHit]) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    log.hash(&mut hasher);
    for hit in hits {
        hit.url.hash(&mut hasher);
    }
    directory.join(format!("parecer_{:x}.json", hasher.finish()))
}

fn read_cache(path: &Path) -> Option<ErrorOpinion> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn write_cache(path: &Path, opinion: &ErrorOpinion) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(
        path,
        serde_json::to_vec_pretty(opinion).map_err(std::io::Error::other)?,
    )
}

#[cfg(test)]
mod tests {
    use super::{parse_opinion, sanitize_log};
    use crate::error_search::SearchHit;
    use std::path::Path;

    #[test]
    fn tira_prompt_e_imagem_do_log() {
        let log = "\
Classificação: native-crash
  prompt: a red apple
  consulta: rocm SIGSEGV
--- stderr ---
linha1
linha2.png
HSA_STATUS_ERROR
";
        let clean = sanitize_log(log);
        assert!(clean.contains("consulta: rocm SIGSEGV"));
        assert!(clean.contains("HSA_STATUS_ERROR"));
        assert!(!clean.contains("red apple"));
        assert!(!clean.contains("linha2.png"));
    }

    #[test]
    fn le_o_json_mesmo_com_cerca() {
        let raw = "```json\n{\"causa\":\"ISA do HIP\",\"driver\":\"MIOpen\",\"acao\":\"usar Vulkan\",\"confianca\":\"alta\"}\n```";
        let opinion = parse_opinion(raw).expect("json");
        assert_eq!(opinion.causa, "ISA do HIP");
        assert_eq!(opinion.driver, "MIOpen");
        assert_eq!(opinion.acao, "usar Vulkan");
        assert_eq!(opinion.confianca, "alta");
    }

    #[test]
    fn recusa_json_sem_causa() {
        assert!(parse_opinion("{\"acao\":\"esperar\"}").is_none());
    }

    #[test]
    fn o_cache_fica_ao_lado_do_log() {
        let hits = [SearchHit {
            title: "MIOpen".to_owned(),
            source: "github.com".to_owned(),
            url: "https://github.com/ROCm/MIOpen".to_owned(),
        }];
        let path = super::cache_path(Path::new("/tmp/debug"), "log", &hits);
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        assert!(name.starts_with("parecer_"));
        assert!(
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        );
    }
}
