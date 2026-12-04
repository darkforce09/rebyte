//! Retired semantic embedding backfill (`rebyte embed backfill`) — no-op stub.
//!
//! Mandatory Gemini semantic embeddings have been retired in favor of the local zero-API
//! instruction 3-gram index (`insn_ngram_index`).

use std::path::Path;

use super::structural_features::{EMBEDDING_DIM, EMBEDDING_MODELS};

/// Options for `rebyte embed backfill`.
#[derive(Debug, Clone, Default)]
pub struct BackfillOptions {
    pub model: Option<String>,
    pub dim: Option<usize>,
    pub limit: Option<usize>,
    pub dry_run: bool,
}

/// Summary report returned by [`run_backfill`].
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct BackfillReport {
    pub model: String,
    pub dim: usize,
    pub total_eligible: usize,
    pub already_cached: usize,
    pub embedded_now: usize,
    pub skipped_no_pseudo: usize,
    pub failed: usize,
}

/// Disabled no-op entrypoint retained for CLI/daemon compatibility.
pub fn run_backfill(
    _root: &Path,
    _db_path: &Path,
    opts: &BackfillOptions,
) -> Result<BackfillReport, crate::Error> {
    let report = BackfillReport {
        model: opts
            .model
            .clone()
            .unwrap_or_else(|| EMBEDDING_MODELS[0].to_string()),
        dim: opts.dim.unwrap_or(EMBEDDING_DIM),
        ..BackfillReport::default()
    };
    rebyte_core::job_context::emit_stdout(
        "embed backfill is disabled: mandatory semantic embeddings have been retired in favor of the local zero-API instruction n-gram index",
    );
    Ok(report)
}
