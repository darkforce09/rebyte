//! Serialized uncontended emulator retry for candidates that time out under parallel load.

use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;

use super::super::state::JobOptions;
use crate::engines::binary::object_file::ObjectFile;
use crate::engines::llm::stop_rules::stopped_for;
use crate::systems::verify::unit_check as judge;
use rebyte_core::units as recipe;

/// Poll slice while waiting for an uncontended retry slot so `stop --now` cancels promptly.
const RETRY_WAIT_POLL: Duration = Duration::from_millis(200);

/// Budget (seconds) granted to the single uncontended retry after an under-load timeout.
const UNCONTENDED_RETRY_SECONDS: u64 = 300;

struct RetryGate {
    busy: Mutex<bool>,
    freed: Condvar,
}

fn retry_gate() -> &'static RetryGate {
    static GATE: OnceLock<RetryGate> = OnceLock::new();
    GATE.get_or_init(|| RetryGate {
        busy: Mutex::new(false),
        freed: Condvar::new(),
    })
}

struct RetrySlotGuard;

impl Drop for RetrySlotGuard {
    fn drop(&mut self) {
        let gate = retry_gate();
        let mut busy = gate.busy.lock().unwrap_or_else(|err| err.into_inner());
        *busy = false;
        drop(busy);
        gate.freed.notify_one();
    }
}

fn acquire_retry_slot(
    pool: &str,
    options: &JobOptions,
) -> Result<Option<RetrySlotGuard>, crate::Error> {
    let gate = retry_gate();
    let mut busy = gate.busy.lock().unwrap_or_else(|err| err.into_inner());
    loop {
        if !*busy {
            *busy = true;
            return Ok(Some(RetrySlotGuard));
        }
        if rebyte_core::job_context::is_immediate_stop()
            || !stopped_for(
                Some(pool),
                options.deadline,
                options.token_budget,
                options.calls_offset,
            )?
            .is_empty()
        {
            return Ok(None);
        }
        let (next, _) = gate
            .freed
            .wait_timeout(busy, RETRY_WAIT_POLL)
            .unwrap_or_else(|err| err.into_inner());
        busy = next;
    }
}

/// When a parallel run (`parallel_jobs > 1`) produces a timed-out `equivalent` or
/// `not-covered` verdict under parallel load, performs at most one serialized uncontended
/// retry with a 300 s budget before settling as `review`.
pub(in crate::systems::model_loop) fn maybe_retry_timed_out_candidate(
    coff: &ObjectFile,
    unit: &recipe::UnitFile,
    address: u64,
    pool: &str,
    options: &JobOptions,
    result: judge::FunctionCheck,
) -> Result<judge::FunctionCheck, crate::Error> {
    if options.parallel_jobs <= 1
        || !result.timed_out()
        || !matches!(result.verdict.as_str(), "equivalent" | "not-covered")
    {
        return Ok(result);
    }
    if !stopped_for(
        Some(pool),
        options.deadline,
        options.token_budget,
        options.calls_offset,
    )?
    .is_empty()
    {
        return Ok(result);
    }
    let Some(_guard) = acquire_retry_slot(pool, options)? else {
        return Ok(result);
    };
    if !stopped_for(
        Some(pool),
        options.deadline,
        options.token_budget,
        options.calls_offset,
    )?
    .is_empty()
    {
        return Ok(result);
    }
    rebyte_core::job_context::emit_stdout(format!(
        "  {} {address:#x}: emulator timed out under parallel load ({}); retrying uncontended ({UNCONTENDED_RETRY_SECONDS}s)...",
        unit.name, result.verdict
    ));
    let retried = judge::judge_coff_with_seconds(
        coff,
        unit,
        Some(&[address]),
        judge::RUNS,
        Some(UNCONTENDED_RETRY_SECONDS),
    )?;
    Ok(retried.get(&address).cloned().unwrap_or(result))
}
