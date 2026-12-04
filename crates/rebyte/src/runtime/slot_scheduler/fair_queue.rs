//! Round-robin fair permit queue across worktree sessions with per-waiter baton wakeups.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// Per-waiter baton wakeup handle allocated only when a caller enters the contended wait queue.
#[derive(Debug)]
pub(super) struct WaitHandle {
    notified: Mutex<bool>,
    cv: Condvar,
}

impl WaitHandle {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self {
            notified: Mutex::new(false),
            cv: Condvar::new(),
        })
    }

    pub(super) fn notify(&self) {
        let mut flag = self.notified.lock().unwrap_or_else(|err| err.into_inner());
        *flag = true;
        drop(flag);
        self.cv.notify_one();
    }

    /// Waits up to `timeout` for a baton wakeup, consuming any pending notification.
    pub(super) fn wait_timeout(&self, timeout: Duration) {
        let mut flag = self.notified.lock().unwrap_or_else(|err| err.into_inner());
        if *flag {
            *flag = false;
            return;
        }
        let (mut next, _) = self
            .cv
            .wait_timeout(flag, timeout)
            .unwrap_or_else(|err| err.into_inner());
        *next = false;
    }
}

#[derive(Debug)]
struct QueuedWaiter {
    ticket: u64,
    waiter: Arc<WaitHandle>,
}

/// Round-robin fair permit pool across worktree sessions.
#[derive(Debug)]
pub(super) struct FairPool {
    pub(super) used: usize,
    next_ticket: u64,
    queues: BTreeMap<String, VecDeque<QueuedWaiter>>,
    ring: VecDeque<String>,
}

impl FairPool {
    pub(super) fn new() -> Self {
        Self {
            used: 0,
            next_ticket: 1,
            queues: BTreeMap::new(),
            ring: VecDeque::new(),
        }
    }

    /// Returns `true` when zero callers are queued so an uncontended acquisition can skip allocation.
    pub(super) fn has_no_waiters(&self) -> bool {
        self.ring.is_empty()
    }

    /// Claims `slots` directly on the uncontended fast path without touching the wait queues.
    pub(super) fn take_uncontended(&mut self, slots: usize) {
        self.used += slots;
    }

    pub(super) fn enqueue(&mut self, worktree: &str, waiter: Arc<WaitHandle>) -> u64 {
        let ticket = self.next_ticket;
        self.next_ticket += 1;
        let q = self.queues.entry(worktree.to_string()).or_default();
        let was_empty = q.is_empty();
        q.push_back(QueuedWaiter { ticket, waiter });
        if was_empty && !self.ring.iter().any(|w| w == worktree) {
            self.ring.push_back(worktree.to_string());
        }
        ticket
    }

    fn remove_ticket(&mut self, worktree: &str, ticket: u64) {
        if let Some(q) = self.queues.get_mut(worktree) {
            q.retain(|entry| entry.ticket != ticket);
            if q.is_empty() {
                self.queues.remove(worktree);
                self.ring.retain(|w| w != worktree);
            }
        }
    }

    /// Removes a cancelled waiter and wakes the new round-robin head waiter.
    pub(super) fn cancel_ticket(&mut self, worktree: &str, ticket: u64) {
        self.remove_ticket(worktree, ticket);
        self.wake_front();
    }

    pub(super) fn is_front(&self, worktree: &str, ticket: u64) -> bool {
        self.ring.front().is_some_and(|w| w == worktree)
            && self
                .queues
                .get(worktree)
                .and_then(|q| q.front().map(|entry| entry.ticket))
                == Some(ticket)
    }

    /// Pops `ticket` from the head of `worktree`'s queue and rotates `worktree` to the back
    /// of the fair round-robin ring if it still has queued waiters.
    pub(super) fn grant_front(&mut self, worktree: &str, ticket: u64, slots: usize) {
        if let Some(front_wt) = self.ring.pop_front()
            && let Some(q) = self.queues.get_mut(&front_wt)
        {
            if q.front().is_some_and(|entry| entry.ticket == ticket) {
                q.pop_front();
            } else {
                q.retain(|entry| entry.ticket != ticket);
            }
            if q.is_empty() {
                self.queues.remove(&front_wt);
            } else {
                self.ring.push_back(front_wt);
            }
        } else {
            self.remove_ticket(worktree, ticket);
        }
        self.used += slots;
    }

    pub(super) fn release(&mut self, slots: usize) {
        self.used = self.used.saturating_sub(slots);
    }

    /// Wakes only the exact round-robin head waiter, if any.
    pub(super) fn wake_front(&self) {
        if let Some(front_wt) = self.ring.front()
            && let Some(entry) = self.queues.get(front_wt).and_then(VecDeque::front)
        {
            entry.waiter.notify();
        }
    }

    /// Wakes every queued waiter in this pool (e.g., on `--now` stop or pause).
    pub(super) fn wake_all(&self) {
        for q in self.queues.values() {
            for entry in q {
                entry.waiter.notify();
            }
        }
    }

    #[cfg(test)]
    pub(super) fn waiter_count(&self) -> usize {
        self.queues.values().map(VecDeque::len).sum()
    }
}
