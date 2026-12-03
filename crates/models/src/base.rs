//! Família-base de modelos e `LoRA`s, para casar um adaptador com o modelo.
//!
//! O `sd-cli` aceita qualquer `LoRA` e só ignora as camadas que não casam, então
//! a família evita escolher um adaptador que não muda nada na imagem.

use serde_json::Value;

use crate::family::{ImageFamily, family_from_arch, family_from_hint};

const META_KEYS: [&str; 3] = [
    "ss_base_model_version",
    "base_model",
    "modelspec.architecture",
];

/// Família de um `LoRA` pelos metadados ou, sem eles, pelos nomes das camadas.
#[must_use]
pub fn lora_family(header: &Value) -> Option<&'static str> {
    if let Some(meta) = header.get("__metadata__").and_then(Value::as_object) {
        for key in META_KEYS {
            if let Some(found) = meta.get(key).and_then(Value::as_str).and_then(from_text) {
                return Some(found);
            }
        }
    }
    let names = header.as_object()?.keys().map(String::as_str);
    from_keys(names)
}

/// Família de um modelo de imagem pelo nome, pelo caminho e pela arquitetura.
#[must_use]
pub fn model_family(hint: &str, architecture: Option<&str>) -> Option<&'static str> {
    // "stable-diffusion" sai de qualquer checkpoint sem metadado, SDXL inclusive.
    let architecture = architecture.filter(|name| !matches!(*name, "stable-diffusion" | "unknown"));
    if let Some(found) = architecture.and_then(other_family) {
        return Some(found);
    }
    if let Some(found) = architecture.and_then(family_from_arch) {
        return Some(found.as_str());
    }
    other_family(hint).or_else(|| family_from_hint(hint).map(ImageFamily::as_str))
}

fn from_text(text: &str) -> Option<&'static str> {
    let lower = text.to_ascii_lowercase();
    if lower.contains("qwen") {
        return Some("qwen");
    }
    if lower.contains("flux") {
        return Some("flux");
    }
    if let Some(found) = other_family(&lower) {
        return Some(found);
    }
    if ["sdxl", "-xl", "_xl", "xl-", "xl_", "illustrious", "pony"]
        .iter()
        .any(|item| lower.contains(item))
    {
        return Some("sdxl");
    }
    if ["sd_v1", "sd-v1", "sd1", "v1-5", "stable-diffusion-v1"]
        .iter()
        .any(|item| lower.contains(item))
    {
        return Some("sd15");
    }
    None
}

fn other_family(text: &str) -> Option<&'static str> {
    let lower = text.to_ascii_lowercase();
    if ["krea2", "krea-2", "krea_2"]
        .iter()
        .any(|item| lower.contains(item))
    {
        return Some("krea2");
    }
    if lower.contains("moss") {
        return Some("moss");
    }
    None
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Default)]
struct Marks {
    flux: bool,
    qwen: bool,
    unet: bool,
    xl: bool,
    moss: bool,
    krea: bool,
}

fn from_keys<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<&'static str> {
    let mut marks = Marks::default();
    for name in names {
        let has = |items: &[&str]| items.iter().any(|item| name.contains(item));
        marks.flux |= has(&[
            "double_blocks",
            "single_blocks",
            "single_transformer_blocks",
        ]);
        marks.qwen |= has(&["img_mlp", "txt_mlp", "img_mod", "txt_mod"]);
        marks.unet |= has(&[
            "input_blocks",
            "output_blocks",
            "middle_block",
            "down_blocks",
            "up_blocks",
        ]);
        marks.xl |= has(&[
            "lora_te2",
            "text_encoder_2",
            "transformer_blocks_1",
            "transformer_blocks.1.",
        ]);
        marks.moss |= name.contains("layers.") && has(&[".proj.ffn_up_gate", ".proj.qkv"]);
        marks.krea |= name.contains("blocks.") && has(&["attn.gate", "attn.qknorm"]);
    }
    if marks.flux {
        Some("flux")
    } else if marks.qwen {
        Some("qwen")
    } else if marks.unet {
        Some(if marks.xl { "sdxl" } else { "sd15" })
    } else if marks.moss {
        Some("moss")
    } else if marks.krea {
        Some("krea2")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{lora_family, model_family};

    fn keys(names: &[&str]) -> serde_json::Value {
        let mut map = serde_json::Map::new();
        for name in names {
            map.insert((*name).to_owned(), json!({}));
        }
        serde_json::Value::Object(map)
    }

    #[test]
    fn reconhece_a_familia_do_lora_pelas_camadas() {
        let cases = [
            ("lora_unet_double_blocks_0_img_mlp_0.lora_up.weight", "flux"),
            (
                "transformer.single_transformer_blocks.0.attn.to_k.lora_A.weight",
                "flux",
            ),
            (
                "transformer_blocks.0.img_mlp.proj.lora_A.default.weight",
                "qwen",
            ),
            ("diffusion_model.layers.0.proj.ffn_up_gate.lokr_w1", "moss"),
            (
                "diffusion_model.blocks.0.attn.gate.lora_down.weight",
                "krea2",
            ),
            (
                "lora_unet_input_blocks_4_1_proj_in.lora_down.weight",
                "sd15",
            ),
        ];
        for (name, family) in cases {
            assert_eq!(lora_family(&keys(&[name])), Some(family), "{name}");
        }
        let xl = keys(&[
            "lora_unet_input_blocks_4_1_proj_in.lora_down.weight",
            "lora_unet_input_blocks_4_1_transformer_blocks_1_attn1_to_k.lora_down.weight",
        ]);
        assert_eq!(lora_family(&xl), Some("sdxl"));
        assert_eq!(lora_family(&keys(&["foo.lora_A.weight"])), None);
    }

    #[test]
    fn os_metadados_vencem_as_camadas() {
        let header = json!({
            "__metadata__": {"ss_base_model_version": "moss_image"},
            "transformer_blocks.0.img_mlp.lora_A.weight": {},
        });
        assert_eq!(lora_family(&header), Some("moss"));
        let qwen = json!({"__metadata__": {"base_model": "Qwen/Qwen-Image-2.1"}});
        assert_eq!(lora_family(&qwen), Some("qwen"));
        let xl =
            json!({"__metadata__": {"modelspec.architecture": "stable-diffusion-xl-v1-base/lora"}});
        assert_eq!(lora_family(&xl), Some("sdxl"));
    }

    #[test]
    fn familia_do_modelo_pelo_nome_e_pela_arquitetura() {
        assert_eq!(model_family("hub/Qwen/Qwen-Image-2.1", None), Some("qwen"));
        assert_eq!(
            model_family("hub/axiomofmind/Moss-image/merged-model", None),
            Some("moss")
        );
        assert_eq!(model_family("krea.gguf", Some("krea2")), Some("krea2"));
        assert_eq!(
            model_family("hub/black-forest-labs/FLUX.1-Krea-dev", None),
            Some("flux")
        );
        assert_eq!(model_family("peso.safetensors", Some("unknown")), None);
        assert_eq!(
            model_family("illustrious.safetensors", Some("stable-diffusion")),
            Some("sdxl")
        );
        assert_eq!(
            model_family("peso.safetensors", Some("stable-diffusion")),
            None
        );
    }
}
