//! Destino de download: mesma família na mesma pasta, para VAE/LLM/CLIP ficarem juntos.

use std::fs;
use std::path::{Path, PathBuf};

use voxel_models::{ImageFamily, family_from_hint, family_of};

use super::dir::same_dir;
use super::package_store;

/// Pasta pedida se estiver na lista; senão a que já guarda essa família.
#[must_use]
pub fn pick_library(
    dirs: &[PathBuf],
    requested: Option<&str>,
    hint: &str,
    last: Option<&str>,
) -> PathBuf {
    if let Some(req) = requested.map(str::trim).filter(|value| !value.is_empty()) {
        let path = PathBuf::from(req);
        if dirs.iter().any(|dir| same_dir(dir, &path)) {
            return path;
        }
    }
    recommend(dirs, hint, last)
}

/// Prefere a pasta que já tem a família; depois o nome da pasta; depois a última usada.
#[must_use]
pub fn recommend(dirs: &[PathBuf], hint: &str, last: Option<&str>) -> PathBuf {
    let primary = dirs.first().cloned().unwrap_or_else(|| PathBuf::from("."));
    if let Some(family) = family_from_hint(hint) {
        if let Some(dir) = dirs.iter().find(|dir| holds_family(dir, family, false)) {
            return dir.clone();
        }
        if let Some(dir) = dirs.iter().find(|dir| holds_family(dir, family, true)) {
            return dir.clone();
        }
    }
    if let Some(last) = last.map(str::trim).filter(|value| !value.is_empty()) {
        let path = PathBuf::from(last);
        if dirs.iter().any(|dir| same_dir(dir, &path)) {
            return path;
        }
    }
    primary
}

fn holds_family(dir: &Path, family: ImageFamily, by_name: bool) -> bool {
    if by_name {
        return family_from_hint(&dir.to_string_lossy()) == Some(family);
    }
    packages_hold(dir, family) || files_hold(dir, family)
}

fn packages_hold(dir: &Path, family: ImageFamily) -> bool {
    let Ok(packages) = package_store::stored_packages(dir) else {
        return false;
    };
    packages.iter().any(|stored| {
        let hint = format!("{} {}", stored.name, stored.open);
        family_from_hint(&hint) == Some(family)
            || package_store::safe_relative(dir, &stored.open)
                .ok()
                .and_then(|path| family_of(&path))
                == Some(family)
    })
}

fn files_hold(dir: &Path, family: ImageFamily) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path();
        if path.file_name().is_some_and(|name| name == "hub") {
            return false;
        }
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        family_from_hint(name) == Some(family) || family_of(&path) == Some(family)
    })
}

#[cfg(test)]
mod tests {
    use super::{pick_library, recommend};
    use std::path::PathBuf;

    fn root(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("voxel-place-{tag}-{}", std::process::id()))
    }

    #[test]
    fn qwen_vai_para_a_pasta_que_ja_tem_qwen() {
        let root = root("qwen");
        let _ = std::fs::remove_dir_all(&root);
        let primary = root.join("principal");
        let qwen = root.join("disco-qwen");
        std::fs::create_dir_all(&primary).unwrap();
        std::fs::create_dir_all(&qwen).unwrap();
        std::fs::write(qwen.join("qwen-image.gguf"), b"x").unwrap();
        let dirs = vec![primary.clone(), qwen.clone()];
        assert_eq!(recommend(&dirs, "Qwen/Qwen-Image", None), qwen);
        assert_eq!(
            recommend(&dirs, "black-forest-labs/FLUX.1-dev", None),
            primary
        );
        assert_eq!(
            pick_library(
                &dirs,
                Some(&primary.display().to_string()),
                "Qwen/Qwen",
                None
            ),
            primary
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn pasta_vazia_com_nome_da_familia_recebe_o_primeiro() {
        let root = root("nome");
        let _ = std::fs::remove_dir_all(&root);
        let primary = root.join("principal");
        let flux = root.join("meus-flux");
        std::fs::create_dir_all(&primary).unwrap();
        std::fs::create_dir_all(&flux).unwrap();
        let dirs = vec![primary.clone(), flux.clone()];
        assert_eq!(
            recommend(&dirs, "black-forest-labs/FLUX.1-schnell", None),
            flux
        );
        assert_eq!(recommend(&dirs, "acme/desconhecido", None), primary);
        assert_eq!(
            recommend(&dirs, "acme/desconhecido", Some(flux.to_str().unwrap())),
            flux
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
