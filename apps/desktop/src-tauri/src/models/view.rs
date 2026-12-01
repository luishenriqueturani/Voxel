use serde::Serialize;
use voxel_models::Reason;

/// Motivo traduzível do selo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedReason {
    pub code: &'static str,
    pub required_bytes: Option<u64>,
    pub available_bytes: Option<u64>,
    pub proven_bytes: Option<u64>,
}

pub fn view_reason(reason: Reason) -> ListedReason {
    let (code, required_bytes, available_bytes, proven_bytes) = match reason {
        Reason::RequiresCuda => ("requires_cuda", None, None, None),
        Reason::RequiresMlx => ("requires_mlx", None, None, None),
        Reason::RequiresNvfp4 => ("requires_nvfp4", None, None, None),
        Reason::UnsupportedQuant => ("unsupported_quant", None, None, None),
        Reason::NeedsVram {
            required_bytes,
            available_bytes,
        } => (
            "needs_vram",
            Some(required_bytes),
            Some(available_bytes),
            None,
        ),
        Reason::NeedsRam {
            required_bytes,
            available_bytes,
        } => (
            "needs_ram",
            Some(required_bytes),
            Some(available_bytes),
            None,
        ),
        Reason::OffloadRam => ("offload_ram", None, None, None),
        Reason::CpuSlow => ("cpu_slow", None, None, None),
        Reason::ExperimentalAttention => ("experimental_attention", None, None, None),
        Reason::UnprovenVram {
            proven_bytes,
            available_bytes,
        } => (
            "unproven_vram",
            None,
            Some(available_bytes),
            Some(proven_bytes),
        ),
    };
    ListedReason {
        code,
        required_bytes,
        available_bytes,
        proven_bytes,
    }
}
