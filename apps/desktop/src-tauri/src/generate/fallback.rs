//! Depois de um SIGSEGV no HIP a VRAM fica presa e o Vulkan quebra na geração seguinte.
//!
//! O worker e o `sd-cli` entram em grupos próprios. No crash o grupo recebe
//! `SIGKILL` (netos HIP inclusos) e só então esta espera consulta o sysfs.

use std::path::Path;
use std::time::{Duration, Instant};

use crate::probe::SdBinaries;

const VRAM_WAIT: Duration = Duration::from_secs(20);
const VRAM_POLL: Duration = Duration::from_millis(250);

#[must_use]
pub(super) fn is_native_crash(error: &str) -> bool {
    error.contains("sinal: 11")
        || error.contains("sinal: 6")
        || error.contains("SIGSEGV")
        || error.contains("SIGABRT")
}

#[must_use]
pub(super) fn retry_backend(current: &str, bins: &SdBinaries) -> Option<&'static str> {
    if current == "vulkan" || bins.vulkan.is_none() {
        return None;
    }
    matches!(current, "rocm" | "cuda").then_some("vulkan")
}

/// Espera o `amdgpu` devolver a memória depois do processo HIP morrer.
pub(super) fn wait_vram_release() {
    let root = Path::new("/sys/class/drm");
    let Some((used, total)) = voxel_hardware::vram_bytes(root) else {
        return;
    };
    if total == 0 {
        return;
    }
    let target = (total / 4).max(512 * 1024 * 1024);
    if used <= target {
        return;
    }
    let deadline = Instant::now() + VRAM_WAIT;
    while Instant::now() < deadline {
        std::thread::sleep(VRAM_POLL);
        let Some((now, _)) = voxel_hardware::vram_bytes(root) else {
            return;
        };
        if now <= target {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconhece_o_segfault_do_sd_cli() {
        assert!(is_native_crash("sd-cli falhou\nsinal: 11 (SIGSEGV)\n"));
        assert!(is_native_crash("sinal: 6 (SIGABRT)"));
        assert!(!is_native_crash("modelo ausente"));
    }

    #[test]
    fn o_rocm_repete_no_vulkan_quando_o_binario_existe() {
        let mut bins = SdBinaries::default();
        assert_eq!(retry_backend("rocm", &bins), None);
        bins.vulkan = Some("/tmp/sd-cli".into());
        assert_eq!(retry_backend("rocm", &bins), Some("vulkan"));
        assert_eq!(retry_backend("cuda", &bins), Some("vulkan"));
        assert_eq!(retry_backend("vulkan", &bins), None);
        assert_eq!(retry_backend("cpu", &bins), None);
    }
}
