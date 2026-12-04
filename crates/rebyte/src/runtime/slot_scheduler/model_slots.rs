//! Process-wide cap on model calls in flight per quota group, shared by every job of the
//! daemon: a call waits for a free slot of its group when the profile's `max_concurrent` is
//! reached, and gives up when its job is asked to stop.

use std::collections::BTreeMap;
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;

/// How often a waiting call re-checks for a stop request.
const STOP_POLL: Duration = Duration::from_millis(200);

#[derive(Default)]
struct Slots {
    in_flight: Mutex<BTreeMap<String, usize>>,
    freed: Condvar,
}

fn slots() -> &'static Slots {
    static SLOTS: OnceLock<Slots> = OnceLock::new();
    SLOTS.get_or_init(Slots::default)
}

/// One model call's slot in its quota group; dropping it frees the slot.
#[derive(Debug)]
pub struct ModelCallPermit {
    group: String,
}

impl Drop for ModelCallPermit {
    fn drop(&mut self) {
        let slots = slots();
        let mut in_flight = slots
            .in_flight
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        if let Some(count) = in_flight.get_mut(&self.group) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                in_flight.remove(&self.group);
            }
        }
        drop(in_flight);
        slots.freed.notify_all();
    }
}

/// Takes a call slot of `group`, waiting while `cap` calls of the group are in flight (`None`
/// waits never). Returns `None` when `stopped` turns true while waiting.
pub fn acquire_model_call(
    group: &str,
    cap: Option<usize>,
    stopped: impl Fn() -> bool,
) -> Option<ModelCallPermit> {
    let slots = slots();
    let mut in_flight = slots
        .in_flight
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let mut announced = false;
    loop {
        let used = in_flight.get(group).copied().unwrap_or(0);
        if cap.is_none_or(|cap| used < cap.max(1)) {
            *in_flight.entry(group.to_string()).or_default() += 1;
            return Some(ModelCallPermit {
                group: group.to_string(),
            });
        }
        if stopped() {
            return None;
        }
        if !announced {
            announced = true;
            rebyte_core::job_context::emit_debug(format!(
                "{group}: waiting for a call slot ({used} of {} in flight)",
                cap.unwrap_or(0)
            ));
        }
        in_flight = slots
            .freed
            .wait_timeout(in_flight, STOP_POLL)
            .unwrap_or_else(|err| err.into_inner())
            .0;
    }
}

/// Model calls of `group` in flight now.
pub fn model_calls_in_flight(group: &str) -> usize {
    slots()
        .in_flight
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .get(group)
        .copied()
        .unwrap_or(0)
}
