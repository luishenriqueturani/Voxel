use super::{import_kind, import_model, list_models, listed_kind, remove_model};
use voxel_models::{MachineFacts, WeightInfo};

fn facts(vram: u64) -> MachineFacts {
    MachineFacts {
        vram_bytes: vram,
        ram_bytes: 32 * 1024 * 1024 * 1024,
        vendor: None,
        vulkan: vram > 0,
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
fn importa_mostra_a_arquitetura_e_remove() {
    let root = std::env::temp_dir().join(format!("voxel-models-{}", std::process::id()));
    let source_dir = root.join("origem");
    let models = root.join("models");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&source_dir).unwrap();
    let source = sample(&source_dir);
    let imported = import_model(&models, &source, &facts(10_000_000)).unwrap();
    assert_eq!(
        imported.architecture.as_deref(),
        Some("stable-diffusion-v1")
    );
    assert_eq!(imported.compatibility, "compatible");
    assert_eq!(imported.license, "");
    assert!(!imported.catalog);
    assert!(
        imported
            .path
            .as_deref()
            .is_some_and(|path| path.ends_with("local.safetensors"))
    );
    assert!(import_model(&models, &source, &facts(10_000_000)).is_err());
    let small = list_models(std::slice::from_ref(&models), &facts(1)).unwrap();
    let local = small
        .iter()
        .find(|model| model.id == "local.safetensors")
        .unwrap();
    assert_eq!(local.compatibility, "caveat");
    remove_model(&models, "local.safetensors").unwrap();
    assert!(remove_model(&models, "../local.safetensors").is_err());
    let after = list_models(std::slice::from_ref(&models), &facts(10_000_000)).unwrap();
    assert!(after.iter().all(|model| model.id != "local.safetensors"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn qwen_image_gera_imagem_e_um_modelo_de_texto_nao() {
    assert_eq!(import_kind(Some("qwen_image21")), "image");
    assert_eq!(import_kind(Some("stable-diffusion-xl")), "image");
    assert_eq!(import_kind(Some("qwen2")), "unknown");
    assert_eq!(import_kind(None), "unknown");
}

#[test]
fn lora_sem_lora_no_nome_vira_lora_pelo_cabecalho() {
    let info = |lora| WeightInfo {
        architecture: "stable-diffusion".to_owned(),
        bytes: 1,
        lora,
        lora_family: None,
    };
    assert_eq!(
        listed_kind("Kafka_honkai_flux.safetensors", Some(&info(true))),
        "lora"
    );
    assert_eq!(listed_kind("meu_lora.safetensors", None), "lora");
    assert_eq!(listed_kind("sdxl.safetensors", Some(&info(false))), "image");
}

#[test]
fn lista_as_duas_pastas_e_importa_qwen_na_certa() {
    let root = std::env::temp_dir().join(format!("voxel-libs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let primary = root.join("principal");
    let qwen = root.join("disco-qwen");
    let source_dir = root.join("origem");
    std::fs::create_dir_all(&source_dir).unwrap();
    std::fs::create_dir_all(&qwen).unwrap();
    let source = sample(&source_dir);
    let qwen_source = source_dir.join("qwen-image.safetensors");
    std::fs::copy(&source, &qwen_source).unwrap();
    std::fs::write(qwen.join("qwen-base.gguf"), b"x").unwrap();
    let listed = list_models(&[primary.clone(), qwen.clone()], &facts(10_000_000)).unwrap();
    assert!(listed.iter().any(|model| model.id == "qwen-base.gguf"));
    let (_, dest) = super::import_into(
        &[primary.clone(), qwen.clone()],
        &qwen_source,
        None,
        None,
        &facts(10_000_000),
    )
    .unwrap();
    assert_eq!(dest, qwen);
    assert!(qwen.join("qwen-image.safetensors").is_file());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn mlx_nao_fica_compativel_pelo_tamanho() {
    let root = std::env::temp_dir().join(format!("voxel-mlx-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("estilo-MLX-4bit.safetensors"), b"x").unwrap();
    let listed = list_models(std::slice::from_ref(&root), &facts(10_000_000)).unwrap();
    let mlx = listed
        .iter()
        .find(|model| model.id == "estilo-MLX-4bit.safetensors")
        .unwrap();
    assert_eq!(mlx.compatibility, "incompatible");
    assert_eq!(
        mlx.reason.as_ref().map(|reason| reason.code),
        Some("requires_mlx")
    );
    let _ = std::fs::remove_dir_all(&root);
}
