//! Empresta o VAE e os codificadores de texto de outro pacote instalado no Hub.
//!
//! Todo Flux.1 usa o mesmo VAE, o CLIP-L e o T5. O Qwen Image usa o próprio VAE e o
//! LLM. Um arquivo só do transformer roda com as peças da família correspondente.

use std::path::{Path, PathBuf};

use super::{ModelParts, components_in, is_qwen_image, read_index};

/// VAE do Flux (`ae.safetensors`) e o Qwen3 4B, em qualquer pacote do mesmo Hub.
pub fn borrow_z_image(model: &Path, parts: &mut ModelParts) {
    if parts.vae.is_some() && parts.llm.is_some() {
        return;
    }
    let Some(hub) = model
        .ancestors()
        .find(|dir| dir.file_name() == Some("hub".as_ref()))
    else {
        return;
    };
    let mut dirs = vec![hub.to_path_buf()];
    for _ in 0..5 {
        if parts.vae.is_some() && parts.llm.is_some() {
            return;
        }
        let mut next = Vec::new();
        for dir in dirs {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    next.push(path);
                    continue;
                }
                take_z_piece(model, &path, parts);
            }
        }
        dirs = next;
    }
}

fn take_z_piece(model: &Path, path: &Path, parts: &mut ModelParts) {
    if path == model {
        return;
    }
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return;
    };
    let name = name.to_ascii_lowercase();
    if parts.vae.is_none() && (name == "ae.safetensors" || name == "ae.sft") {
        parts.vae = Some(path.to_path_buf());
        return;
    }
    let weight = super::weight_name(&name);
    let qwen3 = name.contains("qwen") && (name.contains("4b") || name.contains("3_4b"));
    if parts.llm.is_none() && weight && qwen3 {
        parts.llm = Some(path.to_path_buf());
    }
}

pub fn borrow_missing(model: &Path, parts: &mut ModelParts) {
    let Some(hub) = model
        .ancestors()
        .find(|dir| dir.file_name() == Some("hub".as_ref()))
    else {
        return;
    };
    if is_qwen_image(model) {
        if parts.vae.is_some() && parts.llm.is_some() {
            return;
        }
        fill(hub, parts, is_qwen, |parts, found| {
            parts.vae = parts.vae.take().or(found.vae);
            parts.llm = parts.llm.take().or(found.llm);
            parts.tokenizer = parts.tokenizer.take().or(found.tokenizer);
            parts.vae.is_some() && parts.llm.is_some()
        });
        return;
    }
    if parts.vae.is_some() && parts.clip_l.is_some() && parts.t5xxl.is_some() {
        return;
    }
    fill(hub, parts, is_flux1, |parts, found| {
        parts.vae = parts.vae.take().or(found.vae);
        parts.clip_l = parts.clip_l.take().or(found.clip_l);
        parts.t5xxl = parts.t5xxl.take().or(found.t5xxl);
        parts.vae.is_some() && parts.clip_l.is_some() && parts.t5xxl.is_some()
    });
}

fn fill(
    hub: &Path,
    parts: &mut ModelParts,
    keep: fn(&Path) -> bool,
    take: fn(&mut ModelParts, ModelParts) -> bool,
) {
    for package in packages(hub, keep) {
        if take(parts, components_in(&package)) {
            return;
        }
    }
}

fn packages(hub: &Path, keep: fn(&Path) -> bool) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = subdirs(hub)
        .iter()
        .flat_map(|owner| subdirs(owner))
        .flat_map(|repo| {
            let mut candidates = subdirs(&repo);
            candidates.insert(0, repo);
            candidates
        })
        .filter(|dir| keep(dir))
        .collect();
    found.sort();
    found
}

fn is_flux1(dir: &Path) -> bool {
    read_index(dir).is_some_and(|index| {
        index.get("_class_name").and_then(serde_json::Value::as_str) == Some("FluxPipeline")
    })
}

fn is_qwen(dir: &Path) -> bool {
    if dir.join("text_encoders").is_dir() && dir.join("vae").is_dir() {
        return true;
    }
    read_index(dir).is_some_and(|index| {
        index
            .get("_class_name")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|class| class.to_ascii_lowercase().contains("qwen"))
    })
}

/// Pasta Diffusers do Qwen Image 2.1 já instalada, para um adaptador usar de base.
#[must_use]
pub fn find_qwen_base(lora: &Path) -> Option<PathBuf> {
    let hub = lora
        .ancestors()
        .find(|dir| dir.file_name() == Some("hub".as_ref()))?;
    let mut found = packages(hub, is_qwen_pipeline);
    found.sort_by_key(|path| {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        (u8::from(name.contains("turbo")), name)
    });
    found.into_iter().next()
}

/// Acrescenta a marca do adaptador no prompt quando o arquivo escolhido é um `LoRA`.
#[must_use]
pub fn prompt_with_lora(model: &Path, prompt: &str) -> String {
    if !super::is_lora(model) {
        return prompt.to_owned();
    }
    format!("<lora:{}:1> {prompt}", model.display())
}

/// Pasta do adaptador para o `sd-cli` achar o arquivo citado no prompt.
#[cfg(test)]
pub fn extend_lora(args: &mut Vec<String>, model: &Path) {
    if !super::is_lora(model) {
        return;
    }
    let Some(dir) = model.parent() else {
        return;
    };
    args.push("--lora-model-dir".to_owned());
    args.push(dir.display().to_string());
}

/// Reescreve tags `<lora:caminho:força>` para o nome do arquivo e aponta `--lora-model-dir`.
#[must_use]
pub fn bind_loras(args: &mut Vec<String>, model: &Path, prompt: &str) -> String {
    let tagged = prompt_with_lora(model, prompt);
    let (rewritten, mut files) = rewrite_lora_tags(&tagged);
    if super::is_lora(model) {
        files.push(model.to_path_buf());
    }
    files.sort();
    files.dedup();
    strip_lora_dir(args);
    if let Some(dir) = lora_bind_dir(&files) {
        args.push("--lora-model-dir".to_owned());
        args.push(dir.display().to_string());
    }
    rewritten
}

fn rewrite_lora_tags(prompt: &str) -> (String, Vec<PathBuf>) {
    let mut out = String::new();
    let mut files = Vec::new();
    let mut rest = prompt;
    while let Some(start) = rest.find("<lora:") {
        out.push_str(&rest[..start]);
        let after = &rest[start + "<lora:".len()..];
        let Some(end) = after.find('>') else {
            out.push_str("<lora:");
            out.push_str(after);
            return (out, files);
        };
        let body = &after[..end];
        rest = &after[end + 1..];
        let (name, strength) = split_lora_body(body);
        let path = PathBuf::from(name);
        if path.is_absolute() && path.is_file() {
            files.push(path.clone());
            let stem = path
                .file_stem()
                .and_then(|value| value.to_str())
                .unwrap_or(name);
            out.push_str("<lora:");
            out.push_str(stem);
            out.push(':');
            out.push_str(strength);
            out.push('>');
        } else {
            out.push_str("<lora:");
            out.push_str(body);
            out.push('>');
        }
    }
    out.push_str(rest);
    (out, files)
}

fn split_lora_body(body: &str) -> (&str, &str) {
    match body.rfind(':') {
        Some(index) if index > 0 => (&body[..index], &body[index + 1..]),
        _ => (body, "1"),
    }
}

fn strip_lora_dir(args: &mut Vec<String>) {
    let mut index = 0;
    while index < args.len() {
        if args[index] == "--lora-model-dir" {
            args.remove(index);
            if index < args.len() {
                args.remove(index);
            }
            continue;
        }
        index += 1;
    }
}

fn lora_bind_dir(files: &[PathBuf]) -> Option<PathBuf> {
    if files.is_empty() {
        return None;
    }
    let mut parents: Vec<PathBuf> = files
        .iter()
        .filter_map(|path| path.parent().map(Path::to_path_buf))
        .collect();
    parents.sort();
    parents.dedup();
    if parents.len() == 1 {
        return parents.into_iter().next();
    }
    let stage = std::env::temp_dir().join("voxel-lora-bind");
    let _ = std::fs::create_dir_all(&stage);
    for file in files {
        let Some(name) = file.file_name() else {
            continue;
        };
        let dest = stage.join(name);
        let _ = std::fs::remove_file(&dest);
        let _ = std::os::unix::fs::symlink(file, dest);
    }
    Some(stage)
}

fn is_qwen_pipeline(dir: &Path) -> bool {
    read_index(dir).is_some_and(|index| {
        index
            .get("_class_name")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|class| class.contains("QwenImage"))
    })
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect()
}
