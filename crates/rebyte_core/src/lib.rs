#![forbid(unsafe_code)]
//! Shared ECS resources, typed domain models, local daemon IPC, and read-only UI data index.

pub mod daemon_ipc;
pub mod domain;
pub mod error;
pub mod resources;
pub mod ui_data;

#[cfg(test)]
mod tests;

pub use domain::{source_sections, units};
pub use error::{Error, Result};
pub use rebyte_storage::{CallStage, FunctionState};
pub use resources::{
    CoreContext, DbContext, EnvConfig, ProjectConfig, Workspace, WorkstationConfig,
    WorkstationSecrets, config, db_access, job_context, number_text, process_group, project,
    size_bands, workspace,
};
