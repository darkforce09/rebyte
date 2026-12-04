//! Unit tests for strictly ephemeral `cache.compiler_insights` CRUD, ranking, JSON encoding,
//! zero `state.db::ops` writes, and disposable `cache.db` self-healing.

use crate::{CompilerInsightRecord, Database};

fn sample_insight(
    pattern_key: &str,
    divergence_kind: &str,
    support_count: u64,
    confidence: f64,
    addrs: Vec<u64>,
) -> CompilerInsightRecord {
    CompilerInsightRecord {
        id: None,
        pattern_key: pattern_key.to_string(),
        divergence_kind: divergence_kind.to_string(),
        msvc_pattern: format!("pattern for {pattern_key}"),
        fix_hint: format!("fix hint for {pattern_key}"),
        support_count,
        confidence,
        example_addrs: addrs,
        updated_at: 1_700_000_000,
    }
}

#[test]
fn compiler_insights_crud_ranking_and_zero_oplog_writes() {
    let db = Database::open_in_memory().unwrap();
    assert_eq!(db.compiler_insights().count().unwrap(), 0);
    assert_eq!(db.oplog().op_count().unwrap(), 0);

    let r1 = sample_insight(
        "signed_vs_unsigned_cmp",
        "differs",
        4,
        0.8,
        vec![0x140001000, 0x140002000],
    );
    let r2 = sample_insight(
        "noinline_tail_call",
        "breaks-accepted",
        7,
        0.95,
        vec![0x140003000],
    );
    let r3 = sample_insight(
        "float_fp_fast_order",
        "return",
        4,
        0.9,
        vec![0x140004000, 0x140005000],
    );

    let id1 = db.compiler_insights().upsert(&r1).unwrap();
    assert!(id1 > 0);
    let id2 = db.compiler_insights().upsert(&r2).unwrap();
    assert!(id2 > id1);
    db.compiler_insights().upsert(&r3).unwrap();

    assert_eq!(db.compiler_insights().count().unwrap(), 3);
    // Strict Law 2 / ephemeral cache guarantee: zero writes to `state.db::ops`.
    assert_eq!(db.oplog().op_count().unwrap(), 0);

    // Ranked by `support_count DESC, confidence DESC, pattern_key ASC`.
    let listed = db.compiler_insights().list(None).unwrap();
    let keys: Vec<&str> = listed.iter().map(|r| r.pattern_key.as_str()).collect();
    assert_eq!(
        keys,
        vec![
            "noinline_tail_call",
            "float_fp_fast_order",
            "signed_vs_unsigned_cmp",
        ]
    );
    assert_eq!(db.compiler_insights().list(Some(2)).unwrap().len(), 2);

    // Upsert on existing `pattern_key` updates in place without creating duplicates.
    let mut updated = r1.clone();
    updated.support_count = 9;
    updated.confidence = 0.92;
    updated.example_addrs.push(0x140006000);
    let updated_id = db.compiler_insights().upsert(&updated).unwrap();
    assert_eq!(updated_id, id1);
    assert_eq!(db.compiler_insights().count().unwrap(), 3);

    let fetched = db
        .compiler_insights()
        .get("signed_vs_unsigned_cmp")
        .unwrap()
        .expect("updated insight");
    assert_eq!(fetched.support_count, 9);
    assert_eq!(
        fetched.example_addrs,
        vec![0x140001000, 0x140002000, 0x140006000]
    );

    // Divergence filter returns matching entries only.
    let by_div = db
        .compiler_insights()
        .list_for_divergence("return", 5)
        .unwrap();
    assert_eq!(by_div.len(), 1);
    assert_eq!(by_div[0].pattern_key, "float_fp_fast_order");

    // `example_addrs_json` is queryable via SQLite JSON functions.
    let first_addr: String = db
        .conn
        .query_row(
            "SELECT json_extract(example_addrs_json, '$[0]')
             FROM cache.compiler_insights WHERE pattern_key = 'signed_vs_unsigned_cmp'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(first_addr, "0x140001000");

    // Delete & replace_all & clear.
    assert!(db.compiler_insights().delete("noinline_tail_call").unwrap());
    assert!(!db.compiler_insights().delete("noinline_tail_call").unwrap());
    assert_eq!(db.compiler_insights().count().unwrap(), 2);

    let replaced = db
        .compiler_insights()
        .replace_all(&[sample_insight(
            "struct_field_offset",
            "write",
            3,
            0.75,
            vec![0x140007000],
        )])
        .unwrap();
    assert_eq!(replaced, 1);
    assert_eq!(db.compiler_insights().count().unwrap(), 1);
    assert!(
        db.compiler_insights()
            .get("struct_field_offset")
            .unwrap()
            .is_some()
    );

    let cleared = db.compiler_insights().clear().unwrap();
    assert_eq!(cleared, 1);
    assert_eq!(db.compiler_insights().count().unwrap(), 0);
    assert_eq!(db.oplog().op_count().unwrap(), 0);
}

#[test]
fn compiler_insights_is_disposable_in_cache_db_only() {
    let dir = tempfile::tempdir().unwrap();
    let state_path = dir.path().join("state.db");
    let cache_path = dir.path().join("cache.db");

    {
        let db = Database::open_rw(&state_path).unwrap();
        db.compiler_insights()
            .upsert(&sample_insight(
                "pointer_aliasing_hoist",
                "write",
                5,
                0.85,
                vec![0x140008000],
            ))
            .unwrap();
        assert_eq!(db.oplog().op_count().unwrap(), 0);
        db.checkpoint_truncate().unwrap();
    }

    // Deleting `cache.db` drops only disposable cache tables and self-heals on reopen.
    std::fs::remove_file(&cache_path).unwrap();
    let reopened = Database::open_rw(&state_path).unwrap();
    assert_eq!(reopened.compiler_insights().count().unwrap(), 0);
    assert_eq!(reopened.oplog().op_count().unwrap(), 0);
}
