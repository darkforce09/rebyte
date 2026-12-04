//! Centralized process environment (`EnvConfig`), unified `.rebyte/config/config.json`
//! machine configuration (`WorkstationConfig`), the machine-local model ladders
//! (`.rebyte/config/pipeline.json`, `PipelineConfig`), secrets resolution, and one-time
//! legacy file fallback (`.workstation/rebyte/config/config.json`, `.workstation/config.json`,
//! `paths.json`, `owner.txt`, `gemini_api_key.txt`, `gemini-quota.json`).

mod env;
pub mod legacy;
mod pipeline;
mod secrets;
mod workstation;

pub use env::{EnvConfig, env};
pub use pipeline::{
    AgentStageSpec, ChecksSpec, ContextSpec, HeaderStageSpec, LadderSpec, PIPELINE_CONFIG_FILE,
    PatternStageSpec, PipelineConfig, StepSpec, load_pipeline, pipeline_config_path_for,
    save_pipeline,
};
pub use secrets::{
    gemini_api_keys, gemini_api_keys_for, gemini_api_keys_from, muse_api_key, muse_api_key_for,
};
pub use workstation::{
    ToolchainConfig, WORKSTATION_CONFIG_FILE, WorkstationConfig, WorkstationSecrets,
    effective_no_shadow_tu, effective_use_pch, effective_wine_shards, load_workstation,
    load_workstation_in, save_workstation, save_workstation_in, workstation_config_path,
    workstation_config_path_for,
};
