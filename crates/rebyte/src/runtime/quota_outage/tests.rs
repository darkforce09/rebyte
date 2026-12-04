//! Unit tests for the in-memory caller-pool quota outage guard.

use super::*;

#[test]
fn caller_pool_outage_preserves_original_reason() {
    let pool = "test-pool-preserve-reason";
    clear_caller_pool_outage(Some(pool));
    trip_caller_pool_outage(pool, "first reason: quota hit".to_string());
    trip_caller_pool_outage(pool, "second reason: overwrite".to_string());
    assert_eq!(
        pool_outage_reason(pool).as_deref(),
        Some("first reason: quota hit")
    );
    assert!(
        list_caller_pool_outages()
            .iter()
            .any(|(p, r)| p == pool && r == "first reason: quota hit")
    );
    clear_caller_pool_outage(Some(pool));
    assert!(pool_outage_reason(pool).is_none());
}
