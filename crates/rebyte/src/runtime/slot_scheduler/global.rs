//! Process-wide global scheduler handle installed by `rebyte daemon` (with lazy test fallback).

use std::sync::{Arc, OnceLock, RwLock};

use rebyte_core::job_context as runtime;

use super::Scheduler;
use super::permits::{AgentActivity, CompilePermit, EmuPermit, UnicornFallbackPermit};

static GLOBAL_SCHEDULER: OnceLock<RwLock<Option<Arc<Scheduler>>>> = OnceLock::new();

fn slot() -> &'static RwLock<Option<Arc<Scheduler>>> {
    GLOBAL_SCHEDULER.get_or_init(|| RwLock::new(None))
}

/// Installs the headless `rebyte daemon`'s global scheduler for all in-process engine calls.
pub fn install_global(scheduler: Arc<Scheduler>) {
    *slot().write().unwrap_or_else(|err| err.into_inner()) = Some(scheduler);
}

/// Returns the active global [`Scheduler`] (initializing a default instance for
/// standalone `--db <temp>` invocations and unit tests).
pub fn global() -> Arc<Scheduler> {
    if let Some(existing) = slot()
        .read()
        .unwrap_or_else(|err| err.into_inner())
        .as_ref()
    {
        return Arc::clone(existing);
    }
    let mut guard = slot().write().unwrap_or_else(|err| err.into_inner());
    Arc::clone(guard.get_or_insert_with(|| Arc::new(Scheduler::with_default_limits())))
}

/// Acquires `1..=requested` compile permit(s) for the current worktree context.
pub fn acquire_compile(
    requested: usize,
    name: &str,
    source: &str,
) -> Result<CompilePermit, crate::Error> {
    let wt = runtime::current_worktree().unwrap_or_else(|| "main".to_string());
    global().acquire_compile(&wt, requested, name, source)
}

/// Acquires an emulator permit for the current worktree context.
pub fn acquire_emu(address: u64, total_runs: u64) -> Result<EmuPermit, crate::Error> {
    let wt = runtime::current_worktree().unwrap_or_else(|| "main".to_string());
    global().acquire_emu(&wt, address, total_runs)
}

/// Acquires an inner Unicorn fallback permit so bursts of unsupported opcodes stay RSS-bounded.
pub fn acquire_unicorn_fallback() -> Result<UnicornFallbackPermit, crate::Error> {
    let wt = runtime::current_worktree().unwrap_or_else(|| "main".to_string());
    global().acquire_unicorn_fallback(&wt)
}

/// Updates live seed progress for the active emulation slot at `address`.
pub fn update_emu_progress(address: u64, run: u64, of: u64) {
    global().update_emu_progress(address, run, of);
}

/// Runs `f` on the global scheduler's shared emulation thread pool.
pub fn run_on_emulation_threads<R: Send>(f: impl FnOnce() -> R + Send) -> R {
    global().run_on_emulation_threads(f)
}

/// Registers an active agent stage record in the global scheduler.
pub fn record_agent_activity(
    area: &str,
    stem: &str,
    addr: u64,
    stage: &str,
    try_no: usize,
) -> AgentActivity {
    global().record_agent_activity(area, stem, addr, stage, try_no)
}
