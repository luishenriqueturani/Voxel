//! Arquivo gravado quando o modal de erro abre. O texto chega pronto da interface.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::paths::AppPaths;

/// Grava o relatório em `directory/erro_<millis>.log`.
///
/// # Errors
///
/// Falha se o diretório ou o arquivo não puder ser criado.
pub fn write_debug(directory: &Path, body: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(directory)?;
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis());
    let path = directory.join(format!("erro_{millis}.log"));
    std::fs::write(&path, body)?;
    Ok(path)
}

/// Classifica a falha do worker e grava em `state/debug`, com o caminho no texto.
#[must_use]
pub fn remember_generation(
    paths: &AppPaths,
    message: &str,
    model: &str,
    backend: &str,
    parameters: BTreeMap<String, String>,
) -> String {
    let hardware = voxel_hardware::hardware_line(&voxel_hardware::detect());
    match voxel_logging::record_worker_error(
        &paths.state.join("debug"),
        message,
        "generate",
        model,
        backend,
        &hardware,
        parameters,
    ) {
        Ok(record) => format!("{}\n\nLog: {}", record.log, record.path.display()),
        Err(_) => message.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grava_o_relatorio_no_diretorio() {
        let directory = std::env::temp_dir().join(format!("voxel-debug-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        let path = write_debug(&directory, "Quando: hoje\nModelo: sd15\n").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("Modelo: sd15"));
        assert!(path.starts_with(&directory));
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_falha_de_geracao_ganha_arquivo_com_stderr() {
        let root = std::env::temp_dir().join(format!("voxel-debug-gen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = AppPaths {
            config: root.join("c"),
            data: root.join("d"),
            state: root.join("s"),
            cache: root.join("k"),
        };
        let mut notes = BTreeMap::new();
        notes.insert("configuração".to_owned(), "ok".to_owned());
        notes.insert(
            "consulta".to_owned(),
            "rocm RX 7600 gfx1102 SIGABRT".to_owned(),
        );
        let body = remember_generation(
            &paths,
            "sd-cli falhou\ncódigo: —\nsinal: 6 (SIGABRT)\n--- stderr ---\nggml_cuda_init: found 1 ROCm devices\n",
            "sd15",
            "rocm",
            notes,
        );
        assert!(body.contains("ggml_cuda_init"));
        assert!(body.contains("Sinal: 6"));
        assert!(body.contains("Log:"));
        assert!(body.contains("native-crash"));
        assert!(body.contains("configuração: ok"));
        assert!(body.contains("consulta: rocm RX 7600"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
