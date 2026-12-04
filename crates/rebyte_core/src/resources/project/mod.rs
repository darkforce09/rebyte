//! Typed project configuration (stored in the operation log), per-root cached loader, and
//! area/claim queries.

mod keys;
mod loader;
mod schema;

pub use keys::ConfigKey;
pub use loader::{active, clear_cache, from_db, load_for, load_for_or_default, set_thread_active};
pub use schema::{
    AreasConfig, CompilerConfig, DEFAULT_X64_IMAGE_BASE, LayerSpec, LibraryMethod, LibrarySpec,
    ProjectConfig, ProjectMeta, ReportConfig, SizeBand, SizeBandGroup, SizeBandsConfig,
    TargetConfig, area_claim_label, area_claim_owner,
};
