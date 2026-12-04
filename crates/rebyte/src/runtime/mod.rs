//! Shared process-wide infrastructure: fair slot scheduling, resilient worker pools, caller outage guards, and scoped git helpers.

pub mod git;
pub mod quota_outage;
pub mod slot_scheduler;
#[cfg(test)]
pub(crate) mod test_support;
pub mod worker_pool;
