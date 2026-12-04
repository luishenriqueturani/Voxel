use super::{ImageBatch, QueueExecutor, drive_until_idle};
use crate::db::flows::{FlowDraft, FlowItem, FlowOverrides, MeshMode};
use crate::db::{Database, QueueOutput, QueueResolved};

struct Fake {
    fail_on: Option<String>,
    vram_once: std::sync::Mutex<bool>,
    logs: std::sync::Mutex<Vec<String>>,
    steps: std::sync::Mutex<Vec<String>>,
}

impl Fake {
    fn new(fail_on: Option<&str>) -> Self {
        Self {
            fail_on: fail_on.map(ToOwned::to_owned),
            vram_once: std::sync::Mutex::default(),
            logs: std::sync::Mutex::default(),
            steps: std::sync::Mutex::default(),
        }
    }

    fn vram_once() -> Self {
        let fake = Self::new(None);
        *fake.vram_once.lock().expect("vram") = true;
        fake
    }
}

impl QueueExecutor for Fake {
    fn generate(
        &self,
        _item_id: &str,
        resolved: &QueueResolved,
        start: u32,
        remaining: u32,
    ) -> Result<ImageBatch, String> {
        self.steps
            .lock()
            .expect("steps")
            .push(format!("img:{}:{}", resolved.prompt, resolved.resolution));
        if self.fail_on.as_deref() == Some(resolved.prompt.as_str()) {
            return Err("gpu".to_owned());
        }
        {
            let mut once = self.vram_once.lock().expect("vram");
            if *once {
                *once = false;
                return Err("CUDA out of memory".to_owned());
            }
        }
        Ok(ImageBatch {
            finished: true,
            outputs: (0..remaining)
                .map(|offset| QueueOutput {
                    path: format!("{}-{}.png", resolved.prompt, start + offset),
                    seed: Some(i64::from(start + offset)),
                })
                .collect(),
        })
    }

    fn mesh(&self, image: &str, optimize: bool) -> Result<QueueOutput, String> {
        self.steps
            .lock()
            .expect("steps")
            .push(format!("mesh:{image}:{optimize}"));
        if optimize {
            let mut once = self.vram_once.lock().expect("vram");
            if *once {
                *once = false;
                return Err("CUDA out of memory".to_owned());
            }
        }
        Ok(QueueOutput {
            path: format!("{image}.glb"),
            seed: None,
        })
    }

    fn write_log(&self, summary: &str, detail: &str) -> Result<String, String> {
        let path = format!("/tmp/{summary}.log");
        self.logs
            .lock()
            .expect("logs")
            .push(format!("{path}:{detail}"));
        Ok(path)
    }
}

fn items() -> Vec<FlowItem> {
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

fn queued() -> (Database, String) {
    let database = Database::open_in_memory().unwrap();
    database.migrate().unwrap();
    let flow = database
        .create_flow(&FlowDraft {
            name: "NPCs".to_owned(),
            template_id: None,
            path: None,
            output_dir: None,
            loras: Vec::new(),
            items: items(),
        })
        .unwrap();
    let job = database.enqueue_flow(&flow.id).unwrap();
    (database, job.id)
}

#[test]
fn intercala_imagens_e_3d_e_segue_o_proximo_item() {
    let (database, id) = queued();
    let fake = Fake::new(None);
    drive_until_idle(&database, &fake).unwrap();
    let job = database.queue_job(&id).unwrap();
    assert_eq!(job.status, "done");
    assert_eq!(job.items[0].status, "done");
    assert_eq!(job.items[1].status, "done");
    assert_eq!(
        fake.steps.lock().expect("steps").as_slice(),
        [
            "img:ferreiro:512",
            "mesh:ferreiro-0.png:false",
            "img:guarda:512"
        ]
    );
    assert!(fake.logs.lock().expect("logs").is_empty());
    assert!(database.active_queue_job().unwrap().is_none());
}

#[test]
fn falha_isolada_grava_log_e_nao_para_a_fila() {
    let (database, id) = queued();
    let fake = Fake::new(Some("ferreiro"));
    drive_until_idle(&database, &fake).unwrap();
    let job = database.queue_job(&id).unwrap();
    assert_eq!(job.items[0].status, "failed");
    assert_eq!(job.items[0].error_log.as_deref(), Some("/tmp/ferreiro.log"));
    assert_eq!(job.items[1].status, "done");
    assert_eq!(job.status, "done");
    assert!(!fake.logs.lock().expect("logs").is_empty());
    assert_eq!(
        fake.steps.lock().expect("steps").as_slice(),
        ["img:ferreiro:512", "img:guarda:512", "img:ferreiro:512"]
    );
}

#[test]
fn imagem_que_falha_deixa_o_item_seguir() {
    let database = Database::open_in_memory().unwrap();
    database.migrate().unwrap();
    let flow = database
        .create_flow(&FlowDraft {
            name: "lote".to_owned(),
            template_id: None,
            path: None,
            output_dir: None,
            loras: Vec::new(),
            items: vec![FlowItem {
                id: "a".to_owned(),
                prompt: "mago".to_owned(),
                count: 3,
                mesh: MeshMode::None,
                template_id: None,
                overrides: FlowOverrides::default(),
            }],
        })
        .unwrap();
    let job = database.enqueue_flow(&flow.id).unwrap();
    drive_until_idle(&database, &OneOfThree).unwrap();
    let loaded = database.queue_job(&job.id).unwrap();
    assert_eq!(loaded.items[0].status, "done");
    assert_eq!(loaded.items[0].images, 1);
    assert_eq!(loaded.items[0].count, 3);
    assert_eq!(loaded.status, "done");
}

struct OneOfThree;

impl QueueExecutor for OneOfThree {
    fn generate(
        &self,
        _item_id: &str,
        resolved: &QueueResolved,
        _start: u32,
        _remaining: u32,
    ) -> Result<ImageBatch, String> {
        Ok(ImageBatch {
            finished: true,
            outputs: vec![QueueOutput {
                path: format!("{}-0.png", resolved.prompt),
                seed: Some(1),
            }],
        })
    }

    fn mesh(&self, image: &str, _optimize: bool) -> Result<QueueOutput, String> {
        Ok(QueueOutput {
            path: format!("{image}.glb"),
            seed: None,
        })
    }

    fn write_log(&self, summary: &str, _detail: &str) -> Result<String, String> {
        Ok(format!("/tmp/{summary}.log"))
    }
}

#[test]
fn falta_de_vram_repete_com_resolucao_menor() {
    let (database, id) = queued();
    let fake = Fake::vram_once();
    drive_until_idle(&database, &fake).unwrap();
    let job = database.queue_job(&id).unwrap();
    assert_eq!(job.items[0].status, "done");
    assert_eq!(job.items[0].resolved.resolution, 256);
    assert_eq!(
        fake.steps.lock().expect("steps").as_slice()[..2],
        ["img:ferreiro:512", "img:ferreiro:256"]
    );
    assert!(fake.logs.lock().expect("logs").is_empty());
}

struct Stopper<'a> {
    database: &'a Database,
    pause: bool,
}

impl QueueExecutor for Stopper<'_> {
    fn generate(
        &self,
        _item_id: &str,
        _resolved: &QueueResolved,
        _start: u32,
        _remaining: u32,
    ) -> Result<ImageBatch, String> {
        if self.pause {
            self.database.pause_queue().unwrap();
        } else {
            self.database.cancel_queue().unwrap();
        }
        Err("cancelado".to_owned())
    }

    fn mesh(&self, _image: &str, _optimize: bool) -> Result<QueueOutput, String> {
        Err("cancelado".to_owned())
    }

    fn write_log(&self, _summary: &str, _detail: &str) -> Result<String, String> {
        Ok("/tmp/stop.log".to_owned())
    }
}

#[test]
fn pausar_nao_marca_o_item_como_falho() {
    let (database, id) = queued();
    drive_until_idle(
        &database,
        &Stopper {
            database: &database,
            pause: true,
        },
    )
    .unwrap();
    let job = database.queue_job(&id).unwrap();
    assert_eq!(job.status, "paused");
    assert_eq!(job.items[0].status, "pending");
    assert!(database.active_queue_job().unwrap().is_none());
    database.resume_queue().unwrap();
    let fake = Fake::new(None);
    drive_until_idle(&database, &fake).unwrap();
    assert_eq!(database.queue_job(&id).unwrap().status, "done");
}

#[test]
fn cancelar_interrompe_os_pendentes() {
    let (database, id) = queued();
    drive_until_idle(
        &database,
        &Stopper {
            database: &database,
            pause: false,
        },
    )
    .unwrap();
    let job = database.queue_job(&id).unwrap();
    assert_eq!(job.status, "cancelled");
    assert_eq!(job.items[0].status, "cancelled");
    assert_eq!(job.items[1].status, "cancelled");
}
