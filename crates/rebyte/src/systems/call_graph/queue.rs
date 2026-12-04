//! Builds and persists the strictly ephemeral `cache.work_queue` table from live unit states,
//! the global Ghidra call graph (`analysis.db::callees`), and precomputed complexity metrics
//! (`analysis.db::function_metrics`).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use rebyte_core::units::{self as recipe, FunctionState, UnitFile};
use rebyte_core::{db_access as store, project, workspace as paths};
use rebyte_storage::{GhidraFunctionMetrics, GraphLevelSummary, WorkQueueRow};

use super::tarjan::condense_call_graph;
use crate::engines::ghidra_data;

/// Default maximum functions leased per same-class batch to maximize KV-cache prefix reuse.
pub const DEFAULT_BATCH_SIZE: usize = 8;

/// Key in `cache.cache_meta` recording the `generator_digest` at the last pattern-generation pass.
pub use crate::systems::pattern_generator::CACHE_META_LAST_GENERATOR_DIGEST;

/// Snapshot of active and previously observed checker/generator digests used for Law-2-safe
/// auto-requeue tagging inside ephemeral `cache.work_queue`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DigestContext<'a> {
    pub current_generator: &'a str,
    pub current_checker: &'a str,
    pub last_generator: Option<&'a str>,
    pub verdict_checkers: Option<&'a HashMap<u64, String>>,
    pub call_checkers: Option<&'a HashMap<u64, String>>,
}

/// Aggregated global call-graph scheduling score for one unit `(area, stem)`.
#[derive(Debug, Clone, Copy, Default)]
pub struct UnitQueueScore {
    pub ready_count: usize,
    pub max_unblocks: u32,
    pub min_graph_level: u32,
    pub best_priority_rank: f64,
    pub avg_ready_difficulty: f64,
}

fn is_finished(state: FunctionState) -> bool {
    matches!(
        state,
        FunctionState::Identical
            | FunctionState::Equivalent
            | FunctionState::Generated
            | FunctionState::Library
    )
}

/// Pure function computing global `WorkQueueRow` entries for every unfinished function in `units`.
///
/// - `identical | equivalent | generated | library` functions are finished (omitted).
/// - `deferred_areas` are omitted.
/// - `parked` callees do NOT permanently block callers: callers stay soft-ready (`unfinished_deps`
///   excludes `parked` callees, tagged `soft-ready: parked callee` with a `-25.0` priority penalty).
/// - Mutual-recursion SCC cycles share one `scc_id` and `scc_size > 1`; internal cycle edges never
///   inflate `unfinished_deps` so leaf cycles are immediately ready together.
pub fn build_work_queue_rows(
    worktree: &str,
    units: &[UnitFile],
    callees: &HashMap<u64, BTreeSet<u64>>,
    metrics: &HashMap<u64, GhidraFunctionMetrics>,
    deferred_areas: &HashSet<String>,
) -> Vec<WorkQueueRow> {
    build_work_queue_rows_with_digests(
        worktree,
        units,
        callees,
        metrics,
        deferred_areas,
        DigestContext::default(),
    )
}

/// Like [`build_work_queue_rows`], also stamping `generator_digest`/`checker_digest` and tagging
/// `review`/`parked` rows with `requeue_reason` whenever the active checker or generator digest
/// has advanced past the digest recorded on the row's latest verdict or call.
pub fn build_work_queue_rows_with_digests(
    worktree: &str,
    units: &[UnitFile],
    callees: &HashMap<u64, BTreeSet<u64>>,
    metrics: &HashMap<u64, GhidraFunctionMetrics>,
    deferred_areas: &HashSet<String>,
    digests: DigestContext<'_>,
) -> Vec<WorkQueueRow> {
    struct Meta<'a> {
        area: &'a str,
        stem: &'a str,
        bytes: u64,
        state: FunctionState,
    }

    let mut unfinished: Vec<(u64, Meta<'_>)> = Vec::new();
    let mut active_blocking: Vec<u64> = Vec::new();
    let mut parked_set: HashSet<u64> = HashSet::new();

    for unit in units {
        if deferred_areas.contains(&unit.area) {
            continue;
        }
        for row in &unit.rows {
            if is_finished(row.state) {
                continue;
            }
            if row.state == FunctionState::Parked {
                parked_set.insert(row.address);
            } else {
                active_blocking.push(row.address);
            }
            unfinished.push((
                row.address,
                Meta {
                    area: &unit.area,
                    stem: &unit.stem,
                    bytes: row.bytes,
                    state: row.state,
                },
            ));
        }
    }

    let condensed = condense_call_graph(&active_blocking, callees);
    let next_parked_scc_base = condensed.scc_sizes.len() as u32;

    // First pass: count globally ready `open` functions per `(area, stem)` to reward dense
    // same-class batches (4-12 functions sharing a warm KV-cache prefix).
    let mut class_ready_counts: HashMap<(&str, &str), usize> = HashMap::new();
    for (addr, meta) in &unfinished {
        if meta.state == FunctionState::Open
            && condensed.unfinished_deps.get(addr).copied().unwrap_or(0) == 0
        {
            *class_ready_counts
                .entry((meta.area, meta.stem))
                .or_default() += 1;
        }
    }

    let mut out = Vec::with_capacity(unfinished.len());
    let mut parked_seq = 0u32;
    for (addr, meta) in unfinished {
        let (scc_id, scc_size, graph_level, unfinished_deps) =
            if let Some(&id) = condensed.scc_of.get(&addr) {
                let idx = id as usize;
                (
                    id,
                    condensed.scc_sizes[idx],
                    condensed.scc_level[idx],
                    condensed.unfinished_deps.get(&addr).copied().unwrap_or(0),
                )
            } else {
                // `parked` function: assign its own singleton component; measure its external open deps.
                let id = next_parked_scc_base + parked_seq;
                parked_seq += 1;
                let mut ext_deps = 0u32;
                let mut max_lvl = 0u32;
                if let Some(targets) = callees.get(&addr) {
                    for &callee in targets {
                        if callee != addr
                            && let Some(&c_scc) = condensed.scc_of.get(&callee)
                        {
                            ext_deps += 1;
                            max_lvl = max_lvl.max(condensed.scc_level[c_scc as usize] + 1);
                        }
                    }
                }
                (id, 1, max_lvl, ext_deps)
            };

        let unblocks_count = condensed.unblocks_count.get(&addr).copied().unwrap_or(0);
        let difficulty = metrics
            .get(&addr)
            .map(|m| m.difficulty)
            .unwrap_or_else(|| meta.bytes as f64 / 4.0);
        let calls_parked = callees
            .get(&addr)
            .is_some_and(|targets| targets.iter().any(|c| *c != addr && parked_set.contains(c)));
        let park_reason = if meta.state == FunctionState::Parked {
            "parked".to_string()
        } else if calls_parked {
            "soft-ready: parked callee".to_string()
        } else {
            String::new()
        };

        let class_ready = class_ready_counts
            .get(&(meta.area, meta.stem))
            .copied()
            .unwrap_or(0);
        let state_offset = match meta.state {
            FunctionState::Open => 0.0,
            FunctionState::Review => -100.0,
            FunctionState::Parked => -200.0,
            _ => -300.0,
        };
        let soft_penalty = if calls_parked { -25.0 } else { 0.0 };
        let unblock_score =
            18.0 * (unblocks_count as f64).ln_1p() + 2.0 * (unblocks_count.min(20) as f64);
        let batch_bonus = 1.5 * (class_ready.min(12) as f64);
        let requeue_reason = match meta.state {
            FunctionState::Review => {
                let bumped = !digests.current_checker.is_empty()
                    && digests
                        .verdict_checkers
                        .and_then(|m| m.get(&addr))
                        .is_some_and(|prev| !prev.is_empty() && prev != digests.current_checker);
                if bumped {
                    "checker_digest".to_string()
                } else {
                    String::new()
                }
            }
            FunctionState::Parked => {
                let chk_bumped = !digests.current_checker.is_empty()
                    && digests
                        .call_checkers
                        .and_then(|m| m.get(&addr))
                        .is_some_and(|prev| !prev.is_empty() && prev != digests.current_checker);
                let gen_bumped = !digests.current_generator.is_empty()
                    && digests
                        .last_generator
                        .is_some_and(|prev| !prev.is_empty() && prev != digests.current_generator);
                match (chk_bumped, gen_bumped) {
                    (true, true) => "checker_digest+generator_digest".to_string(),
                    (true, false) => "checker_digest".to_string(),
                    (false, true) => "generator_digest".to_string(),
                    (false, false) => String::new(),
                }
            }
            _ => String::new(),
        };
        let requeue_bonus = if requeue_reason.is_empty() { 0.0 } else { 40.0 };
        let priority_rank =
            100.0 + state_offset + requeue_bonus + unblock_score + batch_bonus + soft_penalty
                - 10.0 * (graph_level as f64)
                - 0.35 * difficulty
                - 0.02 * (meta.bytes.min(4000) as f64);

        out.push(WorkQueueRow {
            worktree: worktree.to_string(),
            address: addr,
            area: meta.area.to_string(),
            stem: meta.stem.to_string(),
            bytes: meta.bytes,
            state: meta.state.as_str().to_string(),
            scc_id,
            scc_size,
            graph_level,
            unfinished_deps,
            unblocks_count,
            difficulty,
            priority_rank,
            lease_owner: None,
            lease_batch_key: None,
            lease_expires_at: None,
            park_reason,
            generator_digest: digests.current_generator.to_string(),
            checker_digest: digests.current_checker.to_string(),
            requeue_reason,
        });
    }

    out.sort_by(|a, b| {
        a.unfinished_deps
            .cmp(&b.unfinished_deps)
            .then_with(|| b.priority_rank.total_cmp(&a.priority_rank))
            .then_with(|| a.address.cmp(&b.address))
    });
    out
}

/// Recomputes the global call-graph `work_queue` for the active worktree and persists it to
/// disposable `cache.db::work_queue` (never writing to `state.db::ops`).
pub fn refresh_work_queue_at(root: &Path) -> Result<Vec<WorkQueueRow>, crate::Error> {
    let worktree = store::worktree_for(root);
    let units = recipe::units(None)?;
    let callees = ghidra_data::callees()?;
    let metrics = ghidra_data::function_metrics_map().unwrap_or_default();
    let deferred: HashSet<String> = project::load_for_or_default(root)
        .areas
        .deferred
        .iter()
        .cloned()
        .collect();
    let current_generator = crate::systems::pattern_generator::generator_digest();
    let current_checker = crate::systems::verify::checker_digest_hex();
    let (verdict_checkers, call_checkers, last_generator) = match store::open_ro_fresh(root) {
        Ok((db, wt)) => (
            db.verdicts().latest_checker_digests().unwrap_or_default(),
            db.calls().latest_checker_digests(&wt).unwrap_or_default(),
            db.meta()
                .cache_get(CACHE_META_LAST_GENERATOR_DIGEST)
                .ok()
                .flatten(),
        ),
        Err(_) => (HashMap::new(), HashMap::new(), None),
    };
    let rows = build_work_queue_rows_with_digests(
        &worktree,
        &units,
        &callees,
        &metrics,
        &deferred,
        DigestContext {
            current_generator,
            current_checker,
            last_generator: last_generator.as_deref(),
            verdict_checkers: Some(&verdict_checkers),
            call_checkers: Some(&call_checkers),
        },
    );
    let to_store = rows.clone();
    let seed_gen = last_generator
        .is_none()
        .then(|| current_generator.to_string());
    store::write_db(root, move |db, wt| {
        if let Some(gen_digest) = seed_gen {
            let _ = db
                .meta()
                .cache_set(CACHE_META_LAST_GENERATOR_DIGEST, &gen_digest);
        }
        db.work_queue().replace_for_worktree(wt, &to_store)
    })?;
    Ok(rows)
}

/// Refreshes and returns rows flagged for retry due to `checker_digest` or `generator_digest` bumps.
pub fn requeued_rows(
    kind: Option<&str>,
    area: Option<&str>,
    limit: usize,
) -> Result<Vec<WorkQueueRow>, crate::Error> {
    let root = paths::root()?;
    let _ = refresh_work_queue_at(&root)?;
    let (db, wt) = store::open_ro_fresh(&root)?;
    Ok(db.work_queue().list_requeued(&wt, kind, area, limit)?)
}

/// Records the active `generator_digest` in `cache.cache_meta` after a pattern-generation pass.
pub fn stamp_generator_digest(root: &Path) {
    let digest = crate::systems::pattern_generator::generator_digest().to_string();
    let _ = store::write_db(root, move |db, _| {
        db.meta()
            .cache_set(CACHE_META_LAST_GENERATOR_DIGEST, &digest)
    });
}

/// Refreshes `cache.work_queue` for the active repository root.
pub fn refresh_work_queue() -> Result<Vec<WorkQueueRow>, crate::Error> {
    refresh_work_queue_at(&paths::root()?)
}

/// Refreshes and returns the top ready (`unfinished_deps == 0`) functions from `cache.work_queue`.
pub fn ready_rows(
    limit: usize,
    area: Option<&str>,
    min_bytes: Option<u64>,
    max_bytes: Option<u64>,
) -> Result<Vec<WorkQueueRow>, crate::Error> {
    let root = paths::root()?;
    let _ = refresh_work_queue_at(&root)?;
    let (db, wt) = store::open_ro_fresh(&root)?;
    Ok(db
        .work_queue()
        .ready_list(&wt, limit, area, min_bytes, max_bytes)?)
}

/// Refreshes and returns per-topological-level counts across the condensed global call graph.
pub fn level_summaries() -> Result<Vec<GraphLevelSummary>, crate::Error> {
    let root = paths::root()?;
    let _ = refresh_work_queue_at(&root)?;
    let (db, wt) = store::open_ro_fresh(&root)?;
    Ok(db.work_queue().level_summary(&wt)?)
}

/// Summarizes global `WorkQueueRow`s by `(area, stem)` for unit-level batch scheduling within
/// `[min_bytes, max_bytes)`.
pub fn summarize_unit_scores(
    rows: &[WorkQueueRow],
    min_bytes: u64,
    max_bytes: u64,
) -> HashMap<(String, String), UnitQueueScore> {
    struct UnitAcc {
        ready_count: usize,
        max_unblocks: u32,
        min_graph_level: u32,
        best_priority_rank: f64,
        diff_sum: f64,
    }
    let mut acc: HashMap<(String, String), UnitAcc> = HashMap::new();
    for r in rows {
        if r.state != "open" || r.bytes < min_bytes || r.bytes >= max_bytes {
            continue;
        }
        let entry = acc
            .entry((r.area.clone(), r.stem.clone()))
            .or_insert(UnitAcc {
                ready_count: 0,
                max_unblocks: 0,
                min_graph_level: u32::MAX,
                best_priority_rank: f64::NEG_INFINITY,
                diff_sum: 0.0,
            });
        if r.unfinished_deps == 0 {
            entry.ready_count += 1;
            entry.diff_sum += r.difficulty;
        }
        entry.max_unblocks = entry.max_unblocks.max(r.unblocks_count);
        entry.min_graph_level = entry.min_graph_level.min(r.graph_level);
        if r.priority_rank > entry.best_priority_rank {
            entry.best_priority_rank = r.priority_rank;
        }
    }
    acc.into_iter()
        .map(|(k, a)| {
            let avg_ready_difficulty = if a.ready_count > 0 {
                a.diff_sum / a.ready_count as f64
            } else {
                f64::INFINITY
            };
            (
                k,
                UnitQueueScore {
                    ready_count: a.ready_count,
                    max_unblocks: a.max_unblocks,
                    min_graph_level: a.min_graph_level,
                    best_priority_rank: a.best_priority_rank,
                    avg_ready_difficulty,
                },
            )
        })
        .collect()
}

/// Tuple `(unfinished_deps, scc_id, scc_size, priority_rank)` used to order intra-unit takes.
pub type QueueOrderHint = (u32, u32, u32, f64);

/// Orders eligible `(address, bytes)` functions within one unit so:
/// 1. Globally ready (`unfinished_deps == 0`) functions precede blocked ones.
/// 2. Mutual-recursion SCC members (`scc_size > 1`) stay grouped adjacently.
/// 3. Callee-first topological order inside the unit is preserved as the tie-breaker.
pub fn order_unit_candidates(
    takes: &[(u64, u64)],
    queue_by_addr: &HashMap<u64, QueueOrderHint>,
) -> Vec<(u64, u64)> {
    if takes.len() <= 1 || queue_by_addr.is_empty() {
        return takes.to_vec();
    }
    // Tuple in `queue_by_addr`: `(unfinished_deps, scc_id, scc_size, priority_rank)`.
    type OrderItem = ((u8, u32, i64, usize), (u64, u64));
    let mut indexed: Vec<OrderItem> = takes
        .iter()
        .enumerate()
        .map(|(orig_idx, &(addr, sz))| {
            let (ready_bucket, scc_key, neg_prio) =
                if let Some(&(deps, scc_id, scc_size, prio)) = queue_by_addr.get(&addr) {
                    let bucket = if deps == 0 { 0u8 } else { 1u8 };
                    // Keep multi-node SCCs grouped by `scc_id`; singletons sort by priority/callee order.
                    let group = if scc_size > 1 { scc_id } else { u32::MAX };
                    (bucket, group, -(prio * 100.0) as i64)
                } else {
                    (1u8, u32::MAX, 0i64)
                };
            ((ready_bucket, scc_key, neg_prio, orig_idx), (addr, sz))
        })
        .collect();
    indexed.sort_by_key(|(k, _)| *k);
    indexed.into_iter().map(|(_, pair)| pair).collect()
}
