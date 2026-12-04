//! Run/job option structs, intra-unit resumed session state, synchronous [`EventBus`],
//! and per-class [`HeaderCoordinator`].

mod event_bus;
mod header_coordinator;
mod options;
mod resumed_session;
pub(super) mod yield_queue;

pub(in crate::systems::model_loop) use event_bus::publish_event;
pub use event_bus::{EventBus, EventSubscriber, LoopEvent, global_event_bus};
pub(in crate::systems::model_loop) use header_coordinator::verify_header_dependents;
pub use header_coordinator::{
    HeaderCoordinator, find_header_dependents, global_header_coordinator,
};
pub use options::{Job, JobOptions, PriorSummaries, RunArgs, RunOptions};
pub(super) use resumed_session::{
    ResumedSession, WarmReuseKind, WarmSessionLimits, bump_worker_warm_epoch, match_warm_session,
    next_warm_session, store_worker_warm_session, take_worker_warm_session, warm_session_limits,
};
pub(super) use yield_queue::{effective_unit_jobs, sort_units_by_yield};
