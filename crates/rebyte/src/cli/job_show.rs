//! `rebyte jobs show <id>`: a job's parameters, its progress from the calls it made, and what
//! each of its workers is on (live, from a running daemon).

use std::collections::BTreeMap;

use rebyte_core::daemon_ipc::{ClientMsg, LiveAgent, ServerMsg, client};
use rebyte_core::job_context::emit_stdout;
use rebyte_core::{db_access as store, workspace as paths};
use rebyte_storage::{CallFilter, Database};
use serde_json::{Value, json};

use crate::Error;

/// Calls a job made, summed.
#[derive(Default)]
struct Progress {
    calls: usize,
    accepted: usize,
    functions: usize,
    output_tokens: i64,
    outcomes: BTreeMap<String, usize>,
}

fn progress(db: &Database, id: i64) -> Result<Progress, Error> {
    let calls = db.calls().list_filtered(&CallFilter {
        job_id: Some(id),
        ..CallFilter::default()
    })?;
    let mut sum = Progress {
        calls: calls.len(),
        ..Progress::default()
    };
    let mut functions = std::collections::BTreeSet::new();
    for call in &calls {
        sum.accepted += usize::from(call.accepted == Some(true));
        sum.output_tokens += call.output_tokens.unwrap_or(0);
        *sum.outcomes.entry(call.outcome.clone()).or_default() += 1;
        functions.extend(call.address);
    }
    sum.functions = functions.len();
    Ok(sum)
}

/// Live workers of job `id` from one status event of a running daemon (`None`: no daemon).
fn live_workers(id: i64) -> Result<Option<Vec<LiveAgent>>, Error> {
    let root = paths::root()?;
    let worktree = store::worktree_for(&root);
    let agents = client::block_on_client(async move {
        let Some(mut conn) = client::connect_existing(&root, &worktree).await? else {
            return Ok(None);
        };
        conn.writer
            .write_msg(&ClientMsg::Subscribe { worktree: None })
            .await?;
        loop {
            match conn.reader.read_msg::<ServerMsg>().await? {
                Some(ServerMsg::StatusEvent { agents, .. }) => return Ok(Some(agents)),
                Some(_) => {}
                None => return Ok(None),
            }
        }
    })?;
    Ok(agents.map(|agents| {
        agents
            .into_iter()
            .filter(|agent| agent.job_id == Some(id))
            .collect()
    }))
}

/// Prints job `id`.
pub(super) fn run(id: i64, as_json: bool) -> Result<i32, Error> {
    let root = paths::root()?;
    let db_path = store::db_path_for(&root);
    let db = Database::open_ro(&db_path)?;
    let Some(job) = db.jobs().get(id)? else {
        emit_stdout(format!("no job #{id}"));
        return Ok(1);
    };
    let params: Value = serde_json::from_str(&job.params_json).unwrap_or(Value::Null);
    let done = progress(&db, id)?;
    drop(db);
    let workers = live_workers(id)?;
    let worker_limit = params.get("jobs").and_then(Value::as_u64);
    let now = store::unix_now();
    if as_json {
        let out = json!({
            "id": job.id,
            "worktree": job.worktree,
            "kind": job.kind,
            "state": job.state.as_str(),
            "params": params,
            "workers": worker_limit,
            "progress": {
                "calls": done.calls,
                "accepted": done.accepted,
                "functions": done.functions,
                "output_tokens": done.output_tokens,
                "outcomes": done.outcomes,
            },
            "live": workers.as_ref().map(|agents| agents.iter().map(|agent| json!({
                "unit": format!("{}/{}", agent.area, agent.stem),
                "address": format!("{:#x}", agent.addr),
                "stage": agent.stage,
                "try": agent.try_no,
                "seconds": now - agent.since_unix,
            })).collect::<Vec<_>>()),
        });
        emit_stdout(serde_json::to_string_pretty(&out).unwrap_or_default());
        return Ok(0);
    }
    emit_stdout(format!(
        "job #{} {} {} (worktree {})",
        job.id,
        job.kind,
        job.state.as_str(),
        job.worktree
    ));
    let detail = if job.error_text.is_empty() {
        &job.summary
    } else {
        &job.error_text
    };
    if !detail.is_empty() {
        emit_stdout(format!("  last: {detail}"));
    }
    emit_stdout(format!(
        "parameters:\n{}",
        serde_json::to_string_pretty(&params).unwrap_or_default()
    ));
    let outcomes: Vec<String> = done
        .outcomes
        .iter()
        .map(|(outcome, count)| format!("{count} {outcome}"))
        .collect();
    emit_stdout(format!(
        "progress: {} call(s) on {} function(s), {} accepted, {} output tokens{}",
        done.calls,
        done.functions,
        done.accepted,
        done.output_tokens,
        if outcomes.is_empty() {
            String::new()
        } else {
            format!(" ({})", outcomes.join(", "))
        }
    ));
    let limit = worker_limit.map_or_else(|| "-".to_string(), |n| n.to_string());
    match workers {
        None => emit_stdout(format!("workers: {limit} (no daemon running)")),
        Some(agents) => {
            emit_stdout(format!("workers: {limit}, {} busy", agents.len()));
            for agent in agents {
                emit_stdout(format!(
                    "  {}/{} {:#x} {} try {} ({} s)",
                    agent.area,
                    agent.stem,
                    agent.addr,
                    agent.stage,
                    agent.try_no,
                    now - agent.since_unix
                ));
            }
        }
    }
    Ok(0)
}
