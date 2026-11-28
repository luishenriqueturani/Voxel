use std::path::{Path, PathBuf};

/// Procura o `realesrgan-ncnn-vulkan` no ambiente, no PATH e no repositório.
#[must_use]
pub fn find(starts: &[PathBuf], env: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    if let Some(path) = env("VOXEL_REALESRGAN") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    if let Some(path) = in_path("realesrgan-ncnn-vulkan") {
        return Some(path);
    }
    starts
        .iter()
        .find_map(|start| find_up(start, "workers/realesrgan/realesrgan-ncnn-vulkan"))
}

#[must_use]
pub fn discover() -> Option<PathBuf> {
    let mut starts = Vec::new();
    if let Ok(current) = std::env::current_dir() {
        starts.push(current);
    }
    if let Ok(executable) = std::env::current_exe()
        && let Some(parent) = executable.parent()
    {
        starts.push(parent.to_owned());
    }
    find(&starts, |key| std::env::var(key).ok())
}

fn in_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).find_map(|dir| {
        let candidate = dir.join(name);
        candidate.is_file().then_some(candidate)
    })
}

fn find_up(start: &Path, relative: &str) -> Option<PathBuf> {
    let mut current = Some(start);
    for _ in 0..8 {
        let dir = current?;
        let candidate = dir.join(relative);
        if candidate.is_file() {
            return Some(candidate);
        }
        current = dir.parent();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::find;

    #[test]
    fn encontra_pelo_ambiente_ou_subindo_diretorios() {
        let root = std::env::temp_dir().join(format!("voxel-realesrgan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("workers/realesrgan");
        std::fs::create_dir_all(&folder).unwrap();
        let binary = folder.join("realesrgan-ncnn-vulkan");
        std::fs::write(&binary, "x").unwrap();
        let nested = root.join("apps/desktop");
        std::fs::create_dir_all(&nested).unwrap();
        let found = find(&[nested], |_| None);
        assert_eq!(found.as_deref(), Some(binary.as_path()));

        let forced = find(&[], |_| Some(binary.display().to_string()));
        assert_eq!(forced.as_deref(), Some(binary.as_path()));
        let _ = std::fs::remove_dir_all(&root);
    }
}
