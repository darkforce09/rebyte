//! Unit tests for daemon job-kind classification (`is_fast_or_readonly_kind`).

use serde_json::json;

use super::is_fast_or_readonly_kind;

#[test]
fn is_fast_or_readonly_kind_allows_only_selftest_and_readonly_claims() {
    assert!(is_fast_or_readonly_kind(
        "verify",
        &json!({ "selftest": true })
    ));
    assert!(!is_fast_or_readonly_kind(
        "verify",
        &json!({ "selftest": false })
    ));
    assert!(!is_fast_or_readonly_kind("verify", &json!({})));

    assert!(is_fast_or_readonly_kind(
        "claim",
        &json!({ "action": "list" })
    ));
    assert!(is_fast_or_readonly_kind(
        "claim",
        &json!({ "action": "free" })
    ));
    assert!(!is_fast_or_readonly_kind(
        "claim",
        &json!({ "action": "add" })
    ));
    assert!(!is_fast_or_readonly_kind(
        "claim",
        &json!({ "action": "drop" })
    ));
    assert!(!is_fast_or_readonly_kind("claim", &json!({})));
}

#[test]
fn mutating_job_kinds_always_serialize_as_heavy() {
    for (kind, params) in [
        ("cache_refresh", json!({})),
        ("waive", json!({ "action": "inspect" })),
        ("waive", json!({ "action": "sign" })),
        ("waive", json!({ "action": "revoke" })),
        ("worktree_remove", json!({ "target_worktree": "wt-a" })),
        ("run", json!({ "names": ["demo"] })),
        ("agent", json!({ "names": ["demo"] })),
        ("sweep", json!({ "phase": "p1" })),
        ("library", json!({ "names": ["demo"] })),
        ("generate", json!({ "names": ["demo"] })),
        ("split", json!({ "names": ["demo"] })),
        ("embed_backfill", json!({})),
        ("test_hold", json!({ "steps": 1 })),
        ("unknown_kind", json!({})),
    ] {
        assert!(
            !is_fast_or_readonly_kind(kind, &params),
            "expected `{kind}` ({params}) to serialize as heavy"
        );
    }
}

#[test]
fn resume_changes_jobs_and_replaces_a_model_with_a_ladder() {
    let params = json!({
        "names": ["audio"], "functions": [], "states": [], "band": null, "min_bytes": null,
        "max_bytes": null, "limit": null, "ladder": null, "model": "claude/sonnet:low",
        "tries": 2, "from_step": 1, "agent": false, "agent_budget": null, "jobs": 1,
        "unit_jobs": 1, "hours": null, "token_budget": null, "commit": false,
    });
    let changed = super::changed_params("run", &params, Some(2), Some("claude")).unwrap();
    assert_eq!(changed["jobs"], 2);
    assert_eq!(changed["ladder"], "claude");
    assert!(changed["model"].is_null() && changed["tries"].is_null());
    assert!(super::changed_params("run", &params, Some(0), None).is_err());
    assert!(super::changed_params("run", &params, None, Some("no-such-ladder")).is_err());
    assert!(super::changed_params("verify", &json!({}), Some(2), None).is_err());
}
