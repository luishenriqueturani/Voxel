//! Catálogo versionado, download retomável e selo de compatibilidade.

mod base;
mod catalog;
mod companions;
mod download;
mod family;
mod format;
mod hub;
mod import;
mod package;
mod seal;

pub use base::{lora_family, model_family};
pub use catalog::{BackendId, BackendNeed, Catalog, Kind, Model, ModelError, Sidecar, Source};
pub use download::{DownloadJob, Transfer, fetch, prepare_download, prepare_sidecar};
pub use family::{
    ImageFamily, clamp_cfg, family_from_arch, family_from_hint, family_of, missing_parts,
};
pub use format::{label as weight_label, seal_of};
pub use hub::{HubFile, HubKind, disk_name, find_file, hub_job, search, search_with};
pub use import::{WeightInfo, estimate_by_size, inspect_file};
pub use package::{HubPackage, HubPart, group_packages, packages_within};
pub use seal::{Compatibility, GpuVendor, MachineFacts, Reason, compatibility};
