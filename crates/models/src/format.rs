//! Caixa e quantização lidas do nome do arquivo, para o selo não olhar só o tamanho.

use crate::import::estimate_by_size;
use crate::seal::{Compatibility, Reason};

const QUANTS: &[(&str, &str)] = &[
    ("mlx-8bit", "MLX-8bit"),
    ("mlx-6bit", "MLX-6bit"),
    ("mlx-4bit", "MLX-4bit"),
    ("mlx_8bit", "MLX-8bit"),
    ("mlx_6bit", "MLX-6bit"),
    ("mlx_4bit", "MLX-4bit"),
    ("nvfp4", "NVFP4"),
    ("gptq", "GPTQ"),
    ("awq", "AWQ"),
    ("q8_0", "Q8_0"),
    ("q6_k", "Q6_K"),
    ("q5_k_m", "Q5_K_M"),
    ("q5_k_s", "Q5_K_S"),
    ("q4_k_m", "Q4_K_M"),
    ("q4_k_s", "Q4_K_S"),
    ("q4_k_l", "Q4_K_L"),
    ("q3_k_m", "Q3_K_M"),
    ("q4_0", "Q4_0"),
    ("q4_1", "Q4_1"),
    ("q5_0", "Q5_0"),
    ("q5_1", "Q5_1"),
    ("bf16", "BF16"),
    ("fp16", "FP16"),
    ("fp8", "FP8"),
    ("int8", "INT8"),
    ("f16", "FP16"),
    ("f32", "FP32"),
    ("mlx", "MLX"),
    ("q8", "Q8"),
    ("q6", "Q6"),
    ("q5", "Q5"),
    ("q4", "Q4"),
];

/// Caixa e compressão reconhecidas no nome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightFormat {
    pub container: &'static str,
    pub quant: &'static str,
}

/// Lê `.safetensors` / `.gguf` e siglas de quantização no nome.
#[must_use]
pub fn from_name(name: &str) -> WeightFormat {
    let lower = name.to_ascii_lowercase();
    let container = if lower.contains(".gguf") {
        "gguf"
    } else if lower.contains(".safetensors") {
        "safetensors"
    } else {
        ""
    };
    WeightFormat {
        container,
        quant: quant_of(&lower),
    }
}

/// Texto para a interface: `GGUF · Q4_K_M`.
#[must_use]
pub fn label(name: &str) -> String {
    label_of(&from_name(name))
}

/// Selo: recusa `MLX` / `NVFP4` / `GPTQ` / `AWQ`; o resto segue o tamanho vs. VRAM.
#[must_use]
pub fn seal_of(name: &str, bytes: u64, vram_bytes: u64) -> Compatibility {
    if let Some(reason) = block_reason(&from_name(name)) {
        return Compatibility::Incompatible(reason);
    }
    estimate_by_size(bytes, vram_bytes)
}

fn label_of(format: &WeightFormat) -> String {
    match (container_label(format.container), format.quant) {
        ("", "") => String::new(),
        (box_name, "") => box_name.to_owned(),
        ("", quant) => quant.to_owned(),
        (box_name, quant) => format!("{box_name} · {quant}"),
    }
}

fn container_label(container: &str) -> &'static str {
    match container {
        "gguf" => "GGUF",
        "safetensors" => "Safetensors",
        _ => "",
    }
}

fn quant_of(lower: &str) -> &'static str {
    QUANTS
        .iter()
        .find(|(needle, _)| lower.contains(needle))
        .map_or("", |(_, label)| *label)
}

fn block_reason(format: &WeightFormat) -> Option<Reason> {
    let quant = format.quant.to_ascii_lowercase();
    if quant.starts_with("mlx") {
        return Some(Reason::RequiresMlx);
    }
    if quant == "nvfp4" {
        return Some(Reason::RequiresNvfp4);
    }
    if quant == "gptq" || quant == "awq" {
        return Some(Reason::UnsupportedQuant);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{from_name, label, seal_of};
    use crate::seal::{Compatibility, Reason};

    #[test]
    fn le_a_caixa_e_a_quantizacao_do_nome() {
        assert_eq!(label("qwen-image-2.1-UC-Q4_K_M.gguf"), "GGUF · Q4_K_M");
        assert_eq!(
            label("qwen-image-2.1-UC-MLX-4bit.safetensors"),
            "Safetensors · MLX-4bit"
        );
        assert_eq!(label("v1-5-pruned-emaonly.safetensors"), "Safetensors");
        assert_eq!(label("flux-nvfp4.safetensors"), "Safetensors · NVFP4");
        assert_eq!(label("pessoa-gptq.safetensors"), "Safetensors · GPTQ");
        assert_eq!(from_name("merged-model").container, "");
    }

    #[test]
    fn mlx_nvfp4_e_gptq_nao_viram_compativeis_pelo_tamanho() {
        assert_eq!(
            seal_of("estilo-MLX-4bit.safetensors", 10, 8_000_000_000),
            Compatibility::Incompatible(Reason::RequiresMlx)
        );
        assert_eq!(
            seal_of("peso-NVFP4.safetensors", 10, 8_000_000_000),
            Compatibility::Incompatible(Reason::RequiresNvfp4)
        );
        assert_eq!(
            seal_of("peso-AWQ.safetensors", 10, 8_000_000_000),
            Compatibility::Incompatible(Reason::UnsupportedQuant)
        );
        assert_eq!(
            seal_of("qwen-Q4_K_M.gguf", 10, 8_000_000_000),
            Compatibility::Compatible
        );
        assert!(matches!(
            seal_of("qwen-Q4_K_M.gguf", 9_000_000_000, 8_000_000_000),
            Compatibility::Caveat(Reason::NeedsVram { .. })
        ));
    }
}
