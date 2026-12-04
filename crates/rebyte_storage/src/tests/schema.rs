//! Schema pragmas, 4-DB table/index placement, CHECK constraints, JSON columns,
//! savepoint transactions, and disposable `cache.db` self-healing tests.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use rusqlite::params;

use super::fixtures::sample_unit;
use crate::core::schema::{HISTORY_SCHEMA_VERSION, REBUILDABLE_SCHEMA_VERSION};
use crate::*;

fn schema_tables(db: &Database, schema_name: &str) -> Vec<String> {
    let sql = format!(
        "SELECT name FROM {schema_name}.sqlite_master
         WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name"
    );
    let mut stmt = db.conn.prepare(&sql).unwrap();
    stmt.query_map([], |r| r.get(0))
        .unwrap()
        .map(|r| r.unwrap())
        .collect()
}

fn schema_indexes(db: &Database, schema_name: &str) -> Vec<String> {
    let sql = format!(
        "SELECT name FROM {schema_name}.sqlite_master
         WHERE type = 'index' AND name NOT LIKE 'sqlite_%' ORDER BY name"
    );
    let mut stmt = db.conn.prepare(&sql).unwrap();
    stmt.query_map([], |r| r.get(0))
        .unwrap()
        .map(|r| r.unwrap())
        .collect()
}

#[test]
fn schema_pragmas_split_tables_indexes_and_check_constraints() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("state.db");
    let db = Database::open_rw(&db_path).unwrap();

    assert!(dir.path().join("state.db").is_file());
    assert!(dir.path().join("telemetry.db").is_file());
    assert!(dir.path().join("cache.db").is_file());

    let journal: String = db
        .conn
        .query_row("PRAGMA main.journal_mode;", [], |r| r.get(0))
        .unwrap();
    assert_eq!(journal.to_lowercase(), "wal");
    let fk: i64 = db
        .conn
        .query_row("PRAGMA foreign_keys;", [], |r| r.get(0))
        .unwrap();
    assert_eq!(fk, 1);
    let busy: i64 = db
        .conn
        .query_row("PRAGMA busy_timeout;", [], |r| r.get(0))
        .unwrap();
    assert_eq!(busy, 5000);
    assert_eq!(
        db.meta().history_schema_version().unwrap(),
        HISTORY_SCHEMA_VERSION
    );
    assert_eq!(
        db.meta().rebuildable_schema_version().unwrap(),
        REBUILDABLE_SCHEMA_VERSION
    );

    // 1. `state.db` (`main`): meta, worktrees, ops, and 10 log_* tables ONLY.
    assert_eq!(
        schema_tables(&db, "main"),
        vec![
            "log_bugs",
            "log_claims",
            "log_config",
            "log_data_states",
            "log_functions",
            "log_peers",
            "log_pins",
            "log_units",
            "log_verdicts",
            "log_waivers",
            "meta",
            "ops",
            "worktrees",
        ]
    );

    // 2. `telemetry.db` (`telemetry`): jobs, calls, traces, and telemetry_meta ONLY.
    assert_eq!(
        schema_tables(&db, "telemetry"),
        vec![
            "call_trace",
            "calls",
            "jobs",
            "telemetry_meta",
            "trace_blobs",
        ]
    );
    // Redundant prefix indexes `idx_calls_addr` and `idx_calls_worktree` are absent.
    let telem_idx = schema_indexes(&db, "telemetry");
    assert!(!telem_idx.iter().any(|n| n == "idx_calls_addr"));
    assert!(!telem_idx.iter().any(|n| n == "idx_calls_worktree"));
    for required in [
        "idx_jobs_active",
        "idx_jobs_state",
        "idx_jobs_worktree",
        "idx_calls_job",
        "idx_calls_addr_time",
        "idx_calls_worktree_time",
        "idx_call_trace_sha",
    ] {
        assert!(
            telem_idx.iter().any(|n| n == required),
            "missing telemetry index {required}"
        );
    }

    // 3. `cache.db` (`cache`): disposable checkout & workstation caches ONLY.
    assert_eq!(
        schema_tables(&db, "cache"),
        vec![
            "c2_reports",
            "c2_symbols",
            "c2_traces",
            "cache_meta",
            "cache_stamps",
            "canonical_signatures",
            "claims",
            "compiler_insights",
            "corpus_features",
            "embeddings",
            "functions",
            "gemini_quota",
            "kuna_cache",
            "obj_cache_index",
            "skipped_addrs",
            "source_hashes",
            "undname",
            "units",
            "verdicts",
            "waivers",
            "work_queue",
        ]
    );
    // Redundant prefix indexes `idx_functions_unit` and `idx_verdicts_addr` are absent.
    let cache_idx = schema_indexes(&db, "cache");
    assert!(!cache_idx.iter().any(|n| n == "idx_functions_unit"));
    assert!(!cache_idx.iter().any(|n| n == "idx_verdicts_addr"));
    for required in [
        "idx_units_dirty",
        "idx_units_class",
        "idx_units_stem",
        "idx_functions_area_state",
        "idx_functions_state_bytes",
        "idx_functions_ui",
        "idx_verdicts_checker",
        "idx_verdicts_addr_time",
        "idx_embeddings_model_dim",
    ] {
        assert!(
            cache_idx.iter().any(|n| n == required),
            "missing cache index {required}"
        );
    }

    // CHECK constraints reject invalid job and function states.
    let bad_job = db.conn.execute(
        "INSERT INTO telemetry.jobs (worktree, checkout_path, kind, state, params_json, created_at)
         VALUES ('main', '/repo', 'verify', 'bogus', '{}', 1)",
        [],
    );
    assert!(bad_job.is_err());

    db.conn
        .execute(
            "INSERT INTO cache.units (worktree, area, stem, class_name) VALUES ('main', 'a', 'B', 'B')",
            [],
        )
        .unwrap();
    let bad_fn = db.conn.execute(
        "INSERT INTO cache.functions (worktree, address, area, stem, bytes, state)
         VALUES ('main', 100, 'a', 'B', 10, 'invalid_state')",
        [],
    );
    assert!(bad_fn.is_err());

    // Read-only open enforces query_only = ON across all attached schemas.
    let ro = Database::open_ro(&db_path).unwrap();
    assert!(ro.is_read_only());
    assert!(ro.meta().set("k", "v").is_err());
    assert!(ro.undname().upsert("?a", "a").is_err());
    assert_eq!(
        ro.meta().history_schema_version().unwrap(),
        HISTORY_SCHEMA_VERSION
    );
}

#[test]
fn deleting_cache_db_self_heals_without_losing_state_or_telemetry() {
    let dir = tempfile::tempdir().unwrap();
    let state_path = dir.path().join("state.db");
    let cache_path = dir.path().join("cache.db");

    {
        let db = Database::open_rw(&state_path).unwrap();
        let key = PeerKey::generate().unwrap();
        db.oplog()
            .append(&key, 1, OpBody::PeerGenesis { name: "Sam".into() })
            .unwrap();
        db.calls()
            .insert(&CallRecord {
                logged_at: 100,
                worktree: "main".into(),
                class: "Foo".into(),
                level: "L1".into(),
                model: "sonnet".into(),
                outcome: "identical".into(),
                ..CallRecord::default()
            })
            .unwrap();
        db.undname().upsert("?foo@@YAXXZ", "void foo()").unwrap();
        db.checkpoint_truncate().unwrap();
    }

    // Wipe `cache.db` completely; `open_ro` reports missing so freshness guard triggers `open_rw`.
    std::fs::remove_file(&cache_path).unwrap();
    assert!(Database::open_ro(&state_path).is_err());

    let reopened = Database::open_rw(&state_path).unwrap();
    assert!(cache_path.is_file());
    assert_eq!(reopened.oplog().op_count().unwrap(), 1);
    assert_eq!(reopened.calls().count().unwrap(), 1);
    assert!(reopened.undname().get("?foo@@YAXXZ").unwrap().is_none());
    // Cache schema is fully operational again.
    reopened
        .undname()
        .upsert("?bar@@YAXXZ", "void bar()")
        .unwrap();
    assert_eq!(
        reopened.undname().get("?bar@@YAXXZ").unwrap().as_deref(),
        Some("void bar()")
    );
}

#[test]
fn json_extract_and_json_each_work_on_all_json_text_columns() {
    let db = Database::open_in_memory().unwrap();
    let job_id = db
        .jobs()
        .insert(&NewJob {
            worktree: "main".to_string(),
            checkout_path: "/repo".to_string(),
            kind: "run".to_string(),
            state: JobState::Queued,
            params_json: r#"{"area":"ai-brain","max_bytes":150}"#.to_string(),
            created_at: 100,
            app_pid: None,
        })
        .unwrap();
    let area: String = db
        .conn
        .query_row(
            "SELECT json_extract(params_json, '$.area') FROM telemetry.jobs WHERE id = ?1",
            params![job_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(area, "ai-brain");

    let unit = sample_unit();
    db.units().upsert_doc("main", &unit, false, 100).unwrap();
    let first_waiver: String = db
        .conn
        .query_row(
            "SELECT json_extract(waiver_json, '$[0]') FROM cache.functions WHERE worktree = 'main' AND address = ?1",
            params![0x1413ac8e0i64],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(first_waiver, "0x1413aca67");

    db.waivers()
        .replace(
            "main",
            &[WaiverRecord {
                address: 0x1413ac8e0,
                unit: "ai-brain/SuppressCache".to_string(),
                instructions: vec![0x1413aca6b, 0x1413aca67],
                signer: "Sam".to_string(),
                date: "2026-11-20".to_string(),
                reason: "unreachable".to_string(),
            }],
        )
        .unwrap();
    let waived_count: i64 = db
        .conn
        .query_row(
            "SELECT COUNT(*) FROM cache.waivers, json_each(cache.waivers.instructions_json) WHERE cache.waivers.address = ?1",
            params![0x1413ac8e0i64],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(waived_count, 2);

    let mut statuses = BTreeMap::new();
    statuses.insert("ok".to_string(), 5000);
    db.verdicts()
        .upsert(&VerdictRecord {
            fingerprint: "fp-1".to_string(),
            address: 0x1413ac8e0,
            checker_digest: "chk-1".to_string(),
            verdict: "equivalent".to_string(),
            seed: 0,
            runs: 5000,
            skipped: 0,
            coverage: 1.0,
            missed_total: 0,
            stopped: "done".to_string(),
            seconds: 1.25,
            signature: "void()".to_string(),
            detail: vec!["all seeds matched".to_string()],
            missed: vec![],
            statuses,
            divergence_json: Some(r#"{"first_difference":"none"}"#.to_string()),
            created_at: 200,
        })
        .unwrap();
    let ok_runs: i64 = db
        .conn
        .query_row(
            "SELECT json_extract(statuses_json, '$.ok') FROM cache.verdicts WHERE fingerprint = 'fp-1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(ok_runs, 5000);
    assert_eq!(db.verdicts().get("fp-1").unwrap().unwrap().runs, 5000);

    db.corpus_features()
        .upsert(&CorpusFeatureRecord {
            address: 0x1413ac8e0,
            area: "ai-brain".to_string(),
            unit_name: "SuppressCache".to_string(),
            size: 236,
            source_sha256: "abc".to_string(),
            cpp_code: "void f() {}".to_string(),
            is_ctor_vftable: false,
            is_multi_vftable: false,
            has_virtual_call: true,
            has_float_sse: true,
            has_interlocked: false,
            has_string_or_alloc: false,
            has_autoarray: true,
            has_global_dat: false,
            has_dllimport: false,
            returns_this_or_ptr: false,
            callees: vec![0x140001000, 0x140002000],
            field_offsets: vec![0x10, 0x28],
        })
        .unwrap();
    let second_offset: i64 = db
        .conn
        .query_row(
            "SELECT json_extract(field_offsets_json, '$[1]') FROM cache.corpus_features WHERE address = ?1",
            params![0x1413ac8e0i64],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(second_offset, 0x28);
    assert_eq!(
        db.corpus_features()
            .get(0x1413ac8e0)
            .unwrap()
            .unwrap()
            .callees,
        vec![0x140001000, 0x140002000]
    );
}

#[test]
fn nested_savepoint_transactions_and_panic_rollback_leave_connection_clean() {
    let db = Database::open_in_memory().unwrap();

    db.with_transaction(|outer| {
        outer.meta().set("outer_key", "kept")?;
        let inner_err: Result<()> = outer.with_transaction(|inner| {
            inner.meta().set("inner_rolled_back", "gone")?;
            Err(Error::InvalidArgument("abort savepoint".to_string()))
        });
        assert!(inner_err.is_err());

        outer.with_transaction(|inner| inner.meta().set("inner_committed", "kept"))?;
        Ok(())
    })
    .unwrap();

    assert_eq!(db.meta().get("outer_key").unwrap().as_deref(), Some("kept"));
    assert_eq!(
        db.meta().get("inner_committed").unwrap().as_deref(),
        Some("kept")
    );
    assert!(db.meta().get("inner_rolled_back").unwrap().is_none());

    let panic_top = catch_unwind(AssertUnwindSafe(|| {
        let _ = db.with_transaction(|tx| -> Result<()> {
            tx.meta().set("panicked_top", "must_not_persist")?;
            panic!("boom top-level");
        });
    }));
    assert!(panic_top.is_err());
    assert!(db.meta().get("panicked_top").unwrap().is_none());

    db.with_transaction(|outer| {
        outer.meta().set("outer_after_panic", "ok")?;
        let panic_nested = catch_unwind(AssertUnwindSafe(|| {
            let _ = outer.with_transaction(|inner| -> Result<()> {
                inner.meta().set("panicked_nested", "must_not_persist")?;
                panic!("boom nested");
            });
        }));
        assert!(panic_nested.is_err());
        Ok(())
    })
    .unwrap();

    assert_eq!(
        db.meta().get("outer_after_panic").unwrap().as_deref(),
        Some("ok")
    );
    assert!(db.meta().get("panicked_nested").unwrap().is_none());
}
