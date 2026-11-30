//! Aviso da geração: fase nomeada até o primeiro passo, depois o N de M.

use std::path::Path;

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::setup::encode_base64;

const EVENT: &str = "generation://progress";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GenerationProgress {
    pub step: i64,
    pub total: i64,
    pub preview: Option<String>,
    pub index: u32,
    pub count: u32,
    pub ready: bool,
    pub path: Option<String>,
    pub seed: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
}

pub(crate) fn keep_step(total: i64, expected: i64, has_preview: bool) -> bool {
    total == 0 || total == expected || has_preview
}

pub(crate) fn phase_of(step: i64, total: i64) -> &'static str {
    if total > 0 {
        return "sample";
    }
    match step {
        2 => "prompt",
        1 => "model",
        _ => "engine",
    }
}

pub(crate) fn emit_phase(app: &AppHandle, phase: &str, index: u32, count: u32) {
    emit(
        app,
        GenerationProgress {
            step: 0,
            total: 0,
            preview: None,
            index,
            count,
            ready: false,
            path: None,
            seed: None,
            phase: Some(phase.to_owned()),
        },
    );
}

pub(crate) fn emit_step(
    app: &AppHandle,
    step: i64,
    total: i64,
    preview: Option<String>,
    index: u32,
    count: u32,
) {
    emit(
        app,
        GenerationProgress {
            step,
            total,
            preview,
            index,
            count,
            ready: false,
            path: None,
            seed: None,
            phase: Some(phase_of(step, total).to_owned()),
        },
    );
}

pub(crate) fn emit_ready(
    app: &AppHandle,
    steps: i64,
    preview: Option<String>,
    index: u32,
    count: u32,
    path: String,
    seed: i64,
) {
    emit(
        app,
        GenerationProgress {
            step: steps,
            total: steps,
            preview,
            index,
            count,
            ready: true,
            path: Some(path),
            seed: Some(seed),
            phase: Some("sample".to_owned()),
        },
    );
}

pub(crate) fn preview_base64(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    bytes
        .starts_with(b"\x89PNG\r\n\x1a\n")
        .then(|| encode_base64(&bytes))
}

fn emit(app: &AppHandle, payload: GenerationProgress) {
    let _ = app.emit(EVENT, payload);
}

#[cfg(test)]
mod tests {
    use super::{keep_step, phase_of};

    #[test]
    fn o_total_zero_e_a_fase_antes_do_passo() {
        assert!(keep_step(0, 20, false));
        assert!(keep_step(20, 20, false));
        assert!(keep_step(15, 20, true));
        assert!(!keep_step(4, 20, false));
        assert_eq!(phase_of(0, 0), "engine");
        assert_eq!(phase_of(1, 0), "model");
        assert_eq!(phase_of(2, 0), "prompt");
        assert_eq!(phase_of(3, 20), "sample");
    }
}
