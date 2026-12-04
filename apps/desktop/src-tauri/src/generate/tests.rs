use super::{backend_choice, restore_backend, set_backend};
use crate::db::Database;

#[test]
fn a_escolha_manual_vence_e_a_restauracao_volta_ao_setup() {
    let database = Database::open_in_memory().unwrap();
    database.migrate().unwrap();
    database.set_setup_flag("recommended", "vulkan").unwrap();
    assert_eq!(backend_choice(&database).unwrap().current, "vulkan");
    let chosen = set_backend(&database, "cpu").unwrap();
    assert_eq!(chosen.current, "cpu");
    assert_eq!(chosen.recommended.as_deref(), Some("vulkan"));
    assert!(set_backend(&database, "metal").is_err());
    assert_eq!(restore_backend(&database).unwrap().current, "vulkan");
}

#[test]
fn o_perfil_define_os_passos_e_o_modelo_resolvido_existe() {
    let database = Database::open_in_memory().unwrap();
    database.migrate().unwrap();
    database.set_setup_flag("profile", "minimo").unwrap();
    assert_eq!(super::generation_defaults(&database).steps, 20);
    database.set_setup_flag("profile", "intermediario").unwrap();
    assert_eq!(super::generation_defaults(&database).steps, 25);

    let root = std::env::temp_dir().join(format!("voxel-model-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let data = root.join("data");
    let models = data.join("models");
    std::fs::create_dir_all(&models).unwrap();
    let file = models.join("local.safetensors");
    std::fs::write(&file, "peso").unwrap();
    let bins = crate::probe::SdBinaries {
        vulkan: None,
        rocm: None,
        cuda: None,
        cpu: None,
        model: None,
    };
    let resolved =
        super::resolve_model(std::slice::from_ref(&models), "local.safetensors", &bins).unwrap();
    assert_eq!(resolved, file);
    assert!(super::resolve_model(&[models], "ausente", &bins).is_err());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_proporcao_entra_na_grade_de_64() {
    let mut request = super::GenerateRequest {
        prompt: "teste".to_owned(),
        negative_prompt: None,
        model_id: "sd15".to_owned(),
        width: 1024,
        height: 576,
        steps: 20,
        cfg: 7.0,
        seed: None,
        count: 1,
        mode: String::new(),
        strength: 0.75,
        source_path: None,
        mask_png: None,
        backend: String::new(),
        family: String::new(),
        output_dir: None,
        loras: Vec::new(),
    };
    assert_eq!(
        super::output_root_of(&request),
        super::output_root_of(&super::GenerateRequest {
            output_dir: Some("relativo".to_owned()),
            ..request.clone()
        })
    );
    request.output_dir = Some("/tmp/voxel-saida".to_owned());
    assert_eq!(
        super::output_root_of(&request),
        std::path::PathBuf::from("/tmp/voxel-saida")
    );
    request.output_dir = None;
    let wide = super::limits_of(&request);
    assert_eq!((wide.width, wide.height), (1024, 576));
    request.width = 576;
    request.height = 1024;
    let tall = super::limits_of(&request);
    assert_eq!((tall.width, tall.height), (576, 1024));
    request.width = 288;
    request.height = 4_000;
    let snapped = super::limits_of(&request);
    assert_eq!((snapped.width, snapped.height), (320, 1024));
    request.count = 12;
    assert_eq!(super::limits_of(&request).count, 12);
    request.count = 0;
    assert_eq!(super::limits_of(&request).count, 1);
    request.cfg = 700.0;
    request.family = "qwen".to_owned();
    assert_eq!(super::limits_of(&request).cfg.to_bits(), 4.0_f64.to_bits());
    request.family = "sd15".to_owned();
    assert_eq!(super::limits_of(&request).cfg.to_bits(), 12.0_f64.to_bits());
}

#[test]
fn o_appimage_acha_o_worker_ao_lado_do_executavel() {
    let root = std::env::temp_dir().join(format!("voxel-worker-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let exe = root.join("usr/bin/voxel");
    let worker = root.join("usr/lib/Voxel/voxel-sdcpp");
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    std::fs::create_dir_all(worker.parent().unwrap()).unwrap();
    std::fs::write(&exe, "").unwrap();
    std::fs::write(&worker, "worker").unwrap();
    assert_eq!(
        super::worker_beside(&exe).as_deref(),
        Some(worker.as_path())
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_previa_da_edicao_entra_mesmo_com_outro_total() {
    assert!(super::keep_step(20, 20, false));
    assert!(super::keep_step(15, 20, true));
    assert!(super::keep_step(0, 20, false));
    assert!(!super::keep_step(4, 20, false));
}
