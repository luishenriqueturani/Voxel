//! Família de imagem lida do arquivo, sem o preset do usuário.

use std::fs::File;
use std::path::Path;

use serde_json::Value;

use crate::import::inspect_file;

/// Famílias que o `sd-cli` trata de forma diferente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFamily {
    Sd15,
    Sdxl,
    Flux,
    Qwen,
}

impl ImageFamily {
    /// Identificador gravado no preset (`sd15`, `sdxl`, `flux`, `qwen`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sd15 => "sd15",
            Self::Sdxl => "sdxl",
            Self::Flux => "flux",
            Self::Qwen => "qwen",
        }
    }

    /// Nome curto para o parecer no modal.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Sd15 => "SD 1.5",
            Self::Sdxl => "SDXL",
            Self::Flux => "Flux",
            Self::Qwen => "Qwen Image",
        }
    }

    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "sd15" => Some(Self::Sd15),
            "sdxl" => Some(Self::Sdxl),
            "flux" => Some(Self::Flux),
            "qwen" => Some(Self::Qwen),
            _ => None,
        }
    }

    #[must_use]
    pub const fn cfg_min(self) -> f64 {
        match self {
            Self::Qwen | Self::Flux => 1.0,
            Self::Sdxl => 4.0,
            Self::Sd15 => 5.0,
        }
    }

    #[must_use]
    pub const fn cfg_max(self) -> f64 {
        match self {
            Self::Qwen | Self::Flux => 4.0,
            Self::Sdxl => 8.0,
            Self::Sd15 => 12.0,
        }
    }
}

/// CFG na faixa da família. Sem família reconhecida, mantém o teto antigo (0–30).
#[must_use]
pub fn clamp_cfg(family: &str, cfg: f64) -> f64 {
    let (min, max) =
        ImageFamily::from_id(family).map_or((0.0, 30.0), |item| (item.cfg_min(), item.cfg_max()));
    if cfg.is_finite() {
        cfg.clamp(min, max)
    } else {
        min
    }
}

/// Família efetiva do checkpoint, da pasta Diffusers ou do GGUF.
#[must_use]
pub fn family_of(path: &Path) -> Option<ImageFamily> {
    if path.is_dir() {
        return family_from_index(path);
    }
    inspect_file(path)
        .ok()
        .and_then(|info| family_from_arch(&info.architecture))
}

/// Converte a arquitetura do cabeçalho na família do preset.
#[must_use]
pub fn family_from_arch(architecture: &str) -> Option<ImageFamily> {
    let name = architecture.to_ascii_lowercase();
    if name.starts_with("qwen_image") || name.contains("qwenimage") {
        return Some(ImageFamily::Qwen);
    }
    if name.contains("flux") {
        return Some(ImageFamily::Flux);
    }
    if name.contains("sdxl") || name.contains("xl") {
        return Some(ImageFamily::Sdxl);
    }
    if name.contains("stable-diffusion") || name.contains("sd1") {
        return Some(ImageFamily::Sd15);
    }
    None
}

/// Família a partir do repositório, do nome do pacote ou da pasta.
///
/// Qwen e Flux entram pelo nome (não só pelo cabeçalho), para o destino do
/// download coincidir com os pesos da mesma família.
#[must_use]
pub fn family_from_hint(text: &str) -> Option<ImageFamily> {
    let name = text.to_ascii_lowercase();
    if name.contains("qwen") {
        return Some(ImageFamily::Qwen);
    }
    if name.contains("flux") {
        return Some(ImageFamily::Flux);
    }
    family_from_arch(&name).or_else(|| hint_family(&name))
}

fn hint_family(name: &str) -> Option<ImageFamily> {
    const SDXL: &[&str] = &[
        "illustrious",
        "pony",
        "animagine",
        "noobai",
        "noob-ai",
        "realvis",
        "juggernaut",
    ];
    const SD15: &[&str] = &[
        "sd15",
        "sd-1.5",
        "sd 1.5",
        "v1-5",
        "anything",
        "counterfeit",
        "meina",
    ];
    if SDXL.iter().any(|item| name.contains(item)) {
        return Some(ImageFamily::Sdxl);
    }
    if SD15.iter().any(|item| name.contains(item)) {
        return Some(ImageFamily::Sd15);
    }
    None
}

/// Peças que um transformer solto não achou ao lado. Vazio quando nada falta.
#[must_use]
pub fn missing_parts(path: &Path) -> Vec<&'static str> {
    if is_lora_name(path) {
        return vec!["modelo-base"];
    }
    let family = family_of(path);
    if path.is_dir() {
        return dir_missing(path, family);
    }
    match family {
        Some(ImageFamily::Qwen) => file_missing(path, &[("VAE", &["vae"]), ("LLM", LLM_DIRS)]),
        Some(ImageFamily::Flux) => file_missing(
            path,
            &[
                ("VAE", &["vae"]),
                ("CLIP-L", &["text_encoder", "clip_l"]),
                ("T5-XXL", &["text_encoder_2", "t5xxl", "t5"]),
            ],
        ),
        _ => Vec::new(),
    }
}

const LLM_DIRS: &[&str] = &["text_encoders", "text_encoder"];

fn family_from_index(path: &Path) -> Option<ImageFamily> {
    let file = File::open(path.join("model_index.json")).ok()?;
    let value: Value = serde_json::from_reader(file).ok()?;
    let class_name = value.get("_class_name")?.as_str()?;
    family_from_arch(class_name).or_else(|| pipeline_family(class_name))
}

fn pipeline_family(class_name: &str) -> Option<ImageFamily> {
    let name = class_name.to_ascii_lowercase();
    if name.contains("qwen") {
        Some(ImageFamily::Qwen)
    } else if name.contains("flux") {
        Some(ImageFamily::Flux)
    } else if name.contains("xl") {
        Some(ImageFamily::Sdxl)
    } else if name.contains("stable") {
        Some(ImageFamily::Sd15)
    } else {
        None
    }
}

fn is_lora_name(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.to_ascii_lowercase().contains("lora"))
}

fn dir_missing(path: &Path, family: Option<ImageFamily>) -> Vec<&'static str> {
    match family {
        Some(ImageFamily::Qwen) => {
            missing_flags(&[("VAE", has_dir(path, "vae")), ("LLM", has_llm(path))])
        }
        Some(ImageFamily::Flux) => missing_flags(&[
            ("VAE", has_dir(path, "vae")),
            ("CLIP-L", has_dir(path, "text_encoder")),
            ("T5-XXL", has_dir(path, "text_encoder_2")),
        ]),
        _ => Vec::new(),
    }
}

fn file_missing(path: &Path, needed: &[(&'static str, &[&str])]) -> Vec<&'static str> {
    let Some(parent) = path.parent() else {
        return needed.iter().map(|(name, _)| *name).collect();
    };
    needed
        .iter()
        .filter_map(|(name, dirs)| {
            let found = dirs.iter().any(|dir| has_dir(parent, dir));
            (!found).then_some(*name)
        })
        .collect()
}

fn missing_flags(flags: &[(&'static str, bool)]) -> Vec<&'static str> {
    flags
        .iter()
        .filter_map(|(name, present)| (!present).then_some(*name))
        .collect()
}

fn has_llm(root: &Path) -> bool {
    has_dir(root, "text_encoders") || has_dir(root, "text_encoder")
}

fn has_dir(root: &Path, folder: &str) -> bool {
    let dir = root.join(folder);
    dir.is_dir() && std::fs::read_dir(&dir).is_ok_and(|entries| entries.flatten().next().is_some())
}

#[cfg(test)]
mod tests {
    use super::{
        ImageFamily, clamp_cfg, family_from_arch, family_from_hint, family_of, missing_parts,
    };
    use crate::import::inspect_file;

    fn write_gguf(path: &std::path::Path, architecture: &str) {
        let mut data = b"GGUF".to_vec();
        data.extend_from_slice(&3_u32.to_le_bytes());
        data.extend_from_slice(&0_u64.to_le_bytes());
        data.extend_from_slice(&1_u64.to_le_bytes());
        push_string(&mut data, "general.architecture");
        data.extend_from_slice(&8_u32.to_le_bytes());
        push_string(&mut data, architecture);
        std::fs::write(path, data).unwrap();
    }

    fn push_string(bytes: &mut Vec<u8>, text: &str) {
        bytes.extend_from_slice(&(text.len() as u64).to_le_bytes());
        bytes.extend_from_slice(text.as_bytes());
    }

    fn write_header(path: &std::path::Path, json: &[u8]) {
        let mut bytes = (json.len() as u64).to_le_bytes().to_vec();
        bytes.extend_from_slice(json);
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn a_arquitetura_do_cabecalho_vira_familia() {
        assert_eq!(family_from_arch("qwen_image21"), Some(ImageFamily::Qwen));
        assert_eq!(family_from_arch("flux"), Some(ImageFamily::Flux));
        assert_eq!(
            family_from_arch("stable-diffusion-xl"),
            Some(ImageFamily::Sdxl)
        );
        assert_eq!(
            family_from_arch("stable-diffusion-v1"),
            Some(ImageFamily::Sd15)
        );
        assert_eq!(family_from_arch("unknown"), None);
    }

    #[test]
    fn o_nome_do_repo_aponta_a_familia() {
        assert_eq!(
            family_from_hint("Qwen/Qwen-Image-2512"),
            Some(ImageFamily::Qwen)
        );
        assert_eq!(
            family_from_hint("black-forest-labs/FLUX.1-dev"),
            Some(ImageFamily::Flux)
        );
        assert_eq!(
            family_from_hint("OnomaAIResearch/Illustrious-xl-v2.0"),
            Some(ImageFamily::Sdxl)
        );
        assert_eq!(
            family_from_hint("Linaqruf/animagine-xl-4.0"),
            Some(ImageFamily::Sdxl)
        );
        assert_eq!(
            family_from_hint("runwayml/stable-diffusion-v1-5"),
            Some(ImageFamily::Sd15)
        );
        assert_eq!(family_from_hint("acme/desconhecido"), None);
    }

    #[test]
    fn o_cfg_obedece_a_faixa_da_familia() {
        assert_eq!(clamp_cfg("qwen", 700.0).to_bits(), 4.0_f64.to_bits());
        assert_eq!(clamp_cfg("flux", 0.0).to_bits(), 1.0_f64.to_bits());
        assert_eq!(clamp_cfg("sdxl", 12.0).to_bits(), 8.0_f64.to_bits());
        assert_eq!(clamp_cfg("sd15", 1.0).to_bits(), 5.0_f64.to_bits());
        assert_eq!(clamp_cfg("sd15", 7.0).to_bits(), 7.0_f64.to_bits());
        assert_eq!(
            clamp_cfg("desconhecida", 700.0).to_bits(),
            30.0_f64.to_bits()
        );
    }

    #[test]
    fn o_gguf_qwen_sem_vizinhos_pede_vae_e_llm() {
        let root = std::env::temp_dir().join(format!("voxel-family-qwen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let gguf = root.join("qwen.gguf");
        write_gguf(&gguf, "qwen_image21");
        assert_eq!(family_of(&gguf), Some(ImageFamily::Qwen));
        assert_eq!(missing_parts(&gguf), ["VAE", "LLM"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn o_safetensors_flux_e_o_lora_divergem() {
        let root = std::env::temp_dir().join(format!("voxel-family-flux-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let flux = root.join("transformer.safetensors");
        write_header(
            &flux,
            br#"{"double_blocks.0.img_attn.qkv.weight":{"dtype":"F32","shape":[1],"data_offsets":[0,4]}}"#,
        );
        assert_eq!(inspect_file(&flux).unwrap().architecture, "flux");
        assert_eq!(family_of(&flux), Some(ImageFamily::Flux));
        assert_eq!(missing_parts(&flux), ["VAE", "CLIP-L", "T5-XXL"]);

        let lora = root.join("omni-lora.safetensors");
        write_header(
            &lora,
            br#"{"transformer.lora_A.weight":{"dtype":"F32","shape":[1],"data_offsets":[0,4]}}"#,
        );
        assert_eq!(missing_parts(&lora), ["modelo-base"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_pasta_qwen_completa_nao_falta_peca() {
        let root = std::env::temp_dir().join(format!("voxel-family-dir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("vae")).unwrap();
        std::fs::create_dir_all(root.join("text_encoder")).unwrap();
        std::fs::write(root.join("vae/peso.safetensors"), []).unwrap();
        std::fs::write(root.join("text_encoder/model.safetensors"), []).unwrap();
        std::fs::write(
            root.join("model_index.json"),
            r#"{"_class_name":"QwenImage21Pipeline"}"#,
        )
        .unwrap();
        assert_eq!(family_of(&root), Some(ImageFamily::Qwen));
        assert!(missing_parts(&root).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}
