//! Maps stored daemon job kinds and JSON parameters to their in-process command runners.

mod param_change;
mod params;
mod test_hold;

use std::path::Path;

use rebyte_core::{db_access as store, job_context as runtime, workspace as paths};
use serde_json::Value;

use crate::Error;
use crate::engines::llm::example_retrieval as embeddings;
use crate::systems::claims::{self, ClaimOptions};
use crate::systems::verify::{command as verify, selftest, waiver};
use crate::systems::{
    agent_session, band_sweep, library_match, model_loop, pattern_generator, row_split,
};
pub use param_change::changed_params;
use params::{
    ClaimParams, EmbedBackfillParams, GenerateParams, LibraryParams, SplitParams, VerifyParams,
    WaiveParams, WorktreeRemoveParams,
};
use test_hold::run_test_hold;

/// Outcome returned from executing a single job body inside the daemon.
#[derive(Debug, Clone)]
pub struct ExecOutcome {
    pub exit_code: i32,
    pub summary: String,
    pub error_text: String,
}

impl ExecOutcome {
    /// Constructs a successful or exit-code-bearing job outcome with a human-readable summary.
    pub fn ok(exit_code: i32, summary: impl Into<String>) -> Self {
        Self {
            exit_code,
            summary: summary.into(),
            error_text: String::new(),
        }
    }

    /// Constructs a failed job outcome with an error message.
    pub fn err(exit_code: i32, message: impl Into<String>) -> Self {
        Self {
            exit_code,
            summary: String::new(),
            error_text: message.into(),
        }
    }
}

/// Returns `true` if `kind` + `params` is strictly read-only and safe to run immediately
/// without serializing behind a heavy mutating job on the same worktree.
pub fn is_fast_or_readonly_kind(kind: &str, params: &Value) -> bool {
    match kind {
        "verify" => params
            .get("selftest")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        "claim" => matches!(
            params.get("action").and_then(Value::as_str),
            Some("list" | "free")
        ),
        _ => false,
    }
}

/// Dispatches one persistent job inside the active `job_context::with_job` scope.
pub fn execute_job(
    worktree: &str,
    checkout_root: &Path,
    kind: &str,
    params: &Value,
) -> ExecOutcome {
    match execute_inner(worktree, checkout_root, kind, params) {
        Ok(outcome) => outcome,
        Err(err) => ExecOutcome::err(1, err.to_string()),
    }
}

fn execute_inner(
    worktree: &str,
    checkout_root: &Path,
    kind: &str,
    params: &Value,
) -> Result<ExecOutcome, Error> {
    match kind {
        "verify" => {
            let p: VerifyParams = serde_json::from_value(params.clone())?;
            let code = if p.selftest {
                selftest::run()?
            } else {
                verify::run(
                    &p.names,
                    &verify::VerifyOptions {
                        jobs: p.jobs,
                        seconds: p.seconds,
                        update: p.update,
                        reopen: p.reopen,
                        accept: p.accept,
                        changed: p.changed,
                        non_code: p.non_code,
                        float_audit: p.float_audit,
                        fp_precise: p.fp_precise,
                        json: p.json,
                    },
                )?
            };
            Ok(ExecOutcome::ok(code, format!("verify exited {code}")))
        }
        "run" => {
            let args: model_loop::RunArgs = serde_json::from_value(params.clone())?;
            let code = model_loop::run(&args.options()?)?;
            Ok(ExecOutcome::ok(code, format!("run exited {code}")))
        }
        "agent" => {
            let args: agent_session::AgentArgs = serde_json::from_value(params.clone())?;
            let code = agent_session::run_agent_batch(&args.options()?)?;
            Ok(ExecOutcome::ok(code, format!("agent exited {code}")))
        }
        "sweep" => {
            let args: band_sweep::SweepArgs = serde_json::from_value(params.clone())?;
            let code = band_sweep::run(&args.options()?)?;
            Ok(ExecOutcome::ok(code, format!("sweep exited {code}")))
        }
        "library" => {
            let p: LibraryParams = serde_json::from_value(params.clone())?;
            library_match::run_match(
                &p.names,
                &library_match::MatchOptions {
                    msvc_archive: p.msvc,
                    libs: p.libs,
                    vendor_source: p.source_dir,
                    includes: p.includes,
                    flags: p.flags,
                    min_bytes: p.min_bytes,
                    emulate: p.emulate,
                    emulate_seconds: p.emulate_seconds,
                    emulate_max_bytes: p.emulate_max_bytes,
                    dry_run: p.dry_run,
                    jobs: p.jobs,
                },
            )?;
            Ok(ExecOutcome::ok(0, "library match complete"))
        }
        "generate" => {
            let p: GenerateParams = serde_json::from_value(params.clone())?;
            pattern_generator::run_gen(
                &p.names,
                &pattern_generator::GenOptions {
                    max_bytes: p.max_bytes,
                    jobs: p.jobs,
                    dry_run: p.dry_run,
                    no_clones: p.no_clones,
                },
            )?;
            Ok(ExecOutcome::ok(0, "generate complete"))
        }
        "split" => {
            let p: SplitParams = serde_json::from_value(params.clone())?;
            let code = row_split::split_cmd(&p.names, p.dry_run)?;
            Ok(ExecOutcome::ok(code, format!("split exited {code}")))
        }
        "waive" => {
            let p: WaiveParams = serde_json::from_value(params.clone())?;
            let code = match p.action.as_str() {
                "inspect" => waiver::inspect_cmd(&p.names, &p.only)?,
                "sign" => waiver::sign_cmd(&waiver::SignOptions {
                    name: &p.unit,
                    address: p.address,
                    reason: &p.reason,
                    signer: p.signer.as_deref(),
                    instructions: &p.instructions,
                    no_update: p.no_update,
                })?,
                "revoke" => waiver::revoke_cmd(&p.unit, p.address)?,
                other => return Err(Error::Service(format!("unknown waive action `{other}`"))),
            };
            Ok(ExecOutcome::ok(
                code,
                format!("waive {} exited {code}", p.action),
            ))
        }
        "claim" => {
            let p: ClaimParams = serde_json::from_value(params.clone())?;
            let code = claims::run(&ClaimOptions {
                action: p.action.clone(),
                areas: p.areas,
                min_bytes: p.min_bytes,
                max_bytes: p.max_bytes,
                target_functions: None,
                json: false,
                owner: p.owner,
                status: p.status,
                note: p.note,
                force: p.force,
            })?;
            Ok(ExecOutcome::ok(
                code,
                format!("claim {} exited {code}", p.action),
            ))
        }
        "cache_refresh" => {
            let wt = worktree.to_string();
            let root = checkout_root.to_path_buf();
            let (branch, git_head) = crate::daemon::jobs::read_git_head_summary(checkout_root);
            let summary = store::write_db(checkout_root, move |db, _| {
                let now = store::unix_now();
                db.worktrees().upsert(&rebyte_storage::WorktreeRecord {
                    worktree: wt.clone(),
                    checkout_path: paths::resolve_path(&root).to_string_lossy().into_owned(),
                    branch,
                    git_head,
                    registered_at: now,
                    last_seen_at: now,
                })?;
                store::log_cache::refresh(db, &wt, &root)
            })?;
            let line = format!(
                "cache refresh ({worktree}): units_written={} units_deleted={} claims={} waivers={}",
                summary.units_written,
                summary.units_deleted,
                summary.claims_written,
                summary.waivers_written,
            );
            runtime::emit_stdout(line.clone());
            Ok(ExecOutcome::ok(0, line))
        }
        "embed_backfill" => {
            let p: EmbedBackfillParams = serde_json::from_value(params.clone())?;
            let db_path = store::db_path_for(checkout_root);
            let report = embeddings::run_backfill(
                checkout_root,
                &db_path,
                &embeddings::BackfillOptions {
                    model: p.model,
                    dim: p.dim,
                    limit: p.limit,
                    dry_run: p.dry_run,
                },
            )?;
            let code = i32::from(report.failed > 0);
            Ok(ExecOutcome::ok(
                code,
                format!(
                    "embed backfill: embedded={} failed={}",
                    report.embedded_now, report.failed
                ),
            ))
        }
        "worktree_remove" => {
            let p: WorktreeRemoveParams = serde_json::from_value(params.clone())?;
            if p.target_worktree == "main" {
                return Err(Error::Service(
                    "cannot remove the `main` worktree session".to_string(),
                ));
            }
            let target = p.target_worktree.clone();
            store::write_db(checkout_root, move |db, _| db.worktrees().remove(&target))?;
            let line = format!(
                "removed branch-scoped state for worktree `{}` (jobs and calls preserved)",
                p.target_worktree
            );
            runtime::emit_stdout(line.clone());
            Ok(ExecOutcome::ok(0, line))
        }
        "test_hold" if rebyte_core::config::env().enable_test_jobs => {
            run_test_hold(worktree, checkout_root, params)
        }
        other => Err(Error::Service(format!("unknown job kind `{other}`"))),
    }
}

#[cfg(test)]
mod tests;
