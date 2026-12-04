//! Live scheduler telemetry snapshot assembly (slot usage, memory/PSI, active jobs, outages).

use rebyte_core::daemon_ipc::{LiveAgent, LiveCompile, LiveEmu, PausedPool, SchedulerSnapshot};

use super::Scheduler;

impl Scheduler {
    /// Captures a consistent snapshot of scheduler usage, memory/PSI, and live activity.
    pub fn snapshot(
        &self,
        filter_worktree: Option<&str>,
    ) -> (
        SchedulerSnapshot,
        Vec<LiveCompile>,
        Vec<LiveEmu>,
        Vec<LiveAgent>,
        Vec<PausedPool>,
    ) {
        let inner = self.inner.lock().unwrap_or_else(|err| err.into_inner());
        let inner = self.refresh_memory_if_stale(inner);
        let sample = inner.memory.last_sample();
        let sched = SchedulerSnapshot {
            compile_used: inner.compile.used,
            compile_max: self.max_compile,
            emu_used: inner.emu.used,
            emu_max: self.max_emu,
            mem_available_mb: sample.mem_available_mb,
            psi_mem_some10: sample.psi_some10,
            psi_mem_full10: sample.psi_full10,
            backed_off: inner.memory.is_backed_off(),
        };
        let keep = |wt: &str| filter_worktree.is_none_or(|f| f == wt);
        let compiles = inner
            .live_compiles
            .values()
            .filter(|c| keep(&c.worktree))
            .cloned()
            .collect();
        let emus = inner
            .live_emus
            .values()
            .filter(|e| keep(&e.worktree))
            .cloned()
            .collect();
        let agents = inner
            .live_agents
            .values()
            .filter(|a| keep(&a.worktree))
            .cloned()
            .collect();
        drop(inner);
        let paused_pools = crate::runtime::quota_outage::list_caller_pool_outages()
            .into_iter()
            .map(|(pool, reason)| PausedPool { pool, reason })
            .collect();
        (sched, compiles, emus, agents, paused_pools)
    }
}
