//! Process-wide fair limiter for compiles and emulations, cap on model calls in flight per
//! quota group, shared emulation thread pool, Linux memory/PSI admission gate, and live
//! in-memory activity telemetry.

mod fair_queue;
mod global;
pub mod memory_gate;
mod model_slots;
mod permits;
mod snapshot;

#[cfg(test)]
mod tests;

pub use global::{
    acquire_compile, acquire_emu, acquire_unicorn_fallback, global, install_global,
    record_agent_activity, run_on_emulation_threads, update_emu_progress,
};
pub use memory_gate::{
    MAX_COMPILE_SLOTS, MAX_EMU_SLOTS, MAX_UNICORN_SLOTS, MemoryGate, MemorySample, PressureLevel,
    emulation_thread_count, parse_meminfo_available_mb, parse_psi_memory, sample_system_memory,
};
pub use model_slots::{ModelCallPermit, acquire_model_call, model_calls_in_flight};
pub use permits::{AgentActivity, CompilePermit, EmuPermit, UnicornFallbackPermit};

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use std::time::Duration;

use rebyte_core::daemon_ipc::{LiveAgent, LiveCompile, LiveEmu};
use rebyte_core::{db_access as store, job_context as runtime};

use fair_queue::{FairPool, WaitHandle};
use memory_gate::MemorySampler;

/// Wait polling interval so memory recovery or `--now` job cancellation wakes blocked waiters.
const WAIT_POLL: Duration = Duration::from_millis(200);
/// Minimum interval between `/proc/meminfo` + PSI samples inside the scheduler.
const SAMPLE_TTL: Duration = Duration::from_millis(500);

struct SchedulerInner {
    compile: FairPool,
    emu: FairPool,
    unicorn: FairPool,
    memory: MemorySampler,
    live_compiles: BTreeMap<u64, LiveCompile>,
    live_emus: BTreeMap<u64, LiveEmu>,
    live_agents: BTreeMap<u64, LiveAgent>,
}

struct SamplingGuard<'a> {
    scheduler: &'a Scheduler,
    active: bool,
}

impl Drop for SamplingGuard<'_> {
    fn drop(&mut self) {
        if self.active {
            let mut inner = self
                .scheduler
                .inner
                .lock()
                .unwrap_or_else(|err| err.into_inner());
            inner.memory.abort_sample();
        }
    }
}

/// Global scheduler shared across every worktree session inside `rebyte daemon`.
pub struct Scheduler {
    inner: Mutex<SchedulerInner>,
    max_compile: usize,
    max_emu: usize,
    max_unicorn: usize,
    next_id: AtomicU64,
    emulation_threads: rayon::ThreadPool,
    on_change: RwLock<Option<Arc<dyn Fn() + Send + Sync>>>,
    enforce_memory_gate: bool,
}

impl Scheduler {
    /// Creates a scheduler with the given compile slot, emulator slot, and emulation thread caps.
    pub fn new(max_compile_slots: usize, max_emu_slots: usize, thread_count: usize) -> Self {
        Self::new_with_memory_gate(
            max_compile_slots,
            max_emu_slots,
            thread_count,
            !rebyte_core::config::env().disable_mem_gate,
        )
    }

    #[cfg(test)]
    pub(crate) fn new_without_memory_gate(
        max_compile_slots: usize,
        max_emu_slots: usize,
        thread_count: usize,
    ) -> Self {
        Self::new_with_memory_gate(max_compile_slots, max_emu_slots, thread_count, false)
    }

    fn new_with_memory_gate(
        max_compile_slots: usize,
        max_emu_slots: usize,
        thread_count: usize,
        enforce_memory_gate: bool,
    ) -> Self {
        let emulation_threads = rayon::ThreadPoolBuilder::new()
            .num_threads(thread_count.max(1))
            .thread_name(|i| format!("emu-{i}"))
            .build()
            .expect("global emulator seed pool");
        let max_compile = max_compile_slots.max(1);
        let max_emu = max_emu_slots.max(1);
        let max_unicorn = MAX_UNICORN_SLOTS.min(max_emu).max(1);
        Self {
            inner: Mutex::new(SchedulerInner {
                compile: FairPool::new(),
                emu: FairPool::new(),
                unicorn: FairPool::new(),
                memory: MemorySampler::new(),
                live_compiles: BTreeMap::new(),
                live_emus: BTreeMap::new(),
                live_agents: BTreeMap::new(),
            }),
            max_compile,
            max_emu,
            max_unicorn,
            next_id: AtomicU64::new(1),
            emulation_threads,
            on_change: RwLock::new(None),
            enforce_memory_gate,
        }
    }

    /// Creates the default scheduler configured with the default compile and emulation slot limits.
    pub fn with_default_limits() -> Self {
        Self::with_compile_slots(None)
    }

    /// Creates a scheduler with an optional explicit `--compile-jobs` slot override.
    pub fn with_compile_slots(compile_jobs: Option<usize>) -> Self {
        let compile_slots = compile_jobs
            .filter(|&n| n >= 1)
            .unwrap_or(MAX_COMPILE_SLOTS);
        let emu_slots = rebyte_core::config::env()
            .emu_concurrency
            .unwrap_or(MAX_EMU_SLOTS);
        Self::new(compile_slots, emu_slots, emulation_thread_count())
    }

    /// Registers a lightweight callback fired whenever live telemetry or slot usage changes.
    pub fn set_change_hook(&self, hook: Arc<dyn Fn() + Send + Sync>) {
        *self
            .on_change
            .write()
            .unwrap_or_else(|err| err.into_inner()) = Some(hook);
    }

    fn notify_change(&self) {
        let hook = self
            .on_change
            .read()
            .unwrap_or_else(|err| err.into_inner())
            .clone();
        if let Some(hook) = hook {
            hook();
        }
    }

    /// Wakes all waiting permit acquisitions (e.g., when a job is cancelled with `--now`).
    pub fn wake_all(&self) {
        let inner = self.inner.lock().unwrap_or_else(|err| err.into_inner());
        inner.compile.wake_all();
        inner.emu.wake_all();
        inner.unicorn.wake_all();
    }

    /// Returns the configured maximum compile slots.
    pub fn max_compile_slots(&self) -> usize {
        self.max_compile
    }

    /// Returns the configured maximum emulator slots.
    pub fn max_emu_slots(&self) -> usize {
        self.max_emu
    }

    fn refresh_memory_if_stale<'a>(
        &'a self,
        mut inner: MutexGuard<'a, SchedulerInner>,
    ) -> MutexGuard<'a, SchedulerInner> {
        if !inner
            .memory
            .try_begin_sample(self.enforce_memory_gate, SAMPLE_TTL)
        {
            return inner;
        }
        let mut guard = SamplingGuard {
            scheduler: self,
            active: true,
        };
        drop(inner);

        let sample = sample_system_memory();

        inner = self.inner.lock().unwrap_or_else(|err| err.into_inner());
        let (compile_grew, emu_grew) = inner.memory.finish_sample(
            sample,
            self.enforce_memory_gate,
            self.max_compile,
            self.max_emu,
        );
        guard.active = false;
        if compile_grew {
            inner.compile.wake_front();
        }
        if emu_grew {
            inner.emu.wake_front();
            inner.unicorn.wake_front();
        }
        inner
    }

    fn acquire_pool_slots<'a>(
        &'a self,
        select_pool: fn(&mut SchedulerInner) -> &mut FairPool,
        max_slots: usize,
        worktree: &str,
        requested: usize,
        cancel_msg: &'static str,
    ) -> Result<(MutexGuard<'a, SchedulerInner>, usize), crate::Error> {
        let req = requested.max(1);
        if runtime::is_immediate_stop() {
            return Err(crate::Error::Service(cancel_msg.to_string()));
        }

        let mut inner = self.inner.lock().unwrap_or_else(|err| err.into_inner());
        inner = self.refresh_memory_if_stale(inner);
        if runtime::is_immediate_stop() {
            return Err(crate::Error::Service(cancel_msg.to_string()));
        }

        let effective_max = inner
            .memory
            .effective_slots(self.enforce_memory_gate, max_slots);
        let pool = select_pool(&mut inner);
        let free = effective_max.saturating_sub(pool.used);
        if pool.has_no_waiters() && effective_max > 0 && free > 0 {
            let take = req.min(free).max(1);
            pool.take_uncontended(take);
            return Ok((inner, take));
        }

        let waiter = WaitHandle::new();
        let ticket = pool.enqueue(worktree, Arc::clone(&waiter));
        loop {
            if runtime::is_immediate_stop() {
                select_pool(&mut inner).cancel_ticket(worktree, ticket);
                return Err(crate::Error::Service(cancel_msg.to_string()));
            }
            inner = self.refresh_memory_if_stale(inner);
            if runtime::is_immediate_stop() {
                select_pool(&mut inner).cancel_ticket(worktree, ticket);
                return Err(crate::Error::Service(cancel_msg.to_string()));
            }
            let effective_max = inner
                .memory
                .effective_slots(self.enforce_memory_gate, max_slots);
            let pool = select_pool(&mut inner);
            let free = effective_max.saturating_sub(pool.used);
            if pool.is_front(worktree, ticket) && effective_max > 0 && free > 0 {
                // Single-file compile/emu takes 1 slot; `/MP` takes `min(req, free)` so it
                // never deadlocks under partial availability and never exceeds global cap.
                let take = req.min(free).max(1);
                pool.grant_front(worktree, ticket, take);
                if effective_max.saturating_sub(pool.used) > 0 {
                    pool.wake_front();
                }
                return Ok((inner, take));
            }
            drop(inner);
            waiter.wait_timeout(WAIT_POLL);
            inner = self.inner.lock().unwrap_or_else(|err| err.into_inner());
        }
    }

    /// Acquires `1..=requested` compile slots fairly across worktrees, respecting
    /// `max_compile_slots` and memory/PSI admission. For `/MP<N>`, caps `N` to the effective
    /// global slot limit and returns the actual granted slot count on [`CompilePermit::slots`].
    ///
    /// Returns `Err` if the calling job was aborted with `--now` while queued.
    pub fn acquire_compile(
        self: &Arc<Self>,
        worktree: &str,
        requested: usize,
        name: &str,
        source: &str,
    ) -> Result<CompilePermit, crate::Error> {
        let worktree = if worktree.is_empty() {
            "main"
        } else {
            worktree
        };
        let (mut inner, granted) = self.acquire_pool_slots(
            |state| &mut state.compile,
            self.max_compile,
            worktree,
            requested,
            "compile cancelled while waiting for global scheduler slot",
        )?;

        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        inner.live_compiles.insert(
            id,
            LiveCompile {
                id,
                worktree: worktree.to_string(),
                job_id: runtime::current_job_id(),
                name: name.to_string(),
                source: source.to_string(),
                slots: granted,
                start_unix: store::unix_now(),
                header_probe: name.contains("__header_t"),
            },
        );
        drop(inner);
        self.notify_change();
        Ok(CompilePermit {
            scheduler: Arc::clone(self),
            id,
            slots: granted,
        })
    }

    /// Acquires one global emulator slot fairly across worktrees with memory/PSI admission.
    pub fn acquire_emu(
        self: &Arc<Self>,
        worktree: &str,
        address: u64,
        total_runs: u64,
    ) -> Result<EmuPermit, crate::Error> {
        let worktree = if worktree.is_empty() {
            "main"
        } else {
            worktree
        };
        let (mut inner, _) = self.acquire_pool_slots(
            |state| &mut state.emu,
            self.max_emu,
            worktree,
            1,
            "emulation cancelled while waiting for global scheduler slot",
        )?;

        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        inner.live_emus.insert(
            id,
            LiveEmu {
                id,
                worktree: worktree.to_string(),
                job_id: runtime::current_job_id(),
                address,
                run: 0,
                of: total_runs,
                start_unix: store::unix_now(),
            },
        );
        drop(inner);
        self.notify_change();
        Ok(EmuPermit {
            scheduler: Arc::clone(self),
            id,
        })
    }

    /// Acquires one inner Unicorn fallback slot (bounded to [`MAX_UNICORN_SLOTS`]).
    pub fn acquire_unicorn_fallback(
        self: &Arc<Self>,
        worktree: &str,
    ) -> Result<UnicornFallbackPermit, crate::Error> {
        let worktree = if worktree.is_empty() {
            "main"
        } else {
            worktree
        };
        let (inner, _) = self.acquire_pool_slots(
            |state| &mut state.unicorn,
            self.max_unicorn,
            worktree,
            1,
            "unicorn fallback cancelled while waiting for scheduler slot",
        )?;
        drop(inner);
        Ok(UnicornFallbackPermit {
            scheduler: Arc::clone(self),
        })
    }

    #[cfg(test)]
    pub(super) fn compile_waiter_count(&self) -> usize {
        self.inner
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .compile
            .waiter_count()
    }

    /// Updates live seed progress for an active emulation slot in memory (replaces `emu-status/`).
    pub fn update_emu_progress(&self, address: u64, run: u64, of: u64) {
        let mut inner = self.inner.lock().unwrap_or_else(|err| err.into_inner());
        let job_id = runtime::current_job_id();
        let mut updated = false;
        for entry in inner.live_emus.values_mut() {
            if entry.address == address && (job_id.is_none() || entry.job_id == job_id) {
                entry.run = run;
                entry.of = of;
                updated = true;
                break;
            }
        }
        drop(inner);
        if updated {
            self.notify_change();
        }
    }

    /// Registers an active ladder / L3 unit stage in memory for `status_event.agents`.
    pub fn record_agent_activity(
        self: &Arc<Self>,
        area: &str,
        stem: &str,
        addr: u64,
        stage: &str,
        try_no: usize,
    ) -> AgentActivity {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let worktree = runtime::current_worktree().unwrap_or_else(|| "main".to_string());
        let mut inner = self.inner.lock().unwrap_or_else(|err| err.into_inner());
        inner.live_agents.insert(
            id,
            LiveAgent {
                worktree,
                job_id: runtime::current_job_id(),
                area: area.to_string(),
                stem: stem.to_string(),
                addr,
                stage: stage.to_string(),
                try_no,
                since_unix: store::unix_now(),
            },
        );
        drop(inner);
        self.notify_change();
        AgentActivity {
            scheduler: Arc::clone(self),
            id,
        }
    }

    /// Executes `f` on the single shared Rayon emulation thread pool, bridging via a scoped
    /// OS thread if the caller is on an outer Rayon worker (preventing `in_worker_cross` deadlock).
    pub fn run_on_emulation_threads<R: Send>(&self, f: impl FnOnce() -> R + Send) -> R {
        if rayon::current_thread_index().is_some() {
            std::thread::scope(|scope| {
                scope
                    .spawn(|| self.emulation_threads.install(f))
                    .join()
                    .expect("shared emulator thread pool bridge thread")
            })
        } else {
            self.emulation_threads.install(f)
        }
    }
}
