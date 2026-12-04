//! Yield-ranked unit queue and adaptive intra-unit concurrency for `free_*` units.
//!
//! Prioritizes units with the highest expected functions-per-hour yield:
//! - Tier 0: units containing open T2 clone-cluster representatives (solving 1 unlocks N twins).
//! - Tier 1: units containing high-fanout open callee hubs (verified signatures unlock callers).
//! - Tier 2: bottom-up leaf functions and smaller average open functions (fast Try-1 pass rate).

#[cfg(test)]
use std::collections::BTreeSet;
use std::collections::{HashMap, HashSet};

use crate::engines::binary::orig_image::OrigImage;
use crate::engines::ghidra_data;
use crate::systems::call_graph::{self, UnitQueueScore};
use crate::systems::pattern_generator;
use rebyte_core::units as recipe;

/// Computed priority score for one candidate unit in the global work queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::systems::model_loop) struct UnitYieldKey {
    /// Higher is better -> negated for ascending sort.
    pub(in crate::systems::model_loop) tier: u8,
    pub(in crate::systems::model_loop) neg_unlock_yield: i64,
    pub(in crate::systems::model_loop) min_open_bytes: u64,
    pub(in crate::systems::model_loop) avg_open_bytes: u64,
}

/// Orders `units` in-place by expected reconstruction yield so clone-cluster representatives,
/// high-fanout callee hubs, and fast bottom-up leaves execute first.
pub(in crate::systems::model_loop) fn sort_units_by_yield(
    units: &mut [recipe::UnitFile],
    min_bytes: u64,
    max_bytes: u64,
    image: Option<&OrigImage>,
) {
    if units.len() <= 1 {
        return;
    }
    let cluster_sizes: HashMap<u64, usize> = image
        .map(|img| pattern_generator::compute_open_cluster_sizes(units, img))
        .unwrap_or_default();

    let mut open_set: HashSet<u64> = HashSet::new();
    for u in units.iter() {
        for r in &u.rows {
            if r.state == recipe::FunctionState::Open {
                open_set.insert(r.address);
            }
        }
    }
    let mut open_fanout: HashMap<u64, usize> = HashMap::new();
    let mut open_callees_count: HashMap<u64, usize> = HashMap::new();
    if let Ok(graph) = ghidra_data::callees() {
        for (&caller, targets) in graph.iter() {
            if !open_set.contains(&caller) {
                continue;
            }
            let mut open_deps = 0usize;
            for &callee in targets {
                if callee != caller && open_set.contains(&callee) {
                    *open_fanout.entry(callee).or_default() += 1;
                    open_deps += 1;
                }
            }
            if open_deps > 0 {
                open_callees_count.insert(caller, open_deps);
            }
        }
    }

    let queue_scores: HashMap<(String, String), UnitQueueScore> = call_graph::refresh_work_queue()
        .map(|rows| call_graph::summarize_unit_scores(&rows, min_bytes, max_bytes))
        .unwrap_or_default();

    let mut keyed: Vec<(UnitYieldKey, usize)> = units
        .iter()
        .enumerate()
        .map(|(idx, u)| {
            let mut key = unit_yield_key(
                u,
                min_bytes,
                max_bytes,
                &cluster_sizes,
                &open_fanout,
                &open_callees_count,
            );
            // Incorporate global call-graph readiness, unblock fanout, same-class batch density,
            // and complexity-weighted priority rank from `cache.work_queue`.
            if let Some(q) = queue_scores.get(&(u.area.clone(), u.stem.clone())) {
                let global_bonus = (q.ready_count.min(12) as i64) * 4
                    + (q.max_unblocks as i64) * 3
                    + (q.best_priority_rank.clamp(-200.0, 400.0) as i64);
                key.neg_unlock_yield = key.neg_unlock_yield.saturating_sub(global_bonus);
                if key.tier > 1 && q.ready_count > 0 {
                    key.tier = 2;
                }
            }
            (key, idx)
        })
        .collect();
    keyed.sort_by_key(|(k, idx)| (*k, *idx));

    let original: Vec<recipe::UnitFile> = units.to_vec();
    for (dst_idx, (_, src_idx)) in keyed.into_iter().enumerate() {
        units[dst_idx] = original[src_idx].clone();
    }
}

fn unit_yield_key(
    unit: &recipe::UnitFile,
    min_bytes: u64,
    max_bytes: u64,
    cluster_sizes: &HashMap<u64, usize>,
    open_fanout: &HashMap<u64, usize>,
    open_callees_count: &HashMap<u64, usize>,
) -> UnitYieldKey {
    let mut max_cluster = 0usize;
    let mut max_fanout = 0usize;
    let mut leaf_count = 0usize;
    let mut eligible_count = 0u64;
    let mut total_bytes = 0u64;
    let mut min_sz = u64::MAX;

    for row in &unit.rows {
        if row.state != recipe::FunctionState::Open
            || row.bytes < min_bytes
            || row.bytes >= max_bytes
        {
            continue;
        }
        eligible_count += 1;
        total_bytes = total_bytes.saturating_add(row.bytes);
        min_sz = min_sz.min(row.bytes);
        if let Some(&c) = cluster_sizes.get(&row.address) {
            max_cluster = max_cluster.max(c);
        }
        if row.bytes <= 512
            && let Some(&f) = open_fanout.get(&row.address)
        {
            max_fanout = max_fanout.max(f);
        }
        if !open_callees_count.contains_key(&row.address) {
            leaf_count += 1;
        }
    }
    let avg = total_bytes.checked_div(eligible_count).unwrap_or(u64::MAX);
    let tier = if max_cluster >= 3 {
        0
    } else if max_fanout >= 4 {
        1
    } else if leaf_count > 0 {
        2
    } else {
        3
    };
    let unlock_yield = (max_cluster as i64) * 10 + (max_fanout as i64) * 2 + (leaf_count as i64);
    UnitYieldKey {
        tier,
        neg_unlock_yield: -unlock_yield,
        min_open_bytes: min_sz,
        avg_open_bytes: avg,
    }
}

/// Computes effective intra-unit concurrency, strictly honoring explicit `--unit-jobs M`.
///
/// Cross-unit `--jobs N` already saturates workers with zero intra-unit rebase conflicts,
/// full 0-token clone cascades, warm-session reuse, and predictable provider concurrency.
pub(in crate::systems::model_loop) fn effective_unit_jobs(
    _unit: &recipe::UnitFile,
    configured_unit_jobs: usize,
    _parallel_jobs: usize,
    eligible_takes: usize,
) -> usize {
    let base = configured_unit_jobs.max(1);
    if eligible_takes <= 1 {
        1
    } else {
        base.min(eligible_takes)
    }
}

/// Filters `open_addrs` to prioritize smaller bottom-up leaves first inside a unit (helper for tests).
#[cfg(test)]
pub(in crate::systems::model_loop) fn tier_for_unit_test(
    unit: &recipe::UnitFile,
    clusters: &HashMap<u64, usize>,
    fanout: &HashMap<u64, usize>,
    callees_map: &HashMap<u64, BTreeSet<u64>>,
) -> u8 {
    let open_deps: HashMap<u64, usize> = callees_map
        .iter()
        .filter(|(_, s)| !s.is_empty())
        .map(|(&k, s)| (k, s.len()))
        .collect();
    unit_yield_key(unit, 0, u64::MAX, clusters, fanout, &open_deps).tier
}
