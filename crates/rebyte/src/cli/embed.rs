//! `rebyte embed backfill`: full-corpus semantic embedding backfill command.

use super::arguments::EmbedAction;
use super::submit_job;
use crate::Error;
use crate::engines::llm::example_retrieval::{self as embeddings, BackfillOptions};
use rebyte_core::{db_access as store, workspace as paths};

pub(super) fn run(action: EmbedAction, detach: bool) -> Result<i32, Error> {
    let root = paths::root()?;
    match action {
        EmbedAction::Backfill {
            model,
            dim,
            limit,
            dry_run,
        } => {
            if !store::is_standalone() {
                return submit_job::submit_client_job(
                    "embed_backfill",
                    serde_json::json!({
                        "model": model,
                        "dim": dim,
                        "limit": limit,
                        "dry_run": dry_run,
                    }),
                    detach,
                );
            }
            let db_path = store::db_path_for(&root);
            let report = embeddings::run_backfill(
                &root,
                &db_path,
                &BackfillOptions {
                    model,
                    dim,
                    limit,
                    dry_run,
                },
            )?;
            Ok(i32::from(report.failed > 0))
        }
    }
}
