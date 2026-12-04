//! Shared runtime resources: `CoreContext`, centralized `config`, cached `Workspace`,
//! `ProjectConfig`, `DbContext`, zero-alloc `job_context`, safe `process_group`,
//! `size_bands`, and `number_text`.

pub mod config;
pub mod context;
pub mod db_access;
pub mod job_context;
pub mod number_text;
pub mod process_group;
pub mod project;
pub mod size_bands;
pub mod workspace;

pub use config::{EnvConfig, WorkstationConfig, WorkstationSecrets};
pub use context::CoreContext;
pub use db_access::DbContext;
pub use project::ProjectConfig;
pub use workspace::Workspace;
