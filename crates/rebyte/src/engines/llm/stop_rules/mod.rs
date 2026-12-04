//! Run-level stop checks, amortized output-token budget enforcement, and quota-group failure guards.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::catalog::{ModelRef, resolve};
use super::providers::{CallErrorKind, ModelReply};
use rebyte_core::number_text::{commas, head};
use rebyte_core::{db_access as store, job_context as runtime, workspace as paths};

const BUDGET_CACHE_TTL: Duration = Duration::from_secs(2);

struct CachedSpend {
    fetched_at: Instant,
    spent: u64,
}

fn spend_cache() -> &'static Mutex<HashMap<(PathBuf, u64), CachedSpend>> {
    static CACHE: OnceLock<Mutex<HashMap<(PathBuf, u64), CachedSpend>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Updates cached `--token-budget` totals in place after a call row is recorded in `db_path`,
/// keeping budget checks immediately coherent without reopening SQLite between calls.
pub(crate) fn note_recorded_call(db_path: &Path, inserted_id: u64, output_tokens: u64) {
    let mut guard = spend_cache()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let now = Instant::now();
    for ((cached_path, after_id), entry) in guard.iter_mut() {
        if cached_path == db_path && inserted_id > *after_id {
            entry.spent = entry.spent.saturating_add(output_tokens);
            entry.fetched_at = now;
        }
    }
}

/// Returns the current wall-clock Unix timestamp in seconds.
pub(crate) fn now_seconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|span| span.as_secs_f64())
        .unwrap_or(0.0)
}

/// Returns the highest `calls.id` in the workspace database (`0` when absent or empty) as a `--token-budget` baseline.
pub(crate) fn current_call_id() -> Result<u64, crate::Error> {
    let root = paths::root()?;
    let db_path = store::db_path_for(&root);
    if !db_path.is_file() {
        return Ok(0);
    }
    let db = rebyte_storage::Database::open_ro(&db_path)?;
    Ok(db.calls().max_id()?.max(0) as u64)
}

/// Sums `output_tokens` across all `calls` rows in `db_path` with `id > after_call_id`.
pub(crate) fn spent_output_tokens(db_path: &Path, after_call_id: u64) -> Result<u64, crate::Error> {
    if !db_path.is_file() {
        return Ok(0);
    }
    let db = rebyte_storage::Database::open_ro(db_path)?;
    let sum = db.calls().sum_output_tokens_since(after_call_id as i64)?;
    Ok(sum)
}

fn spent_output_tokens_cached(db_path: &Path, after_call_id: u64) -> Result<u64, crate::Error> {
    let key = (db_path.to_path_buf(), after_call_id);
    {
        let guard = spend_cache()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(entry) = guard.get(&key)
            && entry.fetched_at.elapsed() < BUDGET_CACHE_TTL
        {
            return Ok(entry.spent);
        }
    }
    let spent = spent_output_tokens(db_path, after_call_id)?;
    let mut guard = spend_cache()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if guard.len() >= 64 {
        guard.retain(|_, entry| entry.fetched_at.elapsed() < BUDGET_CACHE_TTL);
    }
    guard.insert(
        key,
        CachedSpend {
            fetched_at: Instant::now(),
            spent,
        },
    );
    Ok(spent)
}

/// Returns the reason the run must stop now, or an empty string if it may continue.
pub fn stopped(
    deadline: Option<f64>,
    token_budget: Option<u64>,
    calls_offset: u64,
) -> Result<String, crate::Error> {
    stopped_for(None, deadline, token_budget, calls_offset)
}

/// Returns the reason the run must stop for `quota_group`: job stop signal, quota outage, `--hours`, or `--token-budget`.
pub fn stopped_for(
    quota_group: Option<&str>,
    deadline: Option<f64>,
    token_budget: Option<u64>,
    calls_offset: u64,
) -> Result<String, crate::Error> {
    if let Some(reason) = runtime::stop_reason() {
        return Ok(reason);
    }
    if let Some(quota_group) = quota_group
        && let Some(reason) = crate::runtime::quota_outage::pool_outage_reason(quota_group)
    {
        return Ok(format!(
            "quota group paused ({quota_group}): {}",
            head(&reason, 200)
        ));
    }
    if let Some(deadline) = deadline
        && now_seconds() > deadline
    {
        return Ok("the --hours limit is reached".to_string());
    }
    if let Some(budget) = token_budget {
        let root = paths::root()?;
        let db_path = store::db_path_for(&root);
        let spent = spent_output_tokens_cached(&db_path, calls_offset)?;
        if spent >= budget {
            return Ok(format!(
                "the --token-budget is spent ({} output tokens)",
                commas(spent)
            ));
        }
    }
    Ok(String::new())
}

/// Records a failed reply of `model` against its quota group's consecutive-failure count,
/// shared by every job of the process, and pauses the group when the count reaches the
/// profile's `outage_after_failures`. Truncated and stopped calls do not count.
pub fn call_failed_reply(model: &ModelRef, reply: &ModelReply) -> Result<bool, crate::Error> {
    if reply.error_kind == CallErrorKind::MaxOutputTokens {
        return Ok(false);
    }
    if reply.result.starts_with("stopped ") || runtime::is_stop_requested() {
        return Ok(false);
    }
    let quota_group = model.quota_group();
    if crate::runtime::quota_outage::pool_outage_reason(&quota_group).is_some() {
        return Ok(false);
    }
    let threshold = resolve(model).outage_after_failures.max(1);
    let failures = crate::runtime::quota_outage::record_failure(&quota_group);
    rebyte_core::job_context::emit_debug(format!(
        "{quota_group}: failed call {failures} in a row: {}",
        head(&reply.result, 300)
    ));
    if failures >= threshold {
        rebyte_core::job_context::emit_debug(format!("{quota_group}: pool paused"));
        crate::runtime::quota_outage::trip_caller_pool_outage(
            &quota_group,
            format!(
                "model calls are failing ({quota_group}): {}",
                head(&reply.result, 300)
            ),
        );
    }
    Ok(true)
}

/// Resets the consecutive-failure count of `model`'s quota group after a good reply.
pub fn call_succeeded(model: &ModelRef) {
    crate::runtime::quota_outage::clear_failures(Some(&model.quota_group()));
}

/// Resets the consecutive-failure count of one quota group, or of all when `None`.
pub fn clear_failures(quota_group: Option<&str>) {
    crate::runtime::quota_outage::clear_failures(quota_group);
}

/// Consecutive failed calls recorded for `quota_group`.
pub fn failure_count(quota_group: &str) -> u32 {
    crate::runtime::quota_outage::failure_count(quota_group)
}
