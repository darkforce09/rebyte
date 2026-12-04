//! `rebyte jobs`, `rebyte stop`, `rebyte pause`, `rebyte resume`, `rebyte pools`, and
//! `rebyte worktree <list|remove>`.

use rebyte_core::daemon_ipc::{ControlAction, ControlScope, ControlSpeed, client};
use rebyte_core::job_context::emit_stdout;
use rebyte_core::{db_access as store, workspace as paths};
use rebyte_storage::{Database, JobState};

use super::arguments::{PoolsAction, WorktreeAction};
use super::submit_job;
use crate::Error;

/// Lists persistent jobs from `rebyte.db` read-only (never auto-starts `rebyte daemon`).
pub(super) fn run_jobs(
    explicit_worktree: Option<&str>,
    state_filter: Option<&str>,
    json: bool,
) -> Result<i32, Error> {
    let root = paths::root()?;
    let db_path = store::db_path_for(&root);
    let parsed_state = match state_filter {
        Some(raw) => Some(JobState::parse(raw)?),
        None => None,
    };
    let rows = if db_path.is_file() {
        let db = Database::open_ro(&db_path)?;
        db.jobs().list(explicit_worktree, parsed_state)?
    } else {
        Vec::new()
    };

    if json {
        let items: Vec<_> = rows
            .iter()
            .map(|j| {
                serde_json::json!({
                    "id": j.id,
                    "worktree": j.worktree,
                    "kind": j.kind,
                    "state": j.state.as_str(),
                    "created_at": j.created_at,
                    "started_at": j.started_at,
                    "finished_at": j.finished_at,
                    "exit_code": j.exit_code,
                    "summary": j.summary,
                    "error_text": j.error_text,
                })
            })
            .collect();
        emit_stdout(serde_json::to_string_pretty(&items).unwrap_or_default());
        return Ok(0);
    }

    if rows.is_empty() {
        emit_stdout("no jobs recorded");
        return Ok(0);
    }
    for j in &rows {
        let detail = if !j.error_text.is_empty() {
            &j.error_text
        } else {
            &j.summary
        };
        emit_stdout(format!(
            "#{:<5} {:16} {:15} {:10} {}",
            j.id,
            j.worktree,
            j.kind,
            j.state.as_str(),
            detail
        ));
    }
    Ok(0)
}

/// Sends a 3-scope (`--job`, `--worktree`, `--all`) x 2-speed (default graceful, or `--now`) control.
pub(super) fn run_control(
    action: ControlAction,
    job: Option<i64>,
    explicit_worktree: Option<&str>,
    all: bool,
    now: bool,
) -> Result<i32, Error> {
    if job.is_some() && explicit_worktree.is_some() {
        return Err(Error::Service(
            "cannot combine `--job` with `--worktree`".to_string(),
        ));
    }
    if all && explicit_worktree.is_some() {
        return Err(Error::Service(
            "cannot combine `--all` with `--worktree`".to_string(),
        ));
    }
    let root = paths::root()?;
    let active_wt = store::worktree_for(&root);
    let scope = if let Some(id) = job {
        ControlScope::Job { id }
    } else if all {
        ControlScope::All
    } else {
        ControlScope::Worktree {
            worktree: active_wt.clone(),
        }
    };
    let speed = if now {
        ControlSpeed::Now
    } else {
        ControlSpeed::Graceful
    };
    let affected = client::block_on_client(async move {
        client::send_control(&root, &active_wt, action, scope, speed).await
    })?;

    let verb = match action {
        ControlAction::Cancel => "cancelled",
        ControlAction::Pause => "paused",
        ControlAction::Resume => "resumed",
    };
    if affected.is_empty() {
        emit_stdout(format!("no matching jobs to {verb}"));
    } else {
        let ids: Vec<String> = affected.iter().map(|id| format!("#{id}")).collect();
        emit_stdout(format!(
            "{verb} {} job(s): {}",
            affected.len(),
            ids.join(", ")
        ));
    }
    Ok(0)
}

/// Resumes paused job `id` with a new worker count and/or ladder.
pub(super) fn run_resume_job(
    id: i64,
    jobs: Option<usize>,
    ladder: Option<String>,
) -> Result<i32, Error> {
    let root = paths::root()?;
    let worktree = store::worktree_for(&root);
    let mut changes = Vec::new();
    if let Some(jobs) = jobs {
        changes.push(format!("jobs={jobs}"));
    }
    if let Some(ladder) = &ladder {
        changes.push(format!("ladder={ladder}"));
    }
    let affected = client::block_on_client(async move {
        client::resume_job(&root, &worktree, id, jobs, ladder).await
    })?;
    if affected.is_empty() {
        emit_stdout(format!("job #{id} did not resume"));
        return Ok(1);
    }
    emit_stdout(format!("resumed job #{id} with {}", changes.join(", ")));
    Ok(0)
}

/// Implements `rebyte pools [list | clear <group>]` against the running daemon.
pub(super) fn run_pools(action: PoolsAction) -> Result<i32, Error> {
    let root = paths::root()?;
    let worktree = store::worktree_for(&root);
    let clear = match &action {
        PoolsAction::List => None,
        PoolsAction::Clear { group } => Some(group.clone()),
    };
    let asked = clear.clone();
    let reply =
        client::block_on_client(async move { client::pools(&root, &worktree, clear).await })?;
    let Some((paused, cleared)) = reply else {
        emit_stdout("no daemon is running, so no quota group is paused");
        return Ok(0);
    };
    if let Some(group) = asked {
        emit_stdout(if cleared {
            format!("cleared quota group `{group}`")
        } else {
            format!("quota group `{group}` was neither paused nor failing")
        });
    }
    if paused.is_empty() {
        emit_stdout("no quota group is paused");
    }
    for pool in &paused {
        emit_stdout(format!("  {:16} {}", pool.pool, pool.reason));
    }
    Ok(0)
}

/// Implements `rebyte worktree list [--json]` and `rebyte worktree remove <NAME>`.
pub(super) fn run_worktree(action: WorktreeAction, detach: bool) -> Result<i32, Error> {
    let root = paths::root()?;
    match action {
        WorktreeAction::List { json } => {
            let (db, _) = store::open_ro_fresh(&root)?;
            let rows = db.worktrees().list()?;
            if json {
                emit_stdout(serde_json::to_string_pretty(&rows).unwrap_or_default());
                return Ok(0);
            }
            if rows.is_empty() {
                emit_stdout("no worktrees registered");
                return Ok(0);
            }
            for w in &rows {
                emit_stdout(format!("  {:16} {}", w.worktree, w.checkout_path));
            }
            Ok(0)
        }
        WorktreeAction::Remove { name } => {
            if name == "main" {
                return Err(Error::Service(
                    "cannot remove the `main` worktree session".to_string(),
                ));
            }
            if store::is_standalone() {
                let target = name.clone();
                store::write_db(&root, move |db, _| db.worktrees().remove(&target))?;
                emit_stdout(format!(
                    "removed branch-scoped state for worktree `{name}` (jobs and calls preserved)"
                ));
                return Ok(0);
            }
            submit_job::submit_client_job(
                "worktree_remove",
                serde_json::json!({ "target_worktree": name }),
                detach,
            )
        }
    }
}
