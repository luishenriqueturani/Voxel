//! Executa um modelo de texto local (GGUF, Ollama ou `VOXEL_CAPTION_CMD`).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const TITLE_GGUF_BYTES: u64 = 2_000_000_000;
const OPINION_GGUF_MIN: u64 = 1_500_000_000;
const OPINION_GGUF_MAX: u64 = 8_000_000_000;
const OPINION_BILLIONS: f32 = 3.0;

/// Completa um pedido de texto. Sem sucesso, devolve `None`.
#[must_use]
pub fn complete(bin: &str, args: &[&str], stdin_text: &str, limit: Duration) -> Option<String> {
    let mut child = Command::new(bin);
    child
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if !stdin_text.is_empty() {
        child.stdin(Stdio::piped());
    }
    let mut spawned = child.spawn().ok()?;
    if !stdin_text.is_empty()
        && let Some(mut stdin) = spawned.stdin.take()
    {
        let _ = stdin.write_all(stdin_text.as_bytes());
    }
    let mut stdout = spawned.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut raw = String::new();
        let _ = stdout.read_to_string(&mut raw);
        raw
    });
    let Some(status) = wait_limited(&mut spawned, limit) else {
        let _ = spawned.kill();
        let _ = spawned.wait();
        let _ = reader.join();
        return None;
    };
    if !status.success() {
        let _ = reader.join();
        return None;
    }
    reader.join().ok()
}

/// Binário do llama.cpp no PATH.
#[must_use]
pub fn llama_binary() -> Option<String> {
    for name in ["llama-cli", "llama-completion", "llama-run"] {
        let Ok(status) = Command::new(name)
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
        else {
            continue;
        };
        if status.success() {
            return Some(name.to_owned());
        }
    }
    None
}

/// GGUF pequeno, para o título do prompt.
#[must_use]
pub fn small_text_gguf(dirs: &[PathBuf]) -> Option<PathBuf> {
    let mut found = Vec::new();
    for dir in dirs {
        collect_gguf(dir, 0, TITLE_GGUF_BYTES, &mut found);
    }
    found.sort_by_key(|(bytes, _)| *bytes);
    found
        .into_iter()
        .map(|(_, path)| path)
        .find(|path| !image_weight(path))
}

/// GGUF ≥ 3B, para o parecer do erro.
#[must_use]
pub fn opinion_gguf(dirs: &[PathBuf]) -> Option<PathBuf> {
    let mut found = Vec::new();
    for dir in dirs {
        collect_gguf(dir, 0, OPINION_GGUF_MAX, &mut found);
    }
    found.sort_by_key(|(bytes, _)| *bytes);
    found.into_iter().find_map(|(bytes, path)| {
        if image_weight(&path) {
            return None;
        }
        let name_ok =
            billions(&path.display().to_string()).is_some_and(|count| count >= OPINION_BILLIONS);
        let size_ok = bytes >= OPINION_GGUF_MIN;
        (name_ok || size_ok).then_some(path)
    })
}

/// Há modelo de texto capaz o bastante para o parecer.
#[must_use]
pub fn can_opinion(dirs: &[PathBuf]) -> bool {
    if caption_cmd().is_some() {
        return true;
    }
    if listed_ollama().is_some_and(|list| opinion_ollama_model(&list).is_some()) {
        return true;
    }
    opinion_gguf(dirs).is_some()
}

/// Primeiro modelo do `ollama list`.
#[must_use]
pub fn first_ollama_model(list: &str) -> Option<String> {
    ollama_rows(list)
        .into_iter()
        .map(|(name, _, _)| name)
        .next()
}

/// Primeiro modelo Ollama com ≥ 3B parâmetros.
#[must_use]
pub fn opinion_ollama_model(list: &str) -> Option<String> {
    ollama_rows(list)
        .into_iter()
        .find_map(|(name, params, bytes)| {
            let from_name = params.is_some_and(|count| count >= OPINION_BILLIONS);
            let from_size = bytes.is_some_and(|size| size >= OPINION_GGUF_MIN);
            (from_name || from_size).then_some(name)
        })
}

/// Saída de `ollama list`, se o binário responder.
#[must_use]
pub fn listed_ollama() -> Option<String> {
    let listed = Command::new("ollama")
        .arg("list")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    listed
        .status
        .success()
        .then(|| String::from_utf8_lossy(&listed.stdout).into_owned())
}

/// Comando do usuário para o título/parecer.
#[must_use]
pub fn caption_cmd() -> Option<String> {
    std::env::var("VOXEL_CAPTION_CMD")
        .ok()
        .filter(|value| !value.is_empty())
}

/// Remove blocos `<think>` da saída.
#[must_use]
pub fn strip_think(raw: &str) -> String {
    let mut out = String::new();
    let mut rest = raw;
    while let Some(start) = rest.find("<think>") {
        out.push_str(&rest[..start]);
        let after = &rest[start + "<think>".len()..];
        if let Some(end) = after.find("</think>") {
            rest = &after[end + "</think>".len()..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

/// Contagem de bilhões no nome (`:3b`, `3.8b`, `qwen2.5-7b`).
#[must_use]
pub fn billions(name: &str) -> Option<f32> {
    let lower = name.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if !bytes[index].is_ascii_digit() {
            index += 1;
            continue;
        }
        let start = index;
        while index < bytes.len() && (bytes[index].is_ascii_digit() || bytes[index] == b'.') {
            index += 1;
        }
        if index < bytes.len() && bytes[index] == b'b' {
            let before = start
                .checked_sub(1)
                .and_then(|pos| lower.as_bytes().get(pos).copied());
            let ok_before = before.is_none_or(|ch| !ch.is_ascii_alphanumeric());
            let after = bytes.get(index + 1).copied();
            let ok_after = after.is_none_or(|ch| !ch.is_ascii_alphanumeric());
            if ok_before && ok_after {
                let number: f32 = lower[start..index].parse().ok()?;
                if number > 0.0 && number < 200.0 {
                    return Some(number);
                }
            }
        }
        index += 1;
    }
    None
}

#[must_use]
pub fn image_weight(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    [
        "flux",
        "sdxl",
        "sd3",
        "unet",
        "vae",
        "qwen-image",
        "qwen_image",
        "stable-diffusion",
    ]
    .iter()
    .any(|needle| name.contains(needle))
}

fn collect_gguf(dir: &Path, depth: u8, max_bytes: u64, found: &mut Vec<(u64, PathBuf)>) {
    if depth > 4 || found.len() >= 24 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            collect_gguf(&path, depth + 1, max_bytes, found);
            continue;
        }
        if path
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("gguf"))
        {
            let bytes = std::fs::metadata(&path).map_or(u64::MAX, |meta| meta.len());
            if bytes > 0 && bytes <= max_bytes {
                found.push((bytes, path));
            }
        }
    }
}

fn ollama_rows(list: &str) -> Vec<(String, Option<f32>, Option<u64>)> {
    list.lines()
        .skip(1)
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let name = parts.next()?.to_owned();
            let _id = parts.next();
            let size_num = parts.next();
            let size_unit = parts.next();
            let size = size_num.and_then(|num| {
                if num.chars().any(|ch| ch.is_ascii_alphabetic()) {
                    parse_size(num)
                } else {
                    size_unit.and_then(|unit| parse_size(&format!("{num}{unit}")))
                }
            });
            Some((name.clone(), billions(&name), size))
        })
        .collect()
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn parse_size(text: &str) -> Option<u64> {
    let lower = text.trim().to_ascii_lowercase();
    let (number, unit) = lower.split_at(lower.find(|ch: char| ch.is_ascii_alphabetic())?);
    let value: f64 = number.trim().parse().ok()?;
    let factor = match unit.trim() {
        "kb" => 1_000.0,
        "mb" => 1_000_000.0,
        "gb" => 1_000_000_000.0,
        "tb" => 1_000_000_000_000.0,
        _ => return None,
    };
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    Some(value.mul_add(factor, 0.0).clamp(0.0, 9.0e18).round() as u64)
}

fn wait_limited(child: &mut Child, limit: Duration) -> Option<std::process::ExitStatus> {
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if started.elapsed() >= limit => return None,
            Ok(None) => std::thread::sleep(Duration::from_millis(40)),
            Err(_) => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{billions, first_ollama_model, image_weight, opinion_ollama_model};
    use std::path::Path;

    #[test]
    fn le_os_bilhoes_do_nome() {
        assert_eq!(billions("llama3.2:1b"), Some(1.0));
        assert_eq!(billions("qwen2.5:7b-instruct"), Some(7.0));
        assert_eq!(billions("phi3:3.8b"), Some(3.8));
        assert_eq!(billions("tinyllama"), None);
    }

    #[test]
    fn o_parecer_pula_modelo_de_1b() {
        let list = "NAME ID SIZE\nllama3.2:1b abc 1.3GB\nqwen2.5:7b def 4.7GB\n";
        assert_eq!(first_ollama_model(list).as_deref(), Some("llama3.2:1b"));
        assert_eq!(opinion_ollama_model(list).as_deref(), Some("qwen2.5:7b"));
        assert_eq!(opinion_ollama_model("NAME\nllama3.2:1b abc 1.3GB\n"), None);
    }

    #[test]
    fn o_gguf_de_imagem_nao_serve_de_texto() {
        assert!(image_weight(Path::new("/tmp/qwen-image-2.1-Q4.gguf")));
        assert!(!image_weight(Path::new("/tmp/qwen2-7b-instruct.gguf")));
    }
}
