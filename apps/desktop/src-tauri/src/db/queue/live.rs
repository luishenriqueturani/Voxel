//! Progresso gravado enquanto o lote ainda está no worker.

use rusqlite::params;
use voxel_queue::Action;

use super::new_id;
use super::types::QueueOutput;
use crate::db::{Database, DbError};

impl Database {
    /// O item passa a "imagens" ou "malha" antes do lote terminar.
    ///
    /// # Errors
    ///
    /// Falha se o banco recusar a escrita.
    pub fn mark_queue_item_busy(&self, item_id: &str, action: Action) -> Result<(), DbError> {
        let status = match action {
            Action::Images => "images",
            Action::Mesh => "mesh",
        };
        self.lock()?.execute(
            "UPDATE queue_items SET status = ?2
             WHERE id = ?1 AND status IN ('pending', 'images', 'mesh')",
            params![item_id, status],
        )?;
        Ok(())
    }

    /// Volta o item para pendente se a pausa chegou antes de qualquer saída.
    ///
    /// # Errors
    ///
    /// Falha se o banco recusar a escrita.
    pub fn release_unstarted_item(&self, item_id: &str) -> Result<(), DbError> {
        self.lock()?.execute(
            "UPDATE queue_items SET status = 'pending'
             WHERE id = ?1 AND images = 0 AND meshes = 0 AND status IN ('images', 'mesh')",
            params![item_id],
        )?;
        Ok(())
    }

    /// Grava uma imagem pronta e quantas do lote já saíram.
    ///
    /// # Errors
    ///
    /// Falha se o banco recusar a escrita.
    pub fn note_queue_image(
        &self,
        item_id: &str,
        output: &QueueOutput,
        done: u32,
    ) -> Result<(), DbError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO queue_outputs (id, item_id, kind, path, seed, position)
             VALUES (?1, ?2, 'image', ?3, ?4, ?5)",
            params![
                new_id(),
                item_id,
                output.path,
                output.seed,
                i64::from(done.saturating_sub(1))
            ],
        )?;
        connection.execute(
            "UPDATE queue_items SET status = 'images', images = ?2
             WHERE id = ?1 AND status IN ('pending', 'images')",
            params![item_id, i64::from(done)],
        )?;
        Ok(())
    }
}
