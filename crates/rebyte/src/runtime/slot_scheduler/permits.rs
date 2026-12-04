//! RAII permit guards for compile slots, emulator slots, and live agent records.

use std::sync::Arc;

use rebyte_core::db_access as store;

use super::Scheduler;

/// Held global compile slot(s); releases automatically on drop.
pub struct CompilePermit {
    pub(super) scheduler: Arc<Scheduler>,
    pub(super) id: u64,
    pub(super) slots: usize,
}

impl CompilePermit {
    /// Returns the number of compile slots held by this permit.
    pub fn slots(&self) -> usize {
        self.slots
    }
}

impl Drop for CompilePermit {
    fn drop(&mut self) {
        let mut inner = self
            .scheduler
            .inner
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        inner.compile.release(self.slots);
        inner.live_compiles.remove(&self.id);
        inner.compile.wake_front();
        drop(inner);
        self.scheduler.notify_change();
    }
}

/// Held global emulator slot; releases automatically on drop.
pub struct EmuPermit {
    pub(super) scheduler: Arc<Scheduler>,
    pub(super) id: u64,
}

impl Drop for EmuPermit {
    fn drop(&mut self) {
        let mut inner = self
            .scheduler
            .inner
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        inner.emu.release(1);
        inner.live_emus.remove(&self.id);
        inner.emu.wake_front();
        drop(inner);
        self.scheduler.notify_change();
    }
}

/// Held inner Unicorn 2.1.5 fallback slot; bounds concurrent heavy QEMU instances across
/// 100 logical `FastVM` emulation slots and releases automatically on drop.
pub struct UnicornFallbackPermit {
    pub(super) scheduler: Arc<Scheduler>,
}

impl Drop for UnicornFallbackPermit {
    fn drop(&mut self) {
        let mut inner = self
            .scheduler
            .inner
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        inner.unicorn.release(1);
        inner.unicorn.wake_front();
    }
}

/// Held live agent activity record; updates stage in memory and removes on drop.
pub struct AgentActivity {
    pub(super) scheduler: Arc<Scheduler>,
    pub(super) id: u64,
}

impl AgentActivity {
    /// Updates the active stage label and try counter for this live agent record.
    pub fn set_stage(&self, stage: &str, try_no: usize) {
        let mut inner = self
            .scheduler
            .inner
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        if let Some(agent) = inner.live_agents.get_mut(&self.id) {
            agent.stage = stage.to_string();
            agent.try_no = try_no;
            agent.since_unix = store::unix_now();
        }
        drop(inner);
        self.scheduler.notify_change();
    }
}

impl Drop for AgentActivity {
    fn drop(&mut self) {
        let mut inner = self
            .scheduler
            .inner
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        inner.live_agents.remove(&self.id);
        drop(inner);
        self.scheduler.notify_change();
    }
}
