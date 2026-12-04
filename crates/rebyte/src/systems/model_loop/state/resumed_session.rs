//! Session reused across sibling functions of one unit (and optionally across consecutive units
//! on the same worker thread), with limits resolved from the model profile.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::engines::llm::catalog::{Profile, WarmSession};

/// Resolved warm-session limits from a model's [`Profile`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::systems::model_loop) struct WarmSessionLimits {
    pub(in crate::systems::model_loop) max_functions: usize,
    pub(in crate::systems::model_loop) idle_ttl_secs: u64,
    pub(in crate::systems::model_loop) cross_unit: bool,
    pub(in crate::systems::model_loop) max_context_tokens: u64,
}

/// How an active [`ResumedSession`] matches the next target function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::systems::model_loop) enum WarmReuseKind {
    /// Same `(area, stem)` with unchanged class header: compact intra-unit continuation prompt.
    SameUnit,
    /// Different unit on the same worker thread: `# Switching Unit` prompt omitting `# Rules`
    /// and `# engine/engine.h` while keeping the provider's cached harness prefix warm.
    CrossUnit,
}

pub(in crate::systems::model_loop) struct ResumedSession {
    pub(in crate::systems::model_loop) session_id: String,
    pub(in crate::systems::model_loop) model: String,
    pub(in crate::systems::model_loop) unit_key: (String, String),
    pub(in crate::systems::model_loop) fns_completed: usize,
    pub(in crate::systems::model_loop) last_turn_context_tokens: u64,
    pub(in crate::systems::model_loop) header_snapshot: String,
    pub(in crate::systems::model_loop) last_fn_accepted: bool,
    pub(in crate::systems::model_loop) last_used: Instant,
}

/// Resolves warm-session limits from `profile.warm_session`.
pub(in crate::systems::model_loop) fn warm_session_limits(profile: &Profile) -> WarmSessionLimits {
    match profile.warm_session {
        WarmSession::Reuse {
            max_functions,
            idle_ttl_secs,
            cross_unit,
            max_context_tokens,
        } => WarmSessionLimits {
            max_functions: max_functions as usize,
            idle_ttl_secs,
            cross_unit,
            max_context_tokens,
        },
        WarmSession::Off => WarmSessionLimits {
            max_functions: 0,
            idle_ttl_secs: 0,
            cross_unit: false,
            max_context_tokens: 0,
        },
    }
}

/// Checks whether `warm` may be reused for `(model, area, stem, raw_header)` under `limits`.
pub(in crate::systems::model_loop) fn match_warm_session(
    warm: &ResumedSession,
    limits: WarmSessionLimits,
    model: &str,
    area: &str,
    stem: &str,
    raw_header: &str,
) -> Option<WarmReuseKind> {
    if limits.max_functions == 0
        || warm.model != model
        || warm.fns_completed >= limits.max_functions
        || warm.last_used.elapsed() >= Duration::from_secs(limits.idle_ttl_secs)
    {
        return None;
    }
    if limits.max_context_tokens > 0 && warm.last_turn_context_tokens >= limits.max_context_tokens {
        return None;
    }
    let same_unit = warm.unit_key.0 == area && warm.unit_key.1 == stem;
    if same_unit {
        if raw_header.trim() == warm.header_snapshot.trim() {
            return Some(WarmReuseKind::SameUnit);
        }
        return limits.cross_unit.then_some(WarmReuseKind::CrossUnit);
    }
    limits.cross_unit.then_some(WarmReuseKind::CrossUnit)
}

/// Builds the carried [`ResumedSession`] after a completed attempt (accepted or cleanly failed
/// within a single-step wave), or `None` if warm reuse should rotate (budget exhausted, context
/// cap reached, escalation step, or >2 attempts).
#[allow(clippy::too_many_arguments)]
pub(in crate::systems::model_loop) fn next_warm_session(
    reuses_warm: bool,
    step_idx: usize,
    attempt: u64,
    prev_warm_fns: usize,
    last_turn_context_tokens: u64,
    limits: WarmSessionLimits,
    session_id: Option<&str>,
    model: &str,
    area: &str,
    stem: &str,
    header_snapshot: String,
    last_fn_accepted: bool,
) -> Option<ResumedSession> {
    let within_ctx =
        limits.max_context_tokens == 0 || last_turn_context_tokens < limits.max_context_tokens;
    let sid = session_id?;
    if !reuses_warm
        || step_idx != 0
        || attempt > 2
        || limits.max_functions == 0
        || !within_ctx
        || prev_warm_fns + 1 >= limits.max_functions
    {
        return None;
    }
    Some(ResumedSession {
        session_id: sid.to_string(),
        model: model.to_string(),
        unit_key: (area.to_string(), stem.to_string()),
        fns_completed: prev_warm_fns + 1,
        last_turn_context_tokens,
        header_snapshot,
        last_fn_accepted,
        last_used: Instant::now(),
    })
}

static WORKER_WARM_EPOCH: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static WORKER_WARM_SLOT: RefCell<Option<(u64, ResumedSession)>> = const { RefCell::new(None) };
}

/// Invalidates every thread-local cross-unit warm session across all worker threads
/// (called between staged waves and at pass boundaries).
pub(in crate::systems::model_loop) fn bump_worker_warm_epoch() {
    WORKER_WARM_EPOCH.fetch_add(1, Ordering::AcqRel);
    WORKER_WARM_SLOT.with(|slot| {
        *slot.borrow_mut() = None;
    });
}

/// Takes any live cross-unit warm session carried on the current worker thread for the active pass.
pub(in crate::systems::model_loop) fn take_worker_warm_session() -> Option<ResumedSession> {
    let epoch = WORKER_WARM_EPOCH.load(Ordering::Acquire);
    WORKER_WARM_SLOT.with(|slot| {
        let entry = slot.borrow_mut().take()?;
        (entry.0 == epoch).then_some(entry.1)
    })
}

/// Stores `session` on the current worker thread for cross-unit carry to the next unit,
/// or clears the slot if `session` is `None`.
pub(in crate::systems::model_loop) fn store_worker_warm_session(session: Option<ResumedSession>) {
    let epoch = WORKER_WARM_EPOCH.load(Ordering::Acquire);
    WORKER_WARM_SLOT.with(|slot| {
        *slot.borrow_mut() = session.map(|s| (epoch, s));
    });
}
