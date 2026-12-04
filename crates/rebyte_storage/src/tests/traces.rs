//! Tests for `telemetry.db` traces: blob deduplication, same-transaction writes with
//! `telemetry.calls`, pruning, filtered call listings, and additive history v1 -> v2 upgrade.

use crate::*;

fn call(logged_at: i64, provider: &str, outcome: &str) -> CallRecord {
    CallRecord {
        logged_at,
        worktree: "main".to_string(),
        class: "Thing".to_string(),
        address: Some(0x140001000),
        level: "L1".to_string(),
        model: "sonnet".to_string(),
        outcome: outcome.to_string(),
        provider: Some(provider.to_string()),
        accepted: Some(outcome == "identical"),
        ..CallRecord::default()
    }
}

fn traced_db(dir: &tempfile::TempDir) -> Database {
    Database::open_rw(&dir.path().join("state.db")).unwrap()
}

#[test]
fn repeated_texts_are_stored_once() {
    let dir = tempfile::tempdir().unwrap();
    let db = traced_db(&dir);
    for prompt in ["first page", "retry page"] {
        db.calls()
            .insert_with_trace(
                &call(10, "claude", "differs"),
                &[
                    TraceText::new(TraceKind::System, "shared system"),
                    TraceText::new(TraceKind::Prompt, prompt),
                ],
            )
            .unwrap();
    }
    let counts = db.traces().counts().unwrap();
    assert_eq!(counts.links, 4);
    assert_eq!(counts.blobs, 3);
    let second = db.calls().max_id().unwrap();
    assert_eq!(
        db.traces().text(second, TraceKind::Prompt).unwrap(),
        Some(b"retry page".to_vec())
    );
    assert_eq!(
        db.traces().text(second, TraceKind::System).unwrap(),
        Some(b"shared system".to_vec())
    );
}

#[test]
fn trace_rows_roll_back_with_their_call_row() {
    let dir = tempfile::tempdir().unwrap();
    let db = traced_db(&dir);
    let result: Result<()> = db.with_transaction(|db| {
        db.calls().insert_with_trace(
            &call(10, "claude", "no-build"),
            &[TraceText::new(TraceKind::Feedback, "error C2065")],
        )?;
        Err(Error::InvalidArgument("abort".into()))
    });
    assert!(result.is_err());
    assert_eq!(db.calls().count().unwrap(), 0);
    assert_eq!(db.traces().counts().unwrap(), TraceCounts::default());
}

#[test]
fn in_memory_database_supports_traced_call_inserts() {
    let db = Database::open_in_memory().unwrap();
    assert!(db.has_trace().unwrap());
    let id = db
        .calls()
        .insert_with_trace(
            &call(10, "claude", "differs"),
            &[TraceText::new(TraceKind::Prompt, "page")],
        )
        .unwrap();
    assert_eq!(db.calls().count().unwrap(), 1);
    assert_eq!(
        db.traces().text(id, TraceKind::Prompt).unwrap(),
        Some(b"page".to_vec())
    );
}

#[test]
fn prune_drops_old_links_and_unreferenced_blobs_only() {
    let dir = tempfile::tempdir().unwrap();
    let db = traced_db(&dir);
    db.calls()
        .insert_with_trace(
            &call(100, "claude", "differs"),
            &[
                TraceText::new(TraceKind::System, "shared"),
                TraceText::new(TraceKind::Prompt, "old page"),
            ],
        )
        .unwrap();
    let new_id = db
        .calls()
        .insert_with_trace(
            &call(500, "claude", "identical"),
            &[
                TraceText::new(TraceKind::System, "shared"),
                TraceText::new(TraceKind::Prompt, "new page"),
            ],
        )
        .unwrap();
    let removed = db.traces().prune_before(200).unwrap();
    assert_eq!(removed.links, 2);
    assert_eq!(removed.blobs, 1);
    assert_eq!(db.traces().for_call(new_id).unwrap().len(), 2);
    assert_eq!(db.calls().count().unwrap(), 2);
}

#[test]
fn filtered_listing_combines_conditions_and_keeps_newest_under_limit() {
    let db = Database::open_in_memory().unwrap();
    for (at, provider, outcome) in [
        (1, "claude", "differs"),
        (2, "agy", "differs"),
        (3, "claude", "identical"),
        (4, "claude", "differs"),
    ] {
        db.calls().insert(&call(at, provider, outcome)).unwrap();
    }
    let filter = CallFilter {
        provider: Some("claude".to_string()),
        outcome: Some("differs".to_string()),
        ..CallFilter::default()
    };
    let rows = db.calls().list_filtered(&filter).unwrap();
    assert_eq!(
        rows.iter().map(|r| r.logged_at).collect::<Vec<_>>(),
        vec![1, 4]
    );
    let newest = db
        .calls()
        .list_filtered(&CallFilter {
            limit: Some(2),
            since: Some(2),
            ..CallFilter::default()
        })
        .unwrap();
    assert_eq!(
        newest.iter().map(|r| r.logged_at).collect::<Vec<_>>(),
        vec![3, 4]
    );
    assert_eq!(rows[0].accepted, Some(false));
}

#[test]
fn history_v1_telemetry_db_gains_the_tuning_columns_with_null_old_rows() {
    let dir = tempfile::tempdir().unwrap();
    let state_path = dir.path().join("state.db");
    let telem_path = dir.path().join("telemetry.db");
    {
        let conn = rusqlite::Connection::open(&telem_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE telemetry_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
             INSERT INTO telemetry_meta VALUES ('history_schema_version', '1');
             CREATE TABLE jobs (
                 id INTEGER PRIMARY KEY AUTOINCREMENT, worktree TEXT NOT NULL,
                 checkout_path TEXT NOT NULL, kind TEXT NOT NULL, state TEXT NOT NULL,
                 params_json TEXT NOT NULL, created_at INTEGER NOT NULL, started_at INTEGER,
                 finished_at INTEGER, app_pid INTEGER, exit_code INTEGER,
                 summary TEXT NOT NULL DEFAULT '', error_text TEXT NOT NULL DEFAULT '');
             CREATE TABLE calls (
                 id INTEGER PRIMARY KEY AUTOINCREMENT, logged_at INTEGER NOT NULL DEFAULT 0,
                 worktree TEXT NOT NULL DEFAULT '', job_id INTEGER, class TEXT NOT NULL,
                 address INTEGER, address_text TEXT NOT NULL DEFAULT '', bytes INTEGER,
                 level TEXT NOT NULL, try_no INTEGER, model TEXT NOT NULL, input_tokens INTEGER,
                 output_tokens INTEGER, cache_read_tokens INTEGER, cache_write_tokens INTEGER,
                 cost_usd REAL, model_seconds REAL, check_seconds REAL, outcome TEXT NOT NULL,
                 identical_bytes INTEGER, unit_bytes INTEGER, runs INTEGER, coverage REAL);
             INSERT INTO jobs (worktree, checkout_path, kind, state, params_json, created_at)
                 VALUES ('main', '/repo', 'run', 'done', '{}', 1);
             INSERT INTO calls (class, level, model, outcome) VALUES ('Old', 'L1', 'sonnet', 'differs');",
        )
        .unwrap();
    }
    let db = Database::open_rw(&state_path).unwrap();
    let expected_v = crate::core::schema::HISTORY_SCHEMA_VERSION;
    assert_eq!(db.meta().history_schema_version().unwrap(), expected_v);
    assert!(
        dir.path()
            .join(format!("telemetry.db.pre-v{expected_v}.bak"))
            .is_file()
    );
    let old = db.calls().get(1).unwrap().unwrap();
    assert_eq!(old.class, "Old");
    assert_eq!(old.provider, None);
    assert_eq!(old.accepted, None);
    assert_eq!(old.context_providers_json, None);
    assert_eq!(old.match_pct, None);
    assert_eq!(old.difficulty, None);
    assert_eq!(old.diff_summary_json, None);
    assert_eq!(db.jobs().get(1).unwrap().unwrap().build_id, None);
    db.jobs().set_build_id(1, "abc").unwrap();
    assert_eq!(
        db.jobs().get(1).unwrap().unwrap().build_id.as_deref(),
        Some("abc")
    );
}
