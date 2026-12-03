//! `LoRA`s que o `sd-cli` carregou sem aplicar nenhum tensor, por serem de outra família.

use std::path::{Path, PathBuf};

const LINE_LIMIT: usize = 8192;

/// Junta os pedaços do stdout em linhas e guarda os adaptadores ignorados.
#[derive(Default)]
pub(crate) struct LoraScan {
    line: String,
    pub ignored: Vec<String>,
}

impl LoraScan {
    pub(crate) fn push(&mut self, chunk: &str) {
        self.line.push_str(chunk);
        while let Some(end) = self.line.find('\n') {
            if let Some(path) = ignored_lora(&self.line[..end])
                && !self.ignored.contains(&path)
            {
                self.ignored.push(path);
            }
            self.line.drain(..=end);
        }
        if self.line.len() > LINE_LIMIT {
            self.line.clear();
        }
    }
}

fn ignored_lora(line: &str) -> Option<String> {
    let rest = line.split_once("Only (0 /")?.1;
    if !rest.contains("LoRA tensors have been applied") {
        return None;
    }
    let path = rest.split_once("lora_file_path = ")?.1;
    let path = path.split(" --- ").next()?.trim();
    (!path.is_empty()).then(|| path.to_owned())
}

/// Arquivo ao lado da imagem com um `LoRA` ignorado por linha.
///
/// O app lê o mesmo nome em `apps/desktop/src-tauri/src/lora.rs`.
pub(crate) fn sidecar(output: &Path) -> PathBuf {
    PathBuf::from(format!("{}.lora-ignorado", output.display()))
}

pub(crate) fn write_sidecar(output: &Path, ignored: &[String]) {
    if ignored.is_empty() {
        return;
    }
    let _ = std::fs::write(sidecar(output), ignored.join("\n"));
}

#[cfg(test)]
mod tests {
    use super::{LoraScan, sidecar};
    use std::path::Path;

    #[test]
    fn acha_o_lora_sem_nenhum_tensor_aplicado() {
        let mut scan = LoraScan::default();
        scan.push(
            "[W] unused lora tensor |lora.model.x| --- lora.hpp:1029\n[W] Only (0 / 912) LoRA ",
        );
        scan.push(
            "tensors have been applied, lora_file_path = /m/Kafka.safetensors --- lora.hpp:1044\n",
        );
        scan.push("[W] Only (320 / 384) LoRA tensors have been applied, lora_file_path = /m/q.safetensors --- x\n");
        scan.push("[I] (448 / 448) LoRA tensors have been applied, lora_file_path = /m/a.safetensors --- x\n");
        assert_eq!(scan.ignored, ["/m/Kafka.safetensors"]);
    }

    #[test]
    fn o_aviso_fica_ao_lado_da_imagem() {
        assert_eq!(
            sidecar(Path::new("/out/imagem_01.png")),
            Path::new("/out/imagem_01.png.lora-ignorado")
        );
    }
}
