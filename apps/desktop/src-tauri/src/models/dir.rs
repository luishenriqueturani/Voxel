//! Pasta de modelos: padrão XDG, pasta principal e bibliotecas extras.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::State;

use crate::db::Database;
use crate::paths::AppPaths;

/// Pastas conhecidas: a principal e as extras, sem apagar arquivos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelsLibraries {
    pub primary: String,
    pub extra: Vec<String>,
}

/// Pasta efetiva dos modelos.
#[must_use]
pub fn folder(paths: &AppPaths, database: &Database) -> PathBuf {
    match database.models_dir() {
        Ok(Some(path)) if Path::new(&path).is_absolute() => PathBuf::from(path),
        _ => default_folder(paths),
    }
}

/// `~/.local/share/voxel/models`, salvo se `XDG_DATA_HOME` apontar para outro lugar.
#[must_use]
pub fn default_folder(paths: &AppPaths) -> PathBuf {
    paths.data.join("models")
}

/// Grava a pasta e, se pedido, leva os arquivos já baixados.
///
/// # Errors
///
/// Falha se o caminho for relativo, se o destino estiver dentro da origem, ou se a cópia falhar.
pub fn set_folder(
    paths: &AppPaths,
    database: &Database,
    destination: &Path,
    move_files: bool,
) -> Result<PathBuf, String> {
    if !destination.is_absolute() {
        return Err("pasta relativa".to_owned());
    }
    let source = folder(paths, database);
    if same_dir(&source, destination) {
        return super::ensure_models_dir(destination);
    }
    if move_files && destination.starts_with(&source) {
        return Err("destino dentro da pasta atual".to_owned());
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    if move_files {
        relocate(&source, destination)?;
    } else {
        super::ensure_models_dir(destination)?;
    }
    let stored = if destination == default_folder(paths).as_path() {
        None
    } else {
        Some(destination.display().to_string())
    };
    database
        .set_models_dir(stored.as_deref())
        .map_err(|error| error.to_string())?;
    prune_extra(database, destination)?;
    super::ensure_models_dir(destination)
}

/// Principal e extras, na ordem gravada.
#[must_use]
pub fn libraries(paths: &AppPaths, database: &Database) -> Vec<PathBuf> {
    let primary = folder(paths, database);
    let mut dirs = vec![primary];
    let extra = database.models_libraries().unwrap_or_default();
    for item in extra {
        let path = PathBuf::from(item);
        if path.is_absolute() && !dirs.iter().any(|dir| same_dir(dir, &path)) {
            dirs.push(path);
        }
    }
    dirs
}

/// Bibliotecas a partir do estado do app, ou só o padrão se o banco não estiver pronto.
#[must_use]
pub fn libraries_from(app: &tauri::AppHandle, paths: &AppPaths) -> Vec<PathBuf> {
    use tauri::Manager;
    app.try_state::<Database>().map_or_else(
        || vec![default_folder(paths)],
        |database| libraries(paths, &database),
    )
}

/// Primeiro arquivo com este nome nas bibliotecas.
#[must_use]
pub fn existing_file(dirs: &[PathBuf], filename: &str) -> Option<PathBuf> {
    dirs.iter()
        .map(|dir| dir.join(filename))
        .find(|path| path.is_file())
}

/// Lista as pastas para a interface.
#[must_use]
pub fn snapshot(paths: &AppPaths, database: &Database) -> ModelsLibraries {
    let dirs = libraries(paths, database);
    let Some((primary, extra)) = dirs.split_first() else {
        return ModelsLibraries {
            primary: folder(paths, database).display().to_string(),
            extra: Vec::new(),
        };
    };
    ModelsLibraries {
        primary: primary.display().to_string(),
        extra: extra.iter().map(|dir| dir.display().to_string()).collect(),
    }
}

/// Inclui uma pasta extra. Os arquivos já lá permanecem; nada é movido.
///
/// # Errors
///
/// Falha se o caminho for relativo, já listado ou estiver dentro de outra biblioteca.
pub fn add_library(
    paths: &AppPaths,
    database: &Database,
    destination: &Path,
) -> Result<ModelsLibraries, String> {
    if !destination.is_absolute() {
        return Err("pasta relativa".to_owned());
    }
    let dirs = libraries(paths, database);
    if dirs.iter().any(|dir| same_dir(dir, destination)) {
        return Err("pasta já listada".to_owned());
    }
    if dirs.iter().any(|dir| nested(dir, destination)) {
        return Err("pasta dentro de outra biblioteca".to_owned());
    }
    super::ensure_models_dir(destination)?;
    let mut extra = database
        .models_libraries()
        .map_err(|error| error.to_string())?;
    extra.push(destination.display().to_string());
    database
        .set_models_libraries(&extra)
        .map_err(|error| error.to_string())?;
    Ok(snapshot(paths, database))
}

/// Esquece a pasta extra. Os arquivos no disco permanecem.
///
/// # Errors
///
/// Falha se o alvo for a pasta principal.
pub fn forget_library(
    paths: &AppPaths,
    database: &Database,
    destination: &Path,
) -> Result<ModelsLibraries, String> {
    let primary = folder(paths, database);
    if same_dir(&primary, destination) {
        return Err("não dá para esquecer a pasta principal".to_owned());
    }
    let extra = database
        .models_libraries()
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter(|item| !same_dir(Path::new(item), destination))
        .collect::<Vec<_>>();
    database
        .set_models_libraries(&extra)
        .map_err(|error| error.to_string())?;
    if database
        .models_library_last()
        .map_err(|error| error.to_string())?
        .as_deref()
        .is_some_and(|last| same_dir(Path::new(last), destination))
    {
        database
            .set_models_library_last(None)
            .map_err(|error| error.to_string())?;
    }
    Ok(snapshot(paths, database))
}

/// Lista as bibliotecas conhecidas.
#[tauri::command]
#[allow(clippy::needless_pass_by_value, clippy::unnecessary_wraps)]
pub fn list_models_libraries(
    database: State<'_, Database>,
    paths: State<'_, AppPaths>,
) -> Result<ModelsLibraries, String> {
    Ok(snapshot(&paths, &database))
}

/// Inclui uma pasta extra.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub fn add_models_library(
    database: State<'_, Database>,
    paths: State<'_, AppPaths>,
    path: String,
) -> Result<ModelsLibraries, String> {
    add_library(&paths, &database, Path::new(&path))
}

/// Esquece uma pasta extra, sem apagar os arquivos.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub fn forget_models_library(
    database: State<'_, Database>,
    paths: State<'_, AppPaths>,
    path: String,
) -> Result<ModelsLibraries, String> {
    forget_library(&paths, &database, Path::new(&path))
}

/// Pasta recomendada para o download ou a importação, segundo a família.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub fn recommend_models_library(
    database: State<'_, Database>,
    paths: State<'_, AppPaths>,
    hint: String,
    library: Option<String>,
) -> Result<String, String> {
    let dirs = libraries(&paths, &database);
    let last = database
        .models_library_last()
        .map_err(|error| error.to_string())?;
    let chosen = super::place::pick_library(&dirs, library.as_deref(), &hint, last.as_deref());
    Ok(chosen.display().to_string())
}

fn prune_extra(database: &Database, destination: &Path) -> Result<(), String> {
    let extra = database
        .models_libraries()
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter(|item| !same_dir(Path::new(item), destination))
        .collect::<Vec<_>>();
    database
        .set_models_libraries(&extra)
        .map_err(|error| error.to_string())
}

fn nested(left: &Path, right: &Path) -> bool {
    let left = left.canonicalize().unwrap_or_else(|_| left.to_path_buf());
    let right = right.canonicalize().unwrap_or_else(|_| right.to_path_buf());
    left != right && (right.starts_with(&left) || left.starts_with(&right))
}

/// Move um arquivo ou uma pasta, copiando se o destino estiver noutro disco.
///
/// # Errors
///
/// Falha se o destino já existir ou se a cópia falhar.
pub(crate) fn relocate_entry(
    source: &Path,
    destination: &Path,
    mut on_chunk: impl FnMut(u64, u64),
) -> Result<(), String> {
    if destination.exists() {
        return Err("arquivo já existe".to_owned());
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let total = source.metadata().map_or(0, |meta| meta.len());
    match fs::rename(source, destination) {
        Ok(()) => {
            on_chunk(total, total);
            Ok(())
        }
        Err(error) if crosses_devices(&error) => {
            if source.is_dir() {
                copy_tree(source, destination)?;
                on_chunk(total, total);
                fs::remove_dir_all(source).map_err(|error| error.to_string())
            } else if let Err(error) = copy_file(source, destination, on_chunk) {
                let _ = fs::remove_file(destination);
                Err(error)
            } else {
                fs::remove_file(source).map_err(|error| error.to_string())
            }
        }
        Err(error) => Err(error.to_string()),
    }
}

/// Copia um arquivo em blocos, criando a pasta de destino.
///
/// # Errors
///
/// Falha se a cópia falhar.
pub(crate) fn copy_file(
    source: &Path,
    destination: &Path,
    mut on_chunk: impl FnMut(u64, u64),
) -> Result<(), String> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let total = source.metadata().map_err(|error| error.to_string())?.len();
    let mut input = fs::File::open(source).map_err(|error| error.to_string())?;
    let mut output = fs::File::create(destination).map_err(|error| error.to_string())?;
    let mut buffer = vec![0_u8; 1024 * 1024];
    let mut copied = 0_u64;
    on_chunk(0, total);
    loop {
        let read = input.read(&mut buffer).map_err(|error| error.to_string())?;
        if read == 0 {
            break;
        }
        output
            .write_all(&buffer[..read])
            .map_err(|error| error.to_string())?;
        copied += read as u64;
        on_chunk(copied, total);
    }
    Ok(())
}

fn relocate(source: &Path, destination: &Path) -> Result<(), String> {
    if !source.exists() {
        super::ensure_models_dir(destination)?;
        return Ok(());
    }
    if destination.exists() {
        copy_tree(source, destination)?;
        return fs::remove_dir_all(source).map_err(|error| error.to_string());
    }
    match fs::rename(source, destination) {
        Ok(()) => Ok(()),
        Err(error) if crosses_devices(&error) => {
            copy_tree(source, destination)?;
            fs::remove_dir_all(source).map_err(|error| error.to_string())
        }
        Err(error) => Err(error.to_string()),
    }
}

fn crosses_devices(error: &std::io::Error) -> bool {
    error.raw_os_error() == Some(18)
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|error| error.to_string())?;
    for entry in fs::read_dir(from).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let dest = to.join(entry.file_name());
        let kind = entry.file_type().map_err(|error| error.to_string())?;
        if kind.is_dir() {
            copy_tree(&entry.path(), &dest)?;
        } else {
            fs::copy(entry.path(), dest).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

pub(crate) fn same_dir(left: &Path, right: &Path) -> bool {
    let ok_left = left.canonicalize().unwrap_or_else(|_| left.to_path_buf());
    let ok_right = right.canonicalize().unwrap_or_else(|_| right.to_path_buf());
    ok_left == ok_right
}

#[cfg(test)]
mod tests {
    use super::{add_library, default_folder, folder, forget_library, libraries, set_folder};
    use crate::db::Database;
    use crate::paths::AppPaths;
    use std::path::Path;

    fn paths(root: &std::path::Path) -> AppPaths {
        AppPaths {
            config: root.join("config"),
            data: root.join("data"),
            state: root.join("state"),
            cache: root.join("cache"),
        }
    }

    fn database() -> Database {
        let database = Database::open_in_memory().unwrap();
        database.migrate().unwrap();
        database
    }

    #[test]
    fn sem_ajuste_usa_a_pasta_padrao() {
        let root = std::env::temp_dir().join(format!("voxel-mdir-{}", std::process::id()));
        let paths = paths(&root);
        let database = database();
        assert_eq!(folder(&paths, &database), default_folder(&paths));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_troca_move_os_arquivos_e_passa_a_ler_o_destino() {
        let root = std::env::temp_dir().join(format!("voxel-mmove-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = paths(&root);
        let source = default_folder(&paths);
        std::fs::create_dir_all(source.join("hub/acme")).unwrap();
        std::fs::write(source.join("peso.safetensors"), b"x").unwrap();
        std::fs::write(source.join("hub/acme/a.gguf"), b"y").unwrap();
        let database = database();
        let dest = root.join("outros/modelos");
        let saved = set_folder(&paths, &database, &dest, true).unwrap();
        assert_eq!(saved, dest);
        assert!(dest.join("peso.safetensors").is_file());
        assert!(dest.join("hub/acme/a.gguf").is_file());
        assert!(!source.join("peso.safetensors").exists());
        assert_eq!(folder(&paths, &database), dest);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn recusa_caminho_relativo() {
        let root = std::env::temp_dir().join(format!("voxel-mrel-{}", std::process::id()));
        let paths = paths(&root);
        let database = database();
        assert!(set_folder(&paths, &database, Path::new("modelos"), false).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn extra_entra_na_lista_e_esquecer_nao_apaga_arquivo() {
        let root = std::env::temp_dir().join(format!("voxel-mlib-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = paths(&root);
        let database = database();
        let extra = root.join("disco/qwen");
        std::fs::create_dir_all(&extra).unwrap();
        std::fs::write(extra.join("qwen-image.gguf"), b"x").unwrap();
        let listed = add_library(&paths, &database, &extra).unwrap();
        assert_eq!(listed.extra, vec![extra.display().to_string()]);
        assert_eq!(libraries(&paths, &database).len(), 2);
        forget_library(&paths, &database, &extra).unwrap();
        assert!(libraries(&paths, &database).get(1).is_none());
        assert!(extra.join("qwen-image.gguf").is_file());
        assert!(add_library(&paths, &database, Path::new("relativa")).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
