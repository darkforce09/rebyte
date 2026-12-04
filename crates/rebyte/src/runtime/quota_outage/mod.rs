//! In-memory caller-pool quota outage guard halting failing pools without `STOP*` files.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

#[cfg(test)]
mod tests;

static PAUSED_POOLS: OnceLock<Mutex<BTreeMap<String, String>>> = OnceLock::new();
static HAS_OUTAGES: AtomicBool = AtomicBool::new(false);
static FAILURE_COUNTS: OnceLock<Mutex<HashMap<String, u32>>> = OnceLock::new();

fn paused_pools_map() -> &'static Mutex<BTreeMap<String, String>> {
    PAUSED_POOLS.get_or_init(|| Mutex::new(BTreeMap::new()))
}

fn failure_counts_map() -> &'static Mutex<HashMap<String, u32>> {
    FAILURE_COUNTS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Increments the consecutive-failure count for `quota_group` and returns the new total.
pub fn record_failure(quota_group: &str) -> u32 {
    let mut counts = failure_counts_map()
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let count = counts.entry(quota_group.to_string()).or_default();
    *count += 1;
    *count
}

/// Resets the consecutive-failure count of one quota group, or of all when `None`.
pub fn clear_failures(quota_group: Option<&str>) {
    let mut counts = failure_counts_map()
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    match quota_group {
        Some(group) => {
            counts.remove(group);
        }
        None => counts.clear(),
    }
}

/// Consecutive failed calls recorded for `quota_group`.
pub fn failure_count(quota_group: &str) -> u32 {
    failure_counts_map()
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .get(quota_group)
        .copied()
        .unwrap_or(0)
}

/// Records a quota-group outage (the profile's `outage_after_failures` consecutive failures), halting
/// further calls on `pool` in memory without creating any `STOP*` files on disk.
pub fn trip_caller_pool_outage(pool: &str, reason: String) {
    if pool.is_empty() {
        return;
    }
    let mut map = paused_pools_map()
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    map.entry(pool.to_string()).or_insert(reason);
    HAS_OUTAGES.store(true, Ordering::Release);
}

/// Returns the outage reason if `pool` is currently paused, else `None`.
pub fn pool_outage_reason(pool: &str) -> Option<String> {
    if pool.is_empty() || !HAS_OUTAGES.load(Ordering::Acquire) {
        return None;
    }
    paused_pools_map()
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .get(pool)
        .cloned()
}

/// Clears one paused quota group (or all when `pool` is `None`), called by `rebyte pools clear`.
pub fn clear_caller_pool_outage(pool: Option<&str>) {
    let mut map = paused_pools_map()
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    match pool {
        Some(name) => {
            map.remove(name);
        }
        None => map.clear(),
    }
    HAS_OUTAGES.store(!map.is_empty(), Ordering::Release);
}

/// Lists all currently paused quota groups (`(group, reason)`), sorted by name.
pub fn list_caller_pool_outages() -> Vec<(String, String)> {
    if !HAS_OUTAGES.load(Ordering::Acquire) {
        return Vec::new();
    }
    paused_pools_map()
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}
