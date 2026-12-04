//! Serde parameter structs and defaults decoded from JSON payloads for each daemon job kind.

use std::path::PathBuf;

use serde::Deserialize;

use crate::systems::{library_match, pattern_generator};

#[derive(Deserialize)]
pub(super) struct VerifyParams {
    #[serde(default)]
    pub(super) selftest: bool,
    #[serde(default)]
    pub(super) names: Vec<String>,
    #[serde(default = "default_verify_jobs")]
    pub(super) jobs: usize,
    #[serde(default)]
    pub(super) seconds: Option<u64>,
    #[serde(default)]
    pub(super) update: bool,
    #[serde(default)]
    pub(super) reopen: Vec<u64>,
    #[serde(default)]
    pub(super) accept: Vec<u64>,
    #[serde(default)]
    pub(super) changed: bool,
    #[serde(default)]
    pub(super) non_code: bool,
    #[serde(default)]
    pub(super) float_audit: bool,
    #[serde(default)]
    pub(super) fp_precise: bool,
    #[serde(default)]
    pub(super) json: bool,
}

fn default_verify_jobs() -> usize {
    6
}

fn default_max_bytes() -> u64 {
    1000
}

#[derive(Deserialize)]
pub(super) struct LibraryParams {
    pub(super) names: Vec<String>,
    #[serde(default)]
    pub(super) msvc: bool,
    #[serde(default)]
    pub(super) libs: Vec<PathBuf>,
    #[serde(default)]
    pub(super) source_dir: Option<PathBuf>,
    #[serde(default)]
    pub(super) includes: Vec<PathBuf>,
    #[serde(default)]
    pub(super) flags: Option<String>,
    #[serde(default = "default_lib_min")]
    pub(super) min_bytes: usize,
    #[serde(default)]
    pub(super) emulate: bool,
    #[serde(default = "default_emu_secs")]
    pub(super) emulate_seconds: f64,
    #[serde(default = "default_emu_max")]
    pub(super) emulate_max_bytes: u64,
    #[serde(default)]
    pub(super) dry_run: bool,
    #[serde(default = "default_eight")]
    pub(super) jobs: usize,
}

fn default_lib_min() -> usize {
    library_match::DEFAULT_MIN_BYTES
}

fn default_emu_secs() -> f64 {
    15.0
}

fn default_emu_max() -> u64 {
    4096
}

fn default_eight() -> usize {
    8
}

#[derive(Deserialize)]
pub(super) struct GenerateParams {
    pub(super) names: Vec<String>,
    #[serde(default = "default_generate_max")]
    pub(super) max_bytes: u64,
    #[serde(default = "default_eight")]
    pub(super) jobs: usize,
    #[serde(default)]
    pub(super) dry_run: bool,
    #[serde(default)]
    pub(super) no_clones: bool,
}

fn default_generate_max() -> u64 {
    pattern_generator::DEFAULT_MAX_BYTES
}

#[derive(Deserialize)]
pub(super) struct SplitParams {
    pub(super) names: Vec<String>,
    #[serde(default)]
    pub(super) dry_run: bool,
}

#[derive(Deserialize)]
pub(super) struct WaiveParams {
    pub(super) action: String,
    #[serde(default)]
    pub(super) names: Vec<String>,
    #[serde(default)]
    pub(super) only: Vec<u64>,
    #[serde(default)]
    pub(super) unit: String,
    #[serde(default)]
    pub(super) address: u64,
    #[serde(default)]
    pub(super) reason: String,
    #[serde(default)]
    pub(super) signer: Option<String>,
    #[serde(default)]
    pub(super) instructions: Vec<u64>,
    #[serde(default)]
    pub(super) no_update: bool,
}

#[derive(Deserialize)]
pub(super) struct ClaimParams {
    pub(super) action: String,
    #[serde(default)]
    pub(super) areas: Vec<String>,
    #[serde(default)]
    pub(super) min_bytes: u64,
    #[serde(default = "default_max_bytes")]
    pub(super) max_bytes: u64,
    #[serde(default)]
    pub(super) owner: Option<String>,
    #[serde(default)]
    pub(super) status: String,
    #[serde(default)]
    pub(super) note: String,
    #[serde(default)]
    pub(super) force: bool,
}

#[derive(Deserialize)]
pub(super) struct EmbedBackfillParams {
    #[serde(default)]
    pub(super) model: Option<String>,
    #[serde(default)]
    pub(super) dim: Option<usize>,
    #[serde(default)]
    pub(super) limit: Option<usize>,
    #[serde(default)]
    pub(super) dry_run: bool,
}

#[derive(Deserialize)]
pub(super) struct WorktreeRemoveParams {
    pub(super) target_worktree: String,
}
