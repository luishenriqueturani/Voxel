//! Título curto do prompt recente. A imagem não espera este passo.

use std::path::PathBuf;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::db::Database;
use crate::paths::AppPaths;
use crate::text_model;

const TITLE_LIMIT: usize = 60;
const TITLE_WORDS: usize = 6;
const TITLE_EVENT: &str = "prompt://title";
const TITLE_TIMEOUT: Duration = Duration::from_secs(25);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PromptTitlePayload {
    prompt: String,
    title: String,
}

/// Gera o título em segundo plano. Falha silenciosa: o prompt continua como está.
pub fn schedule(app: &AppHandle, database: &Database, paths: &AppPaths, prompt: &str) {
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return;
    }
    if database
        .prompt_title(prompt)
        .ok()
        .flatten()
        .is_some_and(|title| kept_title(&title, prompt))
    {
        return;
    }
    let app = app.clone();
    let database = database.clone();
    let prompt = prompt.to_owned();
    let models = crate::models::libraries(paths, &database);
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(title) = caption_of(&prompt, &models)
            && database.set_prompt_title(&prompt, &title).is_ok()
        {
            let _ = app.emit(TITLE_EVENT, PromptTitlePayload { prompt, title });
        }
    });
}

fn caption_of(prompt: &str, models: &[PathBuf]) -> Option<String> {
    if let Some(command) = text_model::caption_cmd() {
        return text_model::complete(&command, &[], prompt, TITLE_TIMEOUT)
            .and_then(|raw| clean_title(&raw, prompt));
    }
    caption_gguf(prompt, models)
        .or_else(|| caption_ollama(prompt))
        .or_else(|| heuristic_title(prompt))
}

fn caption_gguf(prompt: &str, models: &[PathBuf]) -> Option<String> {
    let binary = text_model::llama_binary()?;
    let model = text_model::small_text_gguf(models)?;
    let raw = text_model::complete(
        &binary,
        &[
            "-m",
            model.to_str()?,
            "-n",
            "24",
            "--no-display-prompt",
            "-p",
            &instruction(prompt),
        ],
        "",
        TITLE_TIMEOUT,
    )?;
    clean_title(&raw, prompt)
}

fn caption_ollama(prompt: &str) -> Option<String> {
    let list = text_model::listed_ollama()?;
    let model = text_model::first_ollama_model(&list)?;
    let prompt_text = instruction(prompt);
    let quiet = [
        "run",
        "--nowordwrap",
        "--think=false",
        "--hidethinking",
        model.as_str(),
        prompt_text.as_str(),
    ];
    if let Some(title) = text_model::complete("ollama", &quiet, "", TITLE_TIMEOUT)
        .and_then(|raw| clean_title(&raw, prompt))
    {
        return Some(title);
    }
    text_model::complete(
        "ollama",
        &[
            "run",
            "--nowordwrap",
            "--think=false",
            model.as_str(),
            prompt_text.as_str(),
        ],
        "",
        TITLE_TIMEOUT,
    )
    .and_then(|raw| clean_title(&raw, prompt))
}

fn instruction(prompt: &str) -> String {
    format!(
        "Write a 3-6 word image title. Do not copy the prompt. Reply with the title only.\n{prompt}"
    )
}

fn is_noise_line(line: &str) -> bool {
    let lower = line.trim().to_ascii_lowercase();
    lower.is_empty()
        || lower.starts_with("título")
        || lower.starts_with("thinking")
        || lower.starts_with("pensando")
        || matches!(lower.as_str(), "think" | "reasoning" | "wait" | "hmm")
}

fn kept_title(title: &str, prompt: &str) -> bool {
    usable_title(title) && !echoes_prompt(title, prompt)
}

fn usable_title(title: &str) -> bool {
    let trimmed = title.trim();
    !trimmed.is_empty() && !is_noise_line(trimmed)
}

fn echoes_prompt(title: &str, prompt: &str) -> bool {
    let title = title.trim().to_ascii_lowercase();
    let prompt = prompt.trim().to_ascii_lowercase();
    if title.chars().count() < 16 {
        return false;
    }
    prompt.starts_with(&title) || title.starts_with(&prompt)
}

fn clip_words(title: &str, max: usize) -> String {
    let words: Vec<&str> = title.split_whitespace().collect();
    if words.len() <= max {
        return title.trim().to_owned();
    }
    words.into_iter().take(max).collect::<Vec<_>>().join(" ")
}

fn heuristic_title(prompt: &str) -> Option<String> {
    let first = prompt.split(',').next()?.trim();
    let words = first.split_whitespace().count();
    if !(2..=TITLE_WORDS).contains(&words) {
        return None;
    }
    let chars = first.chars().count();
    if !(8..=40).contains(&chars) {
        return None;
    }
    kept_title(first, prompt).then(|| first.to_owned())
}

fn clean_title(raw: &str, prompt: &str) -> Option<String> {
    let stripped = text_model::strip_think(raw);
    let line = stripped
        .lines()
        .map(str::trim)
        .find(|line| !is_noise_line(line))?;
    let trimmed = line.trim_matches(|mark| mark == '"' || mark == '\'' || mark == '.');
    let mut title = clip_words(&trimmed.replace('\n', " "), TITLE_WORDS);
    if title.chars().count() > TITLE_LIMIT {
        title = title.chars().take(TITLE_LIMIT).collect();
    }
    let title = title.trim().to_owned();
    kept_title(&title, prompt).then_some(title)
}

#[cfg(test)]
mod tests {
    use super::{clean_title, heuristic_title};

    #[test]
    fn o_titulo_fica_curto_e_sem_aspas() {
        assert_eq!(
            clean_title("  \"gato no telhado.\"  \n", "um gato"),
            Some("gato no telhado".to_owned())
        );
        assert_eq!(clean_title("\n\n", "um gato"), None);
    }

    #[test]
    fn ignora_o_raciocinio_e_pega_o_titulo() {
        assert_eq!(
            clean_title("Thinking\ngato no telhado\n", "um gato"),
            Some("gato no telhado".to_owned())
        );
        assert_eq!(
            clean_title(
                "<think>\nlongo raciocínio\n</think>\nfelino no telhado\n",
                "um gato"
            ),
            Some("felino no telhado".to_owned())
        );
        assert_eq!(clean_title("Thinking\n", "um gato"), None);
        assert_eq!(clean_title("Thinking...\n", "um gato"), None);
    }

    #[test]
    fn recusa_o_prompt_copiado() {
        let prompt = "Female mage, age 21, cheerful expression, Bright yellow eyes";
        assert_eq!(clean_title(prompt, prompt), None);
        assert_eq!(heuristic_title(prompt).as_deref(), Some("Female mage"));
        assert_eq!(heuristic_title("um gato"), None);
    }
}
