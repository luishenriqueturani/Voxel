//! Enfileira, lê e grava o progresso de um job.

use rusqlite::{OptionalExtension, params};
use voxel_queue::{Action, ItemProgress};

use super::types::{QueueItem, QueueJob, QueueOutput, QueueResolved};
use super::{mesh_value, new_id, resolve_item, status_value};
use crate::db::{Database, DbError};
use crate::output::{unix_now, utc_timestamp};

impl Database {
    /// Cria um job com o snapshot dos itens do fluxo.
    ///
    /// # Errors
    ///
    /// Falha se o fluxo não existir, se não houver itens ou se o banco recusar a escrita.
    pub fn enqueue_flow(&self, flow_id: &str) -> Result<QueueJob, DbError> {
        self.enqueue_flow_as(flow_id, true)
    }

    /// Enfileira o fluxo pausado, sem o pump começar a gerar.
    ///
    /// # Errors
    ///
    /// Falha se o fluxo não existir, se não houver itens ou se o banco recusar a escrita.
    pub fn hold_flow(&self, flow_id: &str) -> Result<QueueJob, DbError> {
        self.enqueue_flow_as(flow_id, false)
    }

    fn enqueue_flow_as(&self, flow_id: &str, start: bool) -> Result<QueueJob, DbError> {
        let flow = self
            .list_flows()?
            .into_iter()
            .find(|entry| entry.id == flow_id)
            .ok_or(DbError::Missing)?;
        if flow.items.is_empty() {
            return Err(DbError::Invalid("fluxo sem itens"));
        }
        let templates = self.list_templates()?;
        let job_id = new_id();
        let now = utc_timestamp(unix_now());
        let status = if start { "pending" } else { "paused" };
        {
            let connection = self.lock()?;
            connection.execute(
                "INSERT INTO queue_jobs (id, flow_id, name, status, end_retry, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, 0, ?5, ?5)",
                params![job_id, flow.id, flow.name, status, now],
            )?;
            for (position, item) in flow.items.iter().enumerate() {
                let template_id = item.template_id.as_deref().or(flow.template_id.as_deref());
                let template =
                    template_id.and_then(|id| templates.iter().find(|entry| entry.id == id));
                let resolved =
                    resolve_item(item, template, flow.output_dir.as_deref(), &flow.loras);
                let payload = serde_json::to_string(&resolved)
                    .map_err(|_| DbError::Invalid("item de fila inválido"))?;
                let index =
                    i64::try_from(position).map_err(|_| DbError::Invalid("posição inválida"))?;
                connection.execute(
                    "INSERT INTO queue_items (
                        id, job_id, position, flow_item_id, status, mesh, count, images, meshes,
                        resolved, error_log, error_summary
                     ) VALUES (?1, ?2, ?3, ?4, 'pending', ?5, ?6, 0, 0, ?7, NULL, NULL)",
                    params![
                        new_id(),
                        job_id,
                        index,
                        item.id,
                        mesh_value(item.mesh),
                        item.count,
                        payload
                    ],
                )?;
            }
        }
        self.queue_job(&job_id)
    }

    /// Primeiro job pendente ou em execução. Pausado não entra: a fila espera o retomar.
    ///
    /// # Errors
    ///
    /// Falha se a leitura do banco falhar.
    pub fn active_queue_job(&self) -> Result<Option<QueueJob>, DbError> {
        let id: Option<String> = {
            let connection = self.lock()?;
            let mut statement = connection.prepare(
                "SELECT id FROM queue_jobs
                 WHERE status IN ('pending', 'running')
                 ORDER BY created_at, id
                 LIMIT 1",
            )?;
            let mut rows = statement.query([])?;
            match rows.next()? {
                Some(row) => Some(row.get(0)?),
                None => None,
            }
        };
        id.map(|value| self.queue_job(&value)).transpose()
    }

    /// Primeiro job pendente, em execução ou pausado.
    ///
    /// # Errors
    ///
    /// Falha se a leitura do banco falhar.
    pub fn unfinished_queue_job(&self) -> Result<Option<QueueJob>, DbError> {
        let id: Option<String> = {
            let connection = self.lock()?;
            let mut statement = connection.prepare(
                "SELECT id FROM queue_jobs
                 WHERE status IN ('pending', 'running', 'paused')
                 ORDER BY created_at, id
                 LIMIT 1",
            )?;
            let mut rows = statement.query([])?;
            match rows.next()? {
                Some(row) => Some(row.get(0)?),
                None => None,
            }
        };
        id.map(|value| self.queue_job(&value)).transpose()
    }

    /// Jobs ainda não encerrados, na ordem de criação.
    ///
    /// # Errors
    ///
    /// Falha se a leitura do banco falhar.
    pub fn unfinished_queue_jobs(&self) -> Result<Vec<QueueJob>, DbError> {
        let ids: Vec<String> = {
            let connection = self.lock()?;
            let mut statement = connection.prepare(
                "SELECT id FROM queue_jobs
                 WHERE status IN ('pending', 'running', 'paused')
                 ORDER BY created_at, id",
            )?;
            let rows = statement.query_map([], |row| row.get(0))?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        ids.into_iter().map(|id| self.queue_job(&id)).collect()
    }

    /// Job mais recente, inclusive já encerrado.
    ///
    /// # Errors
    ///
    /// Falha se a leitura do banco falhar.
    pub fn latest_queue_job(&self) -> Result<Option<QueueJob>, DbError> {
        let id: Option<String> = {
            let connection = self.lock()?;
            connection
                .query_row(
                    "SELECT id FROM queue_jobs ORDER BY updated_at DESC, id DESC LIMIT 1",
                    [],
                    |row| row.get(0),
                )
                .optional()?
        };
        id.map(|value| self.queue_job(&value)).transpose()
    }

    /// Status do job mais recente, inclusive já encerrado.
    ///
    /// # Errors
    ///
    /// Falha se a leitura do banco falhar.
    pub fn latest_queue_status(&self) -> Result<Option<String>, DbError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT status FROM queue_jobs ORDER BY updated_at DESC, id DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Job completo, com itens e caminhos.
    ///
    /// # Errors
    ///
    /// Falha se o job não existir.
    pub fn queue_job(&self, id: &str) -> Result<QueueJob, DbError> {
        let connection = self.lock()?;
        let (name, status, end_retry, created_at, updated_at): (String, String, i64, String, String) =
            connection
            .query_row(
                "SELECT name, status, end_retry, created_at, updated_at FROM queue_jobs WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
            )
            .map_err(|error| match error {
                rusqlite::Error::QueryReturnedNoRows => DbError::Missing,
                other => DbError::from(other),
            })?;
        let mut statement = connection.prepare(
            "SELECT id, status, mesh, count, images, meshes, resolved, error_log, error_summary
             FROM queue_items
             WHERE job_id = ?1
             ORDER BY position, id",
        )?;
        let rows = statement.query_map([id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, Option<String>>(7)?,
                row.get::<_, Option<String>>(8)?,
            ))
        })?;
        let raw = rows.collect::<Result<Vec<_>, _>>()?;
        drop(statement);
        let mut items = Vec::new();
        for (item_id, status, mesh, count, images, meshes, payload, error_log, error_summary) in raw
        {
            let resolved: QueueResolved = serde_json::from_str(&payload)
                .map_err(|_| DbError::Invalid("item de fila inválido"))?;
            let image_paths = image_paths_of(&connection, &item_id)?;
            items.push(QueueItem {
                prompt: resolved.prompt.clone(),
                id: item_id,
                status,
                count,
                mesh,
                images,
                meshes,
                resolved,
                error_log,
                error_summary,
                image_paths,
            });
        }
        Ok(QueueJob {
            id: id.to_owned(),
            name,
            status,
            end_retry: end_retry != 0,
            created_at,
            updated_at,
            items,
        })
    }

    /// Marca o job como em execução.
    ///
    /// # Errors
    ///
    /// Falha se o job não existir.
    pub fn mark_queue_running(&self, id: &str) -> Result<(), DbError> {
        self.set_job_status(id, "running")
    }

    /// Encerra o job quando não resta passo pendente.
    ///
    /// # Errors
    ///
    /// Falha se o job não existir.
    pub fn finish_queue_job(&self, id: &str) -> Result<(), DbError> {
        self.set_job_status(id, "done")?;
        self.release_held_jobs()?;
        Ok(())
    }

    /// Grava o progresso e as saídas de um passo bem-sucedido.
    ///
    /// # Errors
    ///
    /// Falha se o item não existir.
    pub fn record_queue_success(
        &self,
        item_id: &str,
        action: Action,
        outputs: &[QueueOutput],
        progress: &ItemProgress,
    ) -> Result<(), DbError> {
        let connection = self.lock()?;
        let kind = match action {
            Action::Images => "image",
            Action::Mesh => "mesh",
        };
        for (offset, output) in outputs.iter().enumerate() {
            let position = match action {
                Action::Images => progress
                    .images
                    .saturating_sub(u32::try_from(outputs.len()).unwrap_or(0)),
                Action::Mesh => progress.meshes.saturating_sub(1),
            }
            .saturating_add(u32::try_from(offset).unwrap_or(0));
            connection.execute(
                "INSERT INTO queue_outputs (id, item_id, kind, path, seed, position)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    new_id(),
                    item_id,
                    kind,
                    output.path,
                    output.seed,
                    i64::from(position)
                ],
            )?;
        }
        connection.execute(
            "UPDATE queue_items
             SET status = ?2, images = ?3, meshes = ?4, error_log = NULL, error_summary = NULL
             WHERE id = ?1",
            params![
                item_id,
                status_value(progress.status),
                i64::from(progress.images),
                i64::from(progress.meshes)
            ],
        )?;
        Ok(())
    }

    /// Marca o item como falho e guarda o caminho do log, sem abrir modal.
    ///
    /// # Errors
    ///
    /// Falha se o item não existir.
    pub fn record_queue_failure(
        &self,
        item_id: &str,
        log: &str,
        summary: &str,
    ) -> Result<(), DbError> {
        let changed = self.lock()?.execute(
            "UPDATE queue_items
             SET status = 'failed', error_log = ?2, error_summary = ?3
             WHERE id = ?1",
            params![item_id, log, summary],
        )?;
        if changed == 0 {
            return Err(DbError::Missing);
        }
        Ok(())
    }

    /// Atualiza o snapshot depois de um retry mais leve.
    ///
    /// # Errors
    ///
    /// Falha se o item não existir ou se o JSON for rejeitado.
    pub fn update_queue_resolved(
        &self,
        item_id: &str,
        resolved: &QueueResolved,
    ) -> Result<(), DbError> {
        let payload = serde_json::to_string(resolved)
            .map_err(|_| DbError::Invalid("item de fila inválido"))?;
        let changed = self.lock()?.execute(
            "UPDATE queue_items SET resolved = ?2 WHERE id = ?1",
            params![item_id, payload],
        )?;
        if changed == 0 {
            return Err(DbError::Missing);
        }
        Ok(())
    }

    pub(super) fn set_job_status(&self, id: &str, status: &str) -> Result<(), DbError> {
        let changed = self.lock()?.execute(
            "UPDATE queue_jobs SET status = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, status, utc_timestamp(unix_now())],
        )?;
        if changed == 0 {
            return Err(DbError::Missing);
        }
        Ok(())
    }
}

fn image_paths_of(
    connection: &rusqlite::Connection,
    item_id: &str,
) -> Result<Vec<String>, DbError> {
    let mut statement = connection.prepare(
        "SELECT path FROM queue_outputs WHERE item_id = ?1 AND kind = 'image' ORDER BY position, id",
    )?;
    let rows = statement.query_map([item_id], |row| row.get(0))?;
    rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
}

#[cfg(test)]
mod tests {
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
}
