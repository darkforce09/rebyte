//! `rebyte graph ready | levels`: inspect global call-graph readiness, Tarjan SCC cycles,
//! difficulty scores, and topological levels backed by ephemeral `cache.work_queue`.

use clap::Subcommand;
use serde::Serialize;

use crate::Error;
use crate::systems::call_graph;

#[derive(Subcommand)]
pub(crate) enum GraphAction {
    /// List top globally ready (`unfinished_deps == 0`) functions ordered by priority rank.
    Ready {
        /// Maximum number of functions to print (default: 40).
        #[arg(long, default_value_t = 40)]
        limit: usize,
        /// Restrict to one engine area.
        #[arg(long)]
        area: Option<String>,
        /// Minimum function byte size (inclusive).
        #[arg(long)]
        min_bytes: Option<u64>,
        /// Maximum function byte size (exclusive).
        #[arg(long)]
        max_bytes: Option<u64>,
        /// Output machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Show function counts, readiness, SCC cycles, and mean difficulty per call-graph level.
    Levels {
        /// Output machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// List `review`/`parked` functions flagged for retry after a checker or generator digest bump.
    Requeue {
        /// Filter by bump kind: `checker`, `generator`, or omit for both.
        #[arg(long, value_parser = ["checker", "generator"])]
        kind: Option<String>,
        /// Restrict to one engine area.
        #[arg(long)]
        area: Option<String>,
        /// Maximum number of functions to print (default: 40).
        #[arg(long, default_value_t = 40)]
        limit: usize,
        /// Output machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Serialize)]
struct RequeueJson<'a> {
    address: String,
    area: &'a str,
    stem: &'a str,
    bytes: u64,
    state: &'a str,
    requeue_reason: &'a str,
    priority_rank: f64,
}

#[derive(Serialize)]
struct ReadyJson<'a> {
    address: String,
    area: &'a str,
    stem: &'a str,
    bytes: u64,
    state: &'a str,
    scc_id: u32,
    scc_size: u32,
    graph_level: u32,
    unblocks: u32,
    difficulty: f64,
    priority_rank: f64,
    park_reason: &'a str,
}

#[derive(Serialize)]
struct LevelJson {
    graph_level: u32,
    total: u64,
    ready: u64,
    blocked: u64,
    scc_cycle_members: u64,
    avg_difficulty: f64,
}

pub(super) fn run(action: GraphAction) -> Result<i32, Error> {
    match action {
        GraphAction::Ready {
            limit,
            area,
            min_bytes,
            max_bytes,
            json,
        } => {
            let rows = call_graph::ready_rows(limit, area.as_deref(), min_bytes, max_bytes)?;
            if json {
                let payload: Vec<ReadyJson<'_>> = rows
                    .iter()
                    .map(|r| ReadyJson {
                        address: format!("{:#x}", r.address),
                        area: &r.area,
                        stem: &r.stem,
                        bytes: r.bytes,
                        state: &r.state,
                        scc_id: r.scc_id,
                        scc_size: r.scc_size,
                        graph_level: r.graph_level,
                        unblocks: r.unblocks_count,
                        difficulty: (r.difficulty * 10.0).round() / 10.0,
                        priority_rank: (r.priority_rank * 10.0).round() / 10.0,
                        park_reason: &r.park_reason,
                    })
                    .collect();
                rebyte_core::job_context::emit_stdout(serde_json::to_string_pretty(&payload)?);
            } else if rows.is_empty() {
                rebyte_core::job_context::emit_stdout("no ready functions match the filter");
            } else {
                rebyte_core::job_context::emit_stdout(format!(
                    "{:<12} {:<16} {:<28} {:>6} {:>4} {:>5} {:>6} {:>7} {}",
                    "address", "area", "unit", "bytes", "scc", "unblk", "diff", "prio", "note"
                ));
                for r in rows {
                    let scc_col = if r.scc_size > 1 {
                        format!("c{}", r.scc_size)
                    } else {
                        "1".to_string()
                    };
                    rebyte_core::job_context::emit_stdout(format!(
                        "{:#010x}  {:<16} {:<28} {:>6} {:>4} {:>5} {:>6.1} {:>7.1} {}",
                        r.address,
                        truncate(&r.area, 16),
                        truncate(&r.stem, 28),
                        r.bytes,
                        scc_col,
                        r.unblocks_count,
                        r.difficulty,
                        r.priority_rank,
                        r.park_reason
                    ));
                }
            }
            Ok(0)
        }
        GraphAction::Levels { json } => {
            let levels = call_graph::level_summaries()?;
            if json {
                let payload: Vec<LevelJson> = levels
                    .into_iter()
                    .map(|l| LevelJson {
                        graph_level: l.graph_level,
                        total: l.total,
                        ready: l.ready,
                        blocked: l.blocked,
                        scc_cycle_members: l.scc_cycle_members,
                        avg_difficulty: (l.avg_difficulty * 10.0).round() / 10.0,
                    })
                    .collect();
                rebyte_core::job_context::emit_stdout(serde_json::to_string_pretty(&payload)?);
            } else {
                let total_all: u64 = levels.iter().map(|l| l.total).sum();
                let ready_all: u64 = levels.iter().map(|l| l.ready).sum();
                let scc_all: u64 = levels.iter().map(|l| l.scc_cycle_members).sum();
                rebyte_core::job_context::emit_stdout(format!(
                    "{:>5} {:>8} {:>8} {:>8} {:>8} {:>9}",
                    "level", "total", "ready", "blocked", "in_scc", "avg_diff"
                ));
                for l in &levels {
                    rebyte_core::job_context::emit_stdout(format!(
                        "{:>5} {:>8} {:>8} {:>8} {:>8} {:>9.1}",
                        l.graph_level,
                        l.total,
                        l.ready,
                        l.blocked,
                        l.scc_cycle_members,
                        l.avg_difficulty
                    ));
                }
                rebyte_core::job_context::emit_stdout(format!(
                    "total: {total_all} unfinished, {ready_all} ready now, {scc_all} in multi-node SCCs across {} levels",
                    levels.len()
                ));
            }
            Ok(0)
        }
        GraphAction::Requeue {
            kind,
            area,
            limit,
            json,
        } => {
            let rows = call_graph::requeued_rows(kind.as_deref(), area.as_deref(), limit)?;
            if json {
                let payload: Vec<RequeueJson<'_>> = rows
                    .iter()
                    .map(|r| RequeueJson {
                        address: format!("{:#x}", r.address),
                        area: &r.area,
                        stem: &r.stem,
                        bytes: r.bytes,
                        state: &r.state,
                        requeue_reason: &r.requeue_reason,
                        priority_rank: (r.priority_rank * 10.0).round() / 10.0,
                    })
                    .collect();
                rebyte_core::job_context::emit_stdout(serde_json::to_string_pretty(&payload)?);
            } else if rows.is_empty() {
                rebyte_core::job_context::emit_stdout(
                    "no functions requeued by checker/generator digest bumps",
                );
            } else {
                rebyte_core::job_context::emit_stdout(format!(
                    "{:<12} {:<16} {:<28} {:>6} {:<8} {:>7} {}",
                    "address", "area", "unit", "bytes", "state", "prio", "reason"
                ));
                for r in rows {
                    rebyte_core::job_context::emit_stdout(format!(
                        "{:#010x}  {:<16} {:<28} {:>6} {:<8} {:>7.1} {}",
                        r.address,
                        truncate(&r.area, 16),
                        truncate(&r.stem, 28),
                        r.bytes,
                        r.state,
                        r.priority_rank,
                        r.requeue_reason
                    ));
                }
            }
            Ok(0)
        }
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max.saturating_sub(1)).collect();
        format!("{cut}~")
    }
}
