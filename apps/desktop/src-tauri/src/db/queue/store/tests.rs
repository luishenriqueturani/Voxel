use crate::db::Database;
use crate::db::flows::{FlowDraft, FlowItem, FlowOverrides, MeshMode};
use voxel_queue::{Action, next_action};

fn flow_items() -> Vec<FlowItem> {
    vec![
        FlowItem {
            id: "a".to_owned(),
            prompt: "ferreiro".to_owned(),
            count: 1,
            mesh: MeshMode::All,
            template_id: None,
            overrides: FlowOverrides::default(),
        },
        FlowItem {
            id: "b".to_owned(),
            prompt: "guarda".to_owned(),
            count: 1,
            mesh: MeshMode::None,
            template_id: None,
            overrides: FlowOverrides::default(),
        },
    ]
}

#[test]
fn enfileira_e_retoma_do_mesmo_ponto() {
    let database = Database::open_in_memory().unwrap();
    database.migrate().unwrap();
    let flow = database
        .create_flow(&FlowDraft {
            name: "NPCs".to_owned(),
            template_id: None,
            path: None,
            output_dir: None,
            loras: Vec::new(),
            items: flow_items(),
        })
        .unwrap();
    let job = database.enqueue_flow(&flow.id).unwrap();
    assert_eq!(job.items.len(), 2);
    assert_eq!(job.items[0].prompt, "ferreiro");
    assert!(!job.end_retry);
    assert_eq!(database.active_queue_job().unwrap().unwrap().id, job.id);

    let progress = Database::queue_progress(&job);
    assert_eq!(next_action(&progress), Some((0, Action::Images)));
    let mut first = progress[0].clone();
    voxel_queue::record_images(&mut first, 1);
    database
        .record_queue_success(
            &job.items[0].id,
            Action::Images,
            &[super::QueueOutput {
                path: "/tmp/a.png".to_owned(),
                seed: Some(1),
            }],
            &first,
        )
        .unwrap();
    let resumed = database.queue_job(&job.id).unwrap();
    assert_eq!(resumed.items[0].status, "mesh");
    assert_eq!(resumed.items[0].image_paths, ["/tmp/a.png"]);
    assert_eq!(
        next_action(&Database::queue_progress(&resumed)),
        Some((0, Action::Mesh))
    );
}

#[test]
fn falha_isolada_guarda_o_log_e_deixa_o_proximo() {
    let database = Database::open_in_memory().unwrap();
    database.migrate().unwrap();
    let flow = database
        .create_flow(&FlowDraft {
            name: "NPCs".to_owned(),
            template_id: None,
            path: None,
            output_dir: None,
            loras: Vec::new(),
            items: flow_items(),
        })
        .unwrap();
    let job = database.enqueue_flow(&flow.id).unwrap();
    database
        .record_queue_failure(&job.items[0].id, "/tmp/erro.log", "falhou")
        .unwrap();
    let loaded = database.queue_job(&job.id).unwrap();
    assert_eq!(loaded.items[0].status, "failed");
    assert_eq!(loaded.items[0].error_log.as_deref(), Some("/tmp/erro.log"));
    assert_eq!(
        next_action(&Database::queue_progress(&loaded)),
        Some((1, Action::Images))
    );
}

#[test]
fn recusa_fluxo_sem_itens() {
    let database = Database::open_in_memory().unwrap();
    database.migrate().unwrap();
    let flow = database
        .create_flow(&FlowDraft {
            name: "Vazio".to_owned(),
            template_id: None,
            path: None,
            output_dir: None,
            loras: Vec::new(),
            items: vec![],
        })
        .unwrap();
    assert!(matches!(
        database.enqueue_flow(&flow.id),
        Err(crate::db::DbError::Invalid("fluxo sem itens"))
    ));
}

#[test]
fn o_ultimo_job_guarda_o_status_depois_de_concluir() {
    let database = Database::open_in_memory().unwrap();
    database.migrate().unwrap();
    let flow = database
        .create_flow(&FlowDraft {
            name: "NPCs".to_owned(),
            template_id: None,
            path: None,
            output_dir: None,
            loras: Vec::new(),
            items: flow_items(),
        })
        .unwrap();
    assert_eq!(database.latest_queue_status().unwrap(), None);
    let job = database.enqueue_flow(&flow.id).unwrap();
    assert_eq!(
        database.latest_queue_status().unwrap().as_deref(),
        Some("pending")
    );
    database.set_job_status(&job.id, "done").unwrap();
    assert_eq!(
        database.latest_queue_status().unwrap().as_deref(),
        Some("done")
    );
}

#[test]
fn enfileira_compondo_o_template() {
    let database = Database::open_in_memory().unwrap();
    database.migrate().unwrap();
    let template = database
        .create_template(&crate::db::TemplateDraft {
            name: "Personagem".to_owned(),
            body: "T-pose".to_owned(),
            negative: "fundo".to_owned(),
            placement: crate::db::templates::PromptPlacement::After,
        })
        .unwrap();
    let flow = database
        .create_flow(&FlowDraft {
            name: "NPCs".to_owned(),
            template_id: None,
            path: None,
            output_dir: None,
            loras: Vec::new(),
            items: vec![FlowItem {
                id: "a".to_owned(),
                prompt: "ferreiro".to_owned(),
                count: 1,
                mesh: MeshMode::None,
                template_id: Some(template.id),
                overrides: FlowOverrides {
                    negative: Some("borrado".to_owned()),
                    ..FlowOverrides::default()
                },
            }],
        })
        .unwrap();
    let job = database.enqueue_flow(&flow.id).unwrap();
    assert_eq!(job.items[0].prompt, "ferreiro, T-pose");
    assert_eq!(job.items[0].resolved.prompt, "ferreiro, T-pose");
    assert_eq!(job.items[0].resolved.negative, "fundo, borrado");
}

#[test]
fn enfileira_pausado_sem_ativar_e_guarda_a_pasta() {
    let database = Database::open_in_memory().unwrap();
    database.migrate().unwrap();
    let flow = database
        .create_flow(&FlowDraft {
            name: "NPCs".to_owned(),
            template_id: None,
            path: None,
            output_dir: Some("/tmp/voxel-saida".to_owned()),
            loras: Vec::new(),
            items: flow_items(),
        })
        .unwrap();
    let held = database.hold_flow(&flow.id).unwrap();
    assert_eq!(held.status, "paused");
    assert!(database.active_queue_job().unwrap().is_none());
    assert_eq!(
        held.items[0].resolved.output_dir.as_deref(),
        Some("/tmp/voxel-saida")
    );
    let jobs = database.unfinished_queue_jobs().unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].id, held.id);
    let resumed = database.resume_queue_job(&held.id).unwrap();
    assert_eq!(resumed.status, "pending");
    assert_eq!(database.active_queue_job().unwrap().unwrap().id, held.id);
}
