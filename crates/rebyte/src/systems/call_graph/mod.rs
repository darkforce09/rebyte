//! Global call-graph readiness, iterative Tarjan SCC cycle condensation, difficulty-weighted
//! priority ranking, and strictly ephemeral `cache.work_queue` scheduling.

mod queue;
mod tarjan;

#[cfg(test)]
mod tests;

pub use queue::{
    CACHE_META_LAST_GENERATOR_DIGEST, DEFAULT_BATCH_SIZE, DigestContext, QueueOrderHint,
    UnitQueueScore, build_work_queue_rows, build_work_queue_rows_with_digests, level_summaries,
    order_unit_candidates, ready_rows, refresh_work_queue, refresh_work_queue_at, requeued_rows,
    stamp_generator_digest, summarize_unit_scores,
};
pub use tarjan::{CondensedGraph, condense_call_graph};
