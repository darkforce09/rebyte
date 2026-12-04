//! Shared emulation-thread runner and active check tracking.

use std::sync::atomic::{AtomicUsize, Ordering};

pub(super) static ACTIVE_VERDICTS: AtomicUsize = AtomicUsize::new(0);

pub(super) struct ActiveGuard;

impl ActiveGuard {
    pub(super) fn enter() -> Self {
        ACTIVE_VERDICTS.fetch_add(1, Ordering::Relaxed);
        Self
    }
}

impl Drop for ActiveGuard {
    fn drop(&mut self) {
        ACTIVE_VERDICTS.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Executes `f` inside the global scheduler's shared emulation thread pool without ever
/// triggering `in_worker_cross` work-stealing on an outer Rayon worker thread.
pub(super) fn run_on_emulation_threads<R: Send>(f: impl FnOnce() -> R + Send) -> R {
    crate::runtime::slot_scheduler::run_on_emulation_threads(f)
}
