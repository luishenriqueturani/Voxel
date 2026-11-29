//! Move um modelo já baixado de uma biblioteca para outra, sem partir o pacote.

use std::path::{Path, PathBuf};

use voxel_models::Catalog;

use super::dir::{copy_file, relocate_entry, same_dir};
use super::package_store::{
    self, marker_for, parts_kept, prune_empty, read_marker, repo_dir_of, resolve_installed,
    safe_relative,
};

struct Job {
    from: PathBuf,
    to: PathBuf,
    copy_only: bool,
}

const SIDECARS: &[&str] = &[
    "tokenizer/tokenizer.json",
    "processor/tokenizer.json",
    "tokenizer.json",
    "tokenizer_2/tokenizer.json",
];

/// Leva o peso (e o pacote Hub) para outra pasta da lista.
///
/// # Errors
///
/// Falha se o destino não for uma biblioteca, se o arquivo já estiver lá, ou se a cópia falhar.
pub fn move_to_library(
    dirs: &[PathBuf],
    filename: &str,
    dest: &Path,
    on_progress: impl FnMut(u64, u64),
) -> Result<(), String> {
    if !dirs.iter().any(|dir| same_dir(dir, dest)) {
        return Err("pasta fora das bibliotecas".to_owned());
    }
    super::ensure_models_dir(dest)?;
    let source = owner(dirs, filename)?;
    if same_dir(&source, dest) {
        return Err("já está nesta pasta".to_owned());
    }
    let moved = if filename.contains('/') || filename.contains('\\') {
        move_package(&source, dest, filename, on_progress)
    } else {
        move_loose(&source, dest, filename, on_progress)
    };
    moved?;
    reclaim_sidecars(dirs, filename);
    Ok(())
}

/// Leva o `tokenizer.json` que ficou numa biblioteca antiga para a pasta do pacote.
pub fn reclaim_sidecars(dirs: &[PathBuf], filename: &str) {
    let Ok(home) = owner(dirs, filename) else {
        return;
    };
    let Ok(here) = resolve_installed(&home, filename) else {
        return;
    };
    if here.is_file() {
        return;
    }
    for dir in dirs {
        if same_dir(dir, &home) {
            continue;
        }
        let Ok(other) = safe_relative(dir, filename) else {
            continue;
        };
        if !other.is_dir() {
            continue;
        }
        for rel in SIDECARS {
            let from = other.join(rel);
            let to = here.join(rel);
            if from.is_file() && !to.is_file() {
                let _ = relocate_entry(&from, &to, |_, _| {});
            }
        }
    }
}

fn owner(dirs: &[PathBuf], filename: &str) -> Result<PathBuf, String> {
    for dir in dirs {
        if filename.contains('/') || filename.contains('\\') {
            if resolve_installed(dir, filename).is_ok() {
                return Ok(dir.clone());
            }
        } else if dir.join(filename).is_file() {
            return Ok(dir.clone());
        }
    }
    Err("arquivo ausente".to_owned())
}

fn move_loose(
    source: &Path,
    dest: &Path,
    filename: &str,
    on_progress: impl FnMut(u64, u64),
) -> Result<(), String> {
    let from = source.join(filename);
    let to = dest.join(filename);
    let mut jobs = vec![Job {
        from: from.clone(),
        to: to.clone(),
        copy_only: false,
    }];
    let partial = package_store::partial_path(&from);
    if partial.is_file() {
        jobs.push(Job {
            from: partial,
            to: package_store::partial_path(&to),
            copy_only: false,
        });
    }
    if let Ok(catalog) = Catalog::bundled()
        && let Some(model) = catalog
            .models
            .iter()
            .find(|model| model.filename == filename)
    {
        for sidecar in &model.sidecars {
            let extra = source.join(&sidecar.filename);
            if extra.is_file() {
                jobs.push(Job {
                    from: extra,
                    to: dest.join(&sidecar.filename),
                    copy_only: false,
                });
            }
        }
    }
    run_jobs(&jobs, on_progress)
}

fn move_package(
    source: &Path,
    dest: &Path,
    id: &str,
    on_progress: impl FnMut(u64, u64),
) -> Result<(), String> {
    if resolve_installed(dest, id).is_ok() {
        return Err("arquivo já existe".to_owned());
    }
    let src_path = resolve_installed(source, id)?;
    let file_package = src_path.is_file();
    let marker = if file_package {
        let sidecar = package_store::sidecar(&src_path);
        sidecar.is_file().then_some(sidecar)
    } else {
        marker_for(&src_path, id)
    }
    .ok_or_else(|| "arquivo ausente".to_owned())?;
    let body = read_marker(&marker).ok_or_else(|| "arquivo ausente".to_owned())?;
    if file_package && body.parts.len() <= 1 {
        let dst_path = safe_relative(dest, id)?;
        let mut jobs = vec![
            Job {
                from: src_path.clone(),
                to: dst_path.clone(),
                copy_only: false,
            },
            Job {
                from: marker,
                to: package_store::sidecar(&dst_path),
                copy_only: false,
            },
        ];
        let partial = package_store::partial_path(&src_path);
        if partial.is_file() {
            jobs.push(Job {
                from: partial,
                to: package_store::partial_path(&dst_path),
                copy_only: false,
            });
        }
        return run_jobs(&jobs, on_progress);
    }
    let repo_from = repo_dir_of(source, id).unwrap_or_else(|| src_path.clone());
    let repo_to = repo_dir_of(dest, id).ok_or_else(|| "nome inválido".to_owned())?;
    let kept = parts_kept(&repo_from, &marker);
    let mut jobs = Vec::new();
    for part in &body.parts {
        let from = safe_relative(&repo_from, part)?;
        let to = safe_relative(&repo_to, part)?;
        if !from.is_file() || to.is_file() {
            continue;
        }
        if kept.contains(part) {
            jobs.push(Job {
                from,
                to,
                copy_only: true,
            });
        } else {
            let partial = package_store::partial_path(&from);
            jobs.push(Job {
                from: from.clone(),
                to: to.clone(),
                copy_only: false,
            });
            if partial.is_file() {
                jobs.push(Job {
                    from: partial,
                    to: package_store::partial_path(&to),
                    copy_only: false,
                });
            }
        }
    }
    let dest_marker = if file_package {
        package_store::sidecar(&safe_relative(dest, id)?)
    } else {
        safe_relative(dest, id)?.join(
            marker
                .file_name()
                .ok_or_else(|| "nome inválido".to_owned())?,
        )
    };
    jobs.push(Job {
        from: marker.clone(),
        to: dest_marker,
        copy_only: false,
    });
    if !file_package {
        push_sidecars(&src_path, &safe_relative(dest, id)?, &mut jobs);
    }
    run_jobs(&jobs, on_progress)?;
    prune_empty(&repo_from, &marker);
    Ok(())
}

fn push_sidecars(from_root: &Path, to_root: &Path, jobs: &mut Vec<Job>) {
    for rel in SIDECARS {
        let from = from_root.join(rel);
        let to = to_root.join(rel);
        if !from.is_file() || to.is_file() || jobs.iter().any(|job| job.from == from) {
            continue;
        }
        jobs.push(Job {
            from,
            to,
            copy_only: false,
        });
    }
}

fn run_jobs(jobs: &[Job], mut on_progress: impl FnMut(u64, u64)) -> Result<(), String> {
    let total: u64 = jobs.iter().map(|job| file_len(&job.from)).sum();
    let mut done = 0_u64;
    on_progress(0, total);
    for job in jobs {
        let size = file_len(&job.from);
        let start = done;
        if job.copy_only {
            copy_file(&job.from, &job.to, |copied, _| {
                on_progress(start + copied, total);
            })?;
        } else {
            relocate_entry(&job.from, &job.to, |copied, _| {
                on_progress(start + copied, total);
            })?;
        }
        done = start + size;
        on_progress(done, total);
    }
    Ok(())
}

fn file_len(path: &Path) -> u64 {
    path.metadata().map_or(0, |meta| meta.len())
}

#[cfg(test)]
mod tests {
    use super::{move_to_library, reclaim_sidecars};
    use crate::models::library::import_model;
    use crate::models::package_store::{PackageSpec, complete_package};
    use voxel_models::MachineFacts;

    fn facts() -> MachineFacts {
        MachineFacts {
            vram_bytes: 10_000_000,
            ram_bytes: 32 * 1024 * 1024 * 1024,
            vendor: None,
            vulkan: true,
            rocm: false,
            cuda: false,
        }
    }

    fn sample(dir: &std::path::Path) -> std::path::PathBuf {
        let header = br#"{"__metadata__":{"modelspec.architecture":"stable-diffusion-v1"},"weight":{"dtype":"F32","shape":[1],"data_offsets":[0,4]}}"#;
        let mut bytes = (header.len() as u64).to_le_bytes().to_vec();
        bytes.extend_from_slice(header);
        bytes.extend_from_slice(&[0, 0, 0, 0]);
        let path = dir.join("local.safetensors");
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn o_peso_solto_muda_de_biblioteca() {
        let root = std::env::temp_dir().join(format!("voxel-move-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let primary = root.join("principal");
        let extra = root.join("disco");
        let origin = root.join("origem");
        std::fs::create_dir_all(&origin).unwrap();
        std::fs::create_dir_all(&extra).unwrap();
        import_model(&primary, &sample(&origin), &facts()).unwrap();
        let dirs = vec![primary.clone(), extra.clone()];
        let mut reports = Vec::new();
        move_to_library(&dirs, "local.safetensors", &extra, |received, total| {
            reports.push((received, total));
        })
        .unwrap();
        assert!(!reports.is_empty());
        assert_eq!(reports[0], (0, reports[0].1));
        assert_eq!(reports.last().copied(), Some((reports[0].1, reports[0].1)));
        assert!(!primary.join("local.safetensors").exists());
        assert!(extra.join("local.safetensors").is_file());
        assert!(move_to_library(&dirs, "local.safetensors", &extra, |_, _| {}).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn o_pacote_muda_e_a_peca_compartilhada_fica() {
        let root = std::env::temp_dir().join(format!("voxel-mvpkg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let primary = root.join("principal");
        let extra = root.join("disco");
        std::fs::create_dir_all(&extra).unwrap();
        let repo = "acme/flux";
        let vae = "vae/diffusion_pytorch_model.safetensors";
        let transformer = "transformer/diffusion_pytorch_model.safetensors";
        let gguf = "peso-Q8_0.gguf";
        for part in [vae, transformer, gguf] {
            let path = crate::models::package_store::hub_part_path(&primary, repo, part).unwrap();
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "peso").unwrap();
        }
        let tree = PackageSpec {
            name: "flux".to_owned(),
            opener: String::new(),
            directory: true,
            license: "mit".to_owned(),
            parts: vec![vae.to_owned(), transformer.to_owned()],
            marker: "voxel-package.json".to_owned(),
        };
        let single = PackageSpec {
            name: gguf.to_owned(),
            opener: gguf.to_owned(),
            directory: false,
            license: "mit".to_owned(),
            parts: vec![gguf.to_owned(), vae.to_owned()],
            marker: "voxel-package.json".to_owned(),
        };
        complete_package(&primary, repo, &tree).unwrap().unwrap();
        let borrowed = complete_package(&primary, repo, &single).unwrap().unwrap();
        let dirs = vec![primary.clone(), extra.clone()];
        move_to_library(&dirs, &borrowed.open, &extra, |_, _| {}).unwrap();
        assert!(extra.join("hub/acme/flux").join(gguf).is_file());
        assert!(extra.join("hub/acme/flux").join(vae).is_file());
        assert!(primary.join("hub/acme/flux").join(vae).is_file());
        assert!(!primary.join("hub/acme/flux").join(gguf).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn o_tokenizer_fora_do_marcador_vai_junto() {
        let root = std::env::temp_dir().join(format!("voxel-mvtok-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let primary = root.join("principal");
        let extra = root.join("disco");
        std::fs::create_dir_all(&extra).unwrap();
        let repo = "acme/moss";
        let vae = "merged-model/vae/diffusion_pytorch_model.safetensors";
        let index = "merged-model/model_index.json";
        for part in [vae, index] {
            let path = crate::models::package_store::hub_part_path(&primary, repo, part).unwrap();
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "peso").unwrap();
        }
        complete_package(
            &primary,
            repo,
            &PackageSpec {
                name: "moss".to_owned(),
                opener: "merged-model".to_owned(),
                directory: true,
                license: "mit".to_owned(),
                parts: vec![vae.to_owned(), index.to_owned()],
                marker: "voxel-package.json".to_owned(),
            },
        )
        .unwrap()
        .unwrap();
        let leftover = primary.join("hub/acme/moss/merged-model/tokenizer/tokenizer.json");
        std::fs::create_dir_all(leftover.parent().unwrap()).unwrap();
        std::fs::write(&leftover, "{}").unwrap();
        let dirs = vec![primary.clone(), extra.clone()];
        move_to_library(&dirs, "hub/acme/moss/merged-model", &extra, |_, _| {}).unwrap();
        assert!(
            extra
                .join("hub/acme/moss/merged-model/tokenizer/tokenizer.json")
                .is_file()
        );
        assert!(!leftover.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn o_tokenizer_que_ficou_atras_volta_para_o_pacote() {
        let root = std::env::temp_dir().join(format!("voxel-rctok-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let primary = root.join("principal");
        let extra = root.join("disco");
        std::fs::create_dir_all(&extra).unwrap();
        let repo = "acme/moss";
        let vae = "merged-model/vae/diffusion_pytorch_model.safetensors";
        let path = crate::models::package_store::hub_part_path(&extra, repo, vae).unwrap();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "peso").unwrap();
        complete_package(
            &extra,
            repo,
            &PackageSpec {
                name: "moss".to_owned(),
                opener: "merged-model".to_owned(),
                directory: true,
                license: "mit".to_owned(),
                parts: vec![vae.to_owned()],
                marker: "voxel-package.json".to_owned(),
            },
        )
        .unwrap()
        .unwrap();
        let leftover = primary.join("hub/acme/moss/merged-model/tokenizer/tokenizer.json");
        std::fs::create_dir_all(leftover.parent().unwrap()).unwrap();
        std::fs::write(&leftover, "{}").unwrap();
        let dirs = vec![primary.clone(), extra.clone()];
        reclaim_sidecars(&dirs, "hub/acme/moss/merged-model");
        assert!(
            extra
                .join("hub/acme/moss/merged-model/tokenizer/tokenizer.json")
                .is_file()
        );
        assert!(!leftover.exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
