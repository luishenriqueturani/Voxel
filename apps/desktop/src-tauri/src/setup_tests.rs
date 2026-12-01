use super::*;

fn quiet(
    database: &Database,
    paths: &SdBinaries,
    choices: &SetupChoices,
) -> Result<SetupConfirmation, String> {
    confirm(database, paths, choices, |_| {})
}

#[test]
fn sem_binario_conclui_e_nao_escolhe_backend() {
    let database = Database::open_in_memory().unwrap();
    database.migrate().unwrap();
    let mut seen = Vec::new();
    let snapshot = execute(&database, &SdBinaries::default(), |step| {
        seen.push(step.id.clone());
    })
    .unwrap();
    assert!(!snapshot.completed);
    assert!(snapshot.backend.is_none());
    assert!(snapshot.profile.is_some());
    assert_eq!(snapshot.catalog.len(), 5);
    assert!(snapshot.steps.iter().any(|step| step.id == "profile"));
    assert!(seen.iter().any(|id| id == "hardware"));
    assert_eq!(database.setup_flag("completed").unwrap().as_deref(), None);
    assert!(!status(&database).unwrap().completed);
}

#[test]
fn reset_permite_rodar_de_novo() {
    let database = Database::open_in_memory().unwrap();
    database.migrate().unwrap();
    execute(&database, &SdBinaries::default(), |_| {}).unwrap();
    database.reset_setup().unwrap();
    assert!(!status(&database).unwrap().completed);
}

#[test]
fn a_confirmacao_guarda_a_escolha_e_exige_a_imagem() {
    let database = Database::open_in_memory().unwrap();
    database.migrate().unwrap();
    execute(&database, &SdBinaries::default(), |_| {}).unwrap();
    let missing = quiet(
        &database,
        &SdBinaries::default(),
        &SetupChoices {
            models: vec!["sd15".to_owned(), "inventado".to_owned(), "sf3d".to_owned()],
            profile: Some("minimo".to_owned()),
            backend: Some("cpu".to_owned()),
        },
    )
    .unwrap();
    assert!(!missing.completed);
    assert_eq!(missing.outcome, "missing");
    assert_eq!(
        database.setup_flag("models").unwrap().as_deref(),
        Some("sd15")
    );
    assert_eq!(
        database.setup_flag("profile").unwrap().as_deref(),
        Some("minimo")
    );

    let dir = std::env::temp_dir().join(format!("voxel-confirm-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let binary = script(&dir);
    let model = dir.join("modelo");
    std::fs::write(&model, "pesos").unwrap();
    let mut notes = Vec::new();
    let passed = confirm(
        &database,
        &SdBinaries {
            cpu: Some(binary),
            model: Some(model),
            ..SdBinaries::default()
        },
        &SetupChoices {
            models: vec!["sd15".to_owned(), "triposr".to_owned()],
            profile: None,
            backend: None,
        },
        |step| notes.push(step.clone()),
    )
    .unwrap();
    assert!(passed.completed);
    assert_eq!(passed.outcome, "passed");
    assert!(passed.image.unwrap().starts_with("iVBORw0KGgo"));
    assert!(status(&database).unwrap().completed);
    assert!(
        notes
            .iter()
            .any(|step| step.id == "test" && step.detail == "devices")
    );
    assert!(
        notes
            .iter()
            .any(|step| step.id == "test" && step.state == "passed")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn perfil_desconhecido_nao_grava() {
    let database = Database::open_in_memory().unwrap();
    database.migrate().unwrap();
    let error = quiet(
        &database,
        &SdBinaries::default(),
        &SetupChoices {
            models: Vec::new(),
            profile: Some("lunar".to_owned()),
            backend: None,
        },
    );
    assert!(error.is_err());
}

#[test]
fn sem_backend_ou_com_falha_o_setup_continua_aberto() {
    let database = Database::open_in_memory().unwrap();
    database.migrate().unwrap();
    database.set_setup_flag("profile", "alto").unwrap();
    let open = quiet(
        &database,
        &SdBinaries::default(),
        &SetupChoices {
            models: Vec::new(),
            profile: None,
            backend: None,
        },
    )
    .unwrap();
    assert_eq!(open.outcome, "no_backend");
    assert!(
        quiet(
            &database,
            &SdBinaries::default(),
            &SetupChoices {
                models: Vec::new(),
                profile: None,
                backend: Some("metal".to_owned()),
            },
        )
        .is_err()
    );

    let dir = std::env::temp_dir().join(format!("voxel-confirm-fail-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let binary = failing_script(&dir);
    let model = dir.join("modelo");
    std::fs::write(&model, "pesos").unwrap();
    let failed = quiet(
        &database,
        &SdBinaries {
            vulkan: Some(binary),
            model: Some(model),
            ..SdBinaries::default()
        },
        &SetupChoices {
            models: vec!["u2net".to_owned()],
            profile: Some("alto".to_owned()),
            backend: Some("vulkan".to_owned()),
        },
    )
    .unwrap();
    assert_eq!(failed.outcome, "failed");
    assert!(failed.detail.contains("quebrou"));
    assert!(!status(&database).unwrap().completed);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[ignore = "gera a imagem de teste do setup com o sd-cli"]
fn a_imagem_final_sai_no_backend_escolhido() {
    let bins = crate::probe::discover();
    assert!(bins.model.is_some(), "modelo sd15");
    assert!(bins.vulkan.is_some(), "sd-cli vulkan");
    let database = Database::open_in_memory().unwrap();
    database.migrate().unwrap();
    let result = quiet(
        &database,
        &bins,
        &SetupChoices {
            models: vec![
                "sd15".to_owned(),
                "triposr".to_owned(),
                "u2net".to_owned(),
                "sf3d".to_owned(),
            ],
            profile: Some("intermediario".to_owned()),
            backend: Some("vulkan".to_owned()),
        },
    )
    .unwrap();
    assert_eq!(result.outcome, "passed", "{}", result.detail);
    assert!(result.image.unwrap().starts_with("iVBORw0KGgo"));
    assert!(status(&database).unwrap().completed);
    assert_eq!(
        database.setup_flag("models").unwrap().as_deref(),
        Some("sd15,triposr,u2net,sf3d")
    );
}

fn failing_script(dir: &std::path::Path) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join("sd-cli");
    std::fs::write(
        &path,
        "#!/bin/sh\nif [ \"$1\" = \"--list-devices\" ]; then printf 'Vulkan0\\tGPU\\n'; exit 0; fi\necho quebrou >&2\nexit 134\n",
    )
    .unwrap();
    let mut permissions = std::fs::metadata(&path).unwrap().permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&path, permissions).unwrap();
    path
}

fn script(dir: &std::path::Path) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join("sd-cli");
    std::fs::write(
        &path,
        r#"#!/bin/sh
if [ "$1" = "--list-devices" ]; then
  printf 'CPU\tCPU\n'
  exit 0
fi
prev=""
for arg in "$@"; do
  if [ "$prev" = "-o" ]; then
    printf '\x89PNG\r\n\x1a\n' > "$arg"
    dd if=/dev/zero bs=1100 count=1 >> "$arg" 2>/dev/null
  fi
  prev="$arg"
done
exit 0
"#,
    )
    .unwrap();
    let mut permissions = std::fs::metadata(&path).unwrap().permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&path, permissions).unwrap();
    path
}
