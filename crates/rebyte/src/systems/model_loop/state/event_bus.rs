//! Synchronous lifecycle [`EventBus`] for model-loop side effects and observability.
//!
//! Subscribers observe [`LoopEvent::FunctionAccepted`], [`LoopEvent::HeaderUpdated`], and
//! [`LoopEvent::AttemptFinished`] inline on the emitting worker thread without spawning detached
//! background tasks or introducing hidden state mutations.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock, RwLock};

/// Typed model-loop lifecycle events published on [`EventBus`].
#[derive(Debug, Clone, PartialEq)]
pub enum LoopEvent {
    /// One function passed verification and was committed to its unit source/oplog.
    FunctionAccepted {
        area: String,
        stem: String,
        address: u64,
        outcome: String,
        header_changed: bool,
    },
    /// A class header was updated on disk while committing a function.
    HeaderUpdated {
        area: String,
        stem: String,
        path: PathBuf,
        changed_by: u64,
    },
    /// One model attempt completed verification or failed before/during build.
    AttemptFinished {
        area: String,
        stem: String,
        address: u64,
        stage: String,
        attempt: u64,
        outcome: String,
        match_pct: Option<f64>,
    },
}

/// Synchronous listener registered with an [`EventBus`].
pub trait EventSubscriber: Send + Sync {
    fn on_event(&self, event: &LoopEvent);
}

/// Thread-safe synchronous pub-sub bus for model-loop lifecycle events.
#[derive(Default)]
pub struct EventBus {
    subscribers: RwLock<Vec<Arc<dyn EventSubscriber>>>,
}

impl EventBus {
    /// Creates an empty isolated [`EventBus`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a subscriber to receive all subsequent published events in subscription order.
    pub fn subscribe(&self, subscriber: Arc<dyn EventSubscriber>) {
        let mut guard = self
            .subscribers
            .write()
            .unwrap_or_else(|err| err.into_inner());
        guard.push(subscriber);
    }

    /// Delivers `event` synchronously to every registered subscriber.
    pub fn publish(&self, event: &LoopEvent) {
        let snapshot: Vec<Arc<dyn EventSubscriber>> = self
            .subscribers
            .read()
            .unwrap_or_else(|err| err.into_inner())
            .clone();
        for sub in snapshot {
            sub.on_event(event);
        }
    }

    /// Number of currently registered subscribers.
    pub fn subscriber_count(&self) -> usize {
        self.subscribers
            .read()
            .unwrap_or_else(|err| err.into_inner())
            .len()
    }
}

static GLOBAL_BUS: OnceLock<EventBus> = OnceLock::new();

/// Returns the process-wide synchronous [`EventBus`] used by model-loop runners.
pub fn global_event_bus() -> &'static EventBus {
    GLOBAL_BUS.get_or_init(EventBus::new)
}

/// Convenience helper publishing `event` onto [`global_event_bus`].
pub(in crate::systems::model_loop) fn publish_event(event: LoopEvent) {
    global_event_bus().publish(&event);
}
