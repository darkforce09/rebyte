//! Cached Ghidra call graph and bottom-up function ordering within a unit.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, OnceLock};

use super::database_access::{with_ghidra_db, workspace_ghidra_db};
use rebyte_core::units as recipe;
use rebyte_storage::GhidraFunctionMetrics;

/// Caller virtual address to direct callee virtual addresses.
type CallGraph = HashMap<u64, BTreeSet<u64>>;
type MetricsMap = HashMap<u64, GhidraFunctionMetrics>;

static CALLEES: OnceLock<Mutex<Option<Arc<CallGraph>>>> = OnceLock::new();
static FUNCTION_METRICS: OnceLock<Mutex<Option<Arc<MetricsMap>>>> = OnceLock::new();

/// Returns the process-cached structural complexity metrics map loaded from `analysis.db`.
pub fn function_metrics_map() -> Result<Arc<MetricsMap>, crate::Error> {
    let cache = FUNCTION_METRICS.get_or_init(|| Mutex::new(None));
    if let Some(hit) = cache
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone()
    {
        return Ok(hit);
    }
    let ghidra_db = workspace_ghidra_db()?;
    let rows = with_ghidra_db(&ghidra_db, |db| Ok(db.ghidra().all_function_metrics()?))?;
    let mut map: MetricsMap = HashMap::with_capacity(rows.len());
    for row in rows {
        map.insert(row.address, row);
    }
    let loaded = Arc::new(map);
    *cache.lock().unwrap_or_else(|error| error.into_inner()) = Some(loaded.clone());
    Ok(loaded)
}

/// Returns the process-cached direct call graph loaded from the Ghidra database.
pub fn callees() -> Result<Arc<CallGraph>, crate::Error> {
    let cache = CALLEES.get_or_init(|| Mutex::new(None));
    if let Some(hit) = cache
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone()
    {
        return Ok(hit);
    }
    let ghidra_db = workspace_ghidra_db()?;
    let edges = with_ghidra_db(&ghidra_db, |db| Ok(db.ghidra().all_callees()?))?;
    let mut graph: CallGraph = HashMap::new();
    for (caller, callee) in edges {
        graph.entry(caller).or_default().insert(callee);
    }
    let loaded = Arc::new(graph);
    *cache.lock().unwrap_or_else(|error| error.into_inner()) = Some(loaded.clone());
    Ok(loaded)
}

/// Orders `rows` so in-unit callees precede callers, breaking ties smallest-first; returns row indices.
pub fn ordered(rows: &[recipe::UnitFunction], callees: &HashMap<u64, BTreeSet<u64>>) -> Vec<usize> {
    let inside: HashMap<u64, usize> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| (r.address, i))
        .collect();
    let mut done = Vec::new();
    let mut seen = BTreeSet::new();
    fn visit(
        index: usize,
        rows: &[recipe::UnitFunction],
        inside: &HashMap<u64, usize>,
        callees: &HashMap<u64, BTreeSet<u64>>,
        seen: &mut BTreeSet<u64>,
        done: &mut Vec<usize>,
    ) {
        let address = rows[index].address;
        if !seen.insert(address) {
            return;
        }
        let mut next: Vec<u64> = callees
            .get(&address)
            .map(|targets| {
                targets
                    .iter()
                    .filter(|t| inside.contains_key(t))
                    .copied()
                    .collect()
            })
            .unwrap_or_default();
        next.sort_by_key(|addr| inside.get(addr).map(|i| rows[*i].bytes).unwrap_or(u64::MAX));
        for callee in next {
            if let Some(index) = inside.get(&callee) {
                visit(*index, rows, inside, callees, seen, done);
            }
        }
        done.push(index);
    }
    let mut starts: Vec<usize> = (0..rows.len()).collect();
    starts.sort_by_key(|i| rows[*i].bytes);
    for index in starts {
        visit(index, rows, &inside, callees, &mut seen, &mut done);
    }
    done
}
