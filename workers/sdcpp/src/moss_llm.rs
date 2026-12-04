//! O `sd-cli` oficial espera `model.*` no text encoder do Moss.
//!
//! O Diffusers grava `language_model.*`. O motor prefixa `text_encoders.llm.` e procura
//! `text_encoders.llm.model.*`. Sem esse nome, a validação diz que o tensor não está
//! nos metadados. A troca é só no cabeçalho: o tamanho não muda e os pesos ficam no lugar.

use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

const FROM: &[u8] = b"\"language_model.";
const TO: &[u8] = b"\"model.";
const MAX_HEADER: u64 = 100 * 1_048_576;

/// Renomeia as chaves do text encoder, se o pacote ainda estiver no formato Diffusers.
///
/// # Errors
///
/// Falha se um cabeçalho não puder ser lido ou se a troca deixar o JSON inválido.
pub fn align(model: &Path) -> Result<(), String> {
    if !model.is_dir() {
        return Ok(());
    }
    let dir = model.join("text_encoder");
    if !dir.is_dir() {
        return Ok(());
    }
    let index = dir.join("model.safetensors.index.json");
    if index.is_file() {
        rewrite_bytes(&index, true)?;
    }
    let mut entries = fs::read_dir(&dir).map_err(|error| error.to_string())?;
    while let Some(entry) = entries
        .next()
        .transpose()
        .map_err(|error| error.to_string())?
    {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.ends_with(".safetensors") {
            rewrite_header(&path)?;
        }
    }
    Ok(())
}

fn rewrite_bytes(path: &Path, shrink: bool) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let Some(renamed) = rename_keys(&bytes, shrink) else {
        return Ok(());
    };
    serde_json::from_slice::<serde_json::Value>(&renamed).map_err(|error| error.to_string())?;
    let tmp = path.with_extension("json.voxel-tmp");
    fs::write(&tmp, &renamed).map_err(|error| error.to_string())?;
    fs::rename(&tmp, path).map_err(|error| error.to_string())
}

fn rewrite_header(path: &Path) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    let mut len_buf = [0; 8];
    file.read_exact(&mut len_buf)
        .map_err(|error| error.to_string())?;
    let len = u64::from_le_bytes(len_buf);
    if len > MAX_HEADER {
        return Err("cabeçalho do safetensors grande demais".to_owned());
    }
    let len = usize::try_from(len).map_err(|error| error.to_string())?;
    let mut header = vec![0; len];
    file.read_exact(&mut header)
        .map_err(|error| error.to_string())?;
    let Some(renamed) = rename_keys(&header, false) else {
        return Ok(());
    };
    if renamed.len() != header.len() {
        return Err("cabeçalho do Moss mudou de tamanho".to_owned());
    }
    serde_json::from_slice::<serde_json::Value>(&renamed).map_err(|error| error.to_string())?;
    file.seek(SeekFrom::Start(8))
        .map_err(|error| error.to_string())?;
    file.write_all(&renamed)
        .map_err(|error| error.to_string())?;
    file.flush().map_err(|error| error.to_string())?;
    Ok(())
}

/// `shrink` deixa o índice menor. No safetensors o espaço vira branco, para os offsets ficarem.
fn rename_keys(bytes: &[u8], shrink: bool) -> Option<Vec<u8>> {
    let hits = bytes
        .windows(FROM.len())
        .filter(|window| *window == FROM)
        .count();
    if hits == 0 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index..].starts_with(FROM) {
            out.extend_from_slice(TO);
            index += FROM.len();
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    if !shrink {
        let pad = bytes.len() - out.len();
        out.extend(std::iter::repeat_n(b' ', pad));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_cabecalho_troca_o_prefixo_e_preserva_os_pesos() {
        let dir = std::env::temp_dir().join(format!("voxel-moss-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let encoder = dir.join("text_encoder");
        fs::create_dir_all(&encoder).unwrap();
        let header = br#"{"language_model.layers.0.weight":{"dtype":"F32","shape":[1],"data_offsets":[0,4]},"visual.keep":{"dtype":"F32","shape":[1],"data_offsets":[4,8]}}"#;
        let mut file = Vec::new();
        file.extend_from_slice(&(u64::try_from(header.len()).unwrap()).to_le_bytes());
        file.extend_from_slice(header);
        file.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        let shard = encoder.join("model.safetensors");
        fs::write(&shard, &file).unwrap();
        let index = "{\"weight_map\":{\"language_model.layers.0.weight\":\"model.safetensors\",\"visual.keep\":\"model.safetensors\"}}";
        fs::write(encoder.join("model.safetensors.index.json"), index).unwrap();

        align(&dir).unwrap();
        align(&dir).unwrap();

        let stored = fs::read(&shard).unwrap();
        assert_eq!(stored.len(), file.len());
        assert_eq!(&stored[stored.len() - 8..], &[1, 2, 3, 4, 5, 6, 7, 8]);
        let len = usize::try_from(u64::from_le_bytes(stored[..8].try_into().unwrap())).unwrap();
        let text = String::from_utf8(stored[8..8 + len].to_vec()).unwrap();
        assert!(text.contains("\"model.layers.0.weight\""));
        assert!(text.contains("\"visual.keep\""));
        assert!(!text.contains("language_model"));
        assert!(text.contains("\"data_offsets\":[0,4]"));
        let listed = fs::read_to_string(encoder.join("model.safetensors.index.json")).unwrap();
        assert!(listed.contains("\"model.layers.0.weight\""));
        assert!(!listed.contains("language_model"));
        let _ = fs::remove_dir_all(&dir);
    }
}
