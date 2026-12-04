//! Lossless 4-DB split migration tests: legacy monolithic `rebyte.db` (+ `trace.db`) and
//! legacy v1 `ghidra.db` migrating cleanly into `state.db`, `telemetry.db`, `cache.db`, and
//! `analysis.db` with stale worktree pruning, row-count verification, and zero legacy mutation.

use rusqlite::{Connection, params};

use crate::components::caches::embeddings::encode_f32_le;
use crate::*;

#[test]
fn migrate_legacy_rebyte_and_trace_preserves_all_data_and_prunes_dead_worktrees() {
    let dir = tempfile::tempdir().unwrap();
    let main_checkout = dir.path().join("checkout_main");
    let live_wt = dir.path().join("checkout_live");
    std::fs::create_dir_all(&main_checkout).unwrap();
    std::fs::create_dir_all(&live_wt).unwrap();
    let dead_wt = dir.path().join("checkout_deleted");

    let legacy_rebyte = dir.path().join("rebyte.db");
    let legacy_trace = dir.path().join("trace.db");

    // Create a signed op in a temporary in-memory DB so we can plant exact real Ed25519 bytes
    // into our synthetic legacy monolithic `rebyte.db`.
    let key = PeerKey::generate().unwrap();
    let op_bytes = {
        let mem = Database::open_in_memory().unwrap();
        let op1 = mem
            .oplog()
            .append(&key, 10, OpBody::PeerGenesis { name: "Sam".into() })
            .unwrap();
        let op2 = mem
            .oplog()
            .append(
                &key,
                11,
                OpBody::PinSet {
                    name: "export".into(),
                    digest: "deadbeef".into(),
                },
            )
            .unwrap();
        vec![op1, op2]
    };

    // Build a realistic legacy single-file `rebyte.db` (including zombie tables and stale worktree).
    {
        let conn = Connection::open(&legacy_rebyte).unwrap();
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
             CREATE TABLE worktrees (
                 worktree TEXT PRIMARY KEY, checkout_path TEXT NOT NULL, branch TEXT NOT NULL DEFAULT '',
                 git_head TEXT NOT NULL DEFAULT '', registered_at INTEGER NOT NULL, last_seen_at INTEGER NOT NULL
             ) WITHOUT ROWID;
             CREATE TABLE ops (
                 author BLOB NOT NULL, seq INTEGER NOT NULL, hlc INTEGER NOT NULL,
                 kind TEXT NOT NULL, body BLOB NOT NULL, signature BLOB NOT NULL,
                 accepted INTEGER NOT NULL DEFAULT 1, reason TEXT NOT NULL DEFAULT '',
                 PRIMARY KEY (author, seq)
             );
             CREATE TABLE jobs (
                 id INTEGER PRIMARY KEY AUTOINCREMENT, worktree TEXT NOT NULL, checkout_path TEXT NOT NULL,
                 kind TEXT NOT NULL, state TEXT NOT NULL, params_json TEXT NOT NULL, created_at INTEGER NOT NULL,
                 started_at INTEGER, finished_at INTEGER, app_pid INTEGER, exit_code INTEGER,
                 summary TEXT NOT NULL DEFAULT '', error_text TEXT NOT NULL DEFAULT ''
             );
             CREATE TABLE calls (
                 id INTEGER PRIMARY KEY AUTOINCREMENT, logged_at INTEGER NOT NULL DEFAULT 0,
                 worktree TEXT NOT NULL DEFAULT '', job_id INTEGER, class TEXT NOT NULL,
                 address INTEGER, address_text TEXT NOT NULL DEFAULT '', bytes INTEGER,
                 level TEXT NOT NULL, try_no INTEGER, model TEXT NOT NULL,
                 input_tokens INTEGER, output_tokens INTEGER, cache_read_tokens INTEGER,
                 cache_write_tokens INTEGER, cost_usd REAL, model_seconds REAL, check_seconds REAL,
                 outcome TEXT NOT NULL, identical_bytes INTEGER, unit_bytes INTEGER, runs INTEGER, coverage REAL
             );
             CREATE TABLE units (
                 worktree TEXT NOT NULL, area TEXT NOT NULL, stem TEXT NOT NULL,
                 class_name TEXT NOT NULL, dirty_export INTEGER NOT NULL DEFAULT 0, updated_at INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY (worktree, area, stem)
             ) WITHOUT ROWID;
             CREATE TABLE functions (
                 worktree TEXT NOT NULL, address INTEGER NOT NULL, area TEXT NOT NULL, stem TEXT NOT NULL,
                 bytes INTEGER NOT NULL, state TEXT NOT NULL, source TEXT NOT NULL DEFAULT '',
                 symbol TEXT NOT NULL DEFAULT '', flags TEXT NOT NULL DEFAULT '',
                 waiver_json TEXT NOT NULL DEFAULT '[]', updated_at INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY (worktree, address)
             ) WITHOUT ROWID;
             CREATE TABLE verdicts (
                 fingerprint TEXT PRIMARY KEY, address INTEGER NOT NULL, checker_digest TEXT NOT NULL,
                 verdict TEXT NOT NULL, seed INTEGER NOT NULL, runs INTEGER NOT NULL, skipped INTEGER NOT NULL,
                 coverage REAL NOT NULL, missed_total INTEGER NOT NULL, stopped TEXT NOT NULL,
                 seconds REAL NOT NULL, signature TEXT NOT NULL, detail_json TEXT NOT NULL,
                 missed_json TEXT NOT NULL, statuses_json TEXT NOT NULL, divergence_json TEXT,
                 created_at INTEGER NOT NULL
             );
             CREATE TABLE undname (decorated TEXT PRIMARY KEY, undecorated TEXT NOT NULL) WITHOUT ROWID;
             CREATE TABLE embeddings (
                 model TEXT NOT NULL, address INTEGER NOT NULL, dim INTEGER NOT NULL,
                 text_sha256 TEXT NOT NULL, vector_blob BLOB NOT NULL, updated_at INTEGER NOT NULL,
                 PRIMARY KEY (model, address)
             );
             CREATE TABLE sync_manifest (worktree TEXT PRIMARY KEY, rel_path TEXT NOT NULL);
             INSERT INTO meta VALUES ('history_schema_version', '1');
             INSERT INTO meta VALUES ('rebuildable_schema_version', '1');
             INSERT INTO meta VALUES ('schema_opt_version', '5');
             INSERT INTO meta VALUES ('app_idle_timeout_secs', '180');
             INSERT INTO sync_manifest VALUES ('main', 'stale');",
        )
        .unwrap();

        for op in &op_bytes {
            conn.execute(
                "INSERT INTO ops (author, seq, hlc, kind, body, signature, accepted, reason)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, '')",
                params![
                    op.author.0.as_slice(),
                    op.seq as i64,
                    op.hlc.0 as i64,
                    op.body.kind(),
                    crate::oplog::encode_value(&op.body).unwrap(),
                    op.signature.as_slice(),
                ],
            )
            .unwrap();
        }
        for (wt, path) in [
            ("main", main_checkout.to_string_lossy().into_owned()),
            ("live-wt", live_wt.to_string_lossy().into_owned()),
            ("dead-wt", dead_wt.to_string_lossy().into_owned()),
        ] {
            conn.execute(
                "INSERT INTO worktrees (worktree, checkout_path, branch, git_head, registered_at, last_seen_at)
                 VALUES (?1, ?2, 'b', 'abc', 1, 2)",
                params![wt, path],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO units (worktree, area, stem, class_name, dirty_export, updated_at)
                 VALUES (?1, 'uav', 'Pilot', 'Pilot', 0, 5)",
                params![wt],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO functions (worktree, address, area, stem, bytes, state)
                 VALUES (?1, ?2, 'uav', 'Pilot', 32, 'open')",
                params![wt, 0x140001000i64],
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO jobs (worktree, checkout_path, kind, state, params_json, created_at)
             VALUES ('main', ?1, 'run', 'done', '{}', 50)",
            params![main_checkout.to_string_lossy().as_ref()],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO calls (logged_at, worktree, job_id, class, address, address_text, level, model, outcome)
             VALUES (99, 'main', 1, 'Pilot', ?1, '0x140001000', 'L1', 'sonnet', 'identical')",
            params![0x140001000i64],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO verdicts (
                fingerprint, address, checker_digest, verdict, seed, runs, skipped,
                coverage, missed_total, stopped, seconds, signature,
                detail_json, missed_json, statuses_json, divergence_json, created_at
             ) VALUES ('fp-leg', ?1, 'chk', 'equivalent', 7, 5000, 0, 1.0, 0, 'done', 0.2, 'void()', '[]', '[]', '{}', NULL, 10)",
            params![0x140001000i64],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO undname VALUES ('?x@@YAXXZ', 'void x(void)')",
            [],
        )
        .unwrap();
        let vec_blob = encode_f32_le(&[1.0, 0.5]);
        conn.execute(
            "INSERT INTO embeddings VALUES ('m', ?1, 2, 'sha', ?2, 12)",
            params![0x140001000i64, vec_blob],
        )
        .unwrap();
    }

    // Populate legacy separate `trace.db`.
    {
        let tconn = Connection::open(&legacy_trace).unwrap();
        tconn
            .execute_batch(
                "CREATE TABLE trace_blobs (sha256 TEXT PRIMARY KEY, bytes BLOB NOT NULL);
                 CREATE TABLE call_trace (call_id INTEGER NOT NULL, kind TEXT NOT NULL, sha256 TEXT NOT NULL, PRIMARY KEY (call_id, kind));
                 INSERT INTO trace_blobs VALUES ('abc', X'68656c6c6f');
                 INSERT INTO call_trace VALUES (1, 'prompt', 'abc');",
            )
            .unwrap();
    }

    let state_db = dir.path().join("state.db");
    let report = migrate_legacy_to_split(&legacy_rebyte, Some(&legacy_trace), &state_db).unwrap();
    assert_eq!(report.ops_copied, 2);
    assert_eq!(report.jobs_copied, 1);
    assert_eq!(report.calls_copied, 1);
    assert_eq!(report.trace_blobs_copied, 1);
    assert_eq!(report.trace_links_copied, 1);
    assert_eq!(report.verdicts_copied, 1);
    assert_eq!(report.worktrees_kept, 2);
    assert_eq!(report.worktrees_pruned, 1);

    // Originals remain untouched on disk as backups.
    assert!(legacy_rebyte.is_file());
    assert!(legacy_trace.is_file());

    let db = Database::open_ro(&state_db).unwrap();
    // Oplog and replayed `log_*` match 100%.
    assert_eq!(db.oplog().op_count().unwrap(), 2);
    assert_eq!(
        db.oplog().pins().unwrap(),
        vec![("export".to_string(), "deadbeef".to_string())]
    );
    assert_eq!(db.meta().app_idle_timeout_secs().unwrap(), 180);

    // Live worktrees kept; dead worktree pruned cleanly.
    let wts: Vec<String> = db
        .worktrees()
        .list()
        .unwrap()
        .into_iter()
        .map(|w| w.worktree)
        .collect();
    assert_eq!(wts, vec!["live-wt", "main"]);
    assert!(
        db.units()
            .load_doc("dead-wt", "uav", "Pilot")
            .unwrap()
            .is_none()
    );
    assert!(
        db.units()
            .load_doc("main", "uav", "Pilot")
            .unwrap()
            .is_some()
    );
    assert!(
        db.units()
            .load_doc("live-wt", "uav", "Pilot")
            .unwrap()
            .is_some()
    );

    // Telemetry + traces + caches all migrated losslessly.
    assert_eq!(db.jobs().get(1).unwrap().unwrap().kind, "run");
    assert_eq!(db.calls().get(1).unwrap().unwrap().class, "Pilot");
    assert_eq!(
        db.traces().text(1, TraceKind::Prompt).unwrap(),
        Some(b"hello".to_vec())
    );
    assert_eq!(db.verdicts().get("fp-leg").unwrap().unwrap().runs, 5000);
    assert_eq!(
        db.undname().get("?x@@YAXXZ").unwrap().as_deref(),
        Some("void x(void)")
    );
    assert_eq!(
        db.embeddings()
            .get("m", 0x140001000)
            .unwrap()
            .unwrap()
            .vector,
        vec![1.0, 0.5]
    );
}

#[test]
fn migrate_legacy_v1_ghidra_db_splits_pseudoc_and_adds_vtable_fn_index() {
    let dir = tempfile::tempdir().unwrap();
    let legacy_ghidra = dir.path().join("ghidra.db");
    {
        let conn = Connection::open(&legacy_ghidra).unwrap();
        conn.execute_batch(
            "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
             CREATE TABLE functions (
                 address INTEGER PRIMARY KEY, rva INTEGER NOT NULL, name TEXT NOT NULL,
                 bytes INTEGER NOT NULL, owner TEXT NOT NULL DEFAULT '', attribution TEXT NOT NULL DEFAULT '',
                 file TEXT NOT NULL DEFAULT '', status TEXT NOT NULL DEFAULT '',
                 callers_count INTEGER NOT NULL DEFAULT 0, pseudo_c TEXT NOT NULL DEFAULT ''
             );
             CREATE TABLE callees (caller_address INTEGER NOT NULL, callee_address INTEGER NOT NULL, PRIMARY KEY (caller_address, callee_address)) WITHOUT ROWID;
             CREATE TABLE vtables (id INTEGER PRIMARY KEY AUTOINCREMENT, class_name TEXT NOT NULL, vftable_va INTEGER NOT NULL, vftable_rva INTEGER NOT NULL, this_offset INTEGER NOT NULL);
             CREATE TABLE vtable_slots (vtable_id INTEGER NOT NULL, slot INTEGER NOT NULL, function_va INTEGER NOT NULL, function_rva INTEGER NOT NULL, function TEXT NOT NULL, PRIMARY KEY (vtable_id, slot)) WITHOUT ROWID;
             CREATE TABLE rtti_classes (class_name TEXT PRIMARY KEY, type_descriptor_va INTEGER NOT NULL, num_bases INTEGER NOT NULL, direct_bases TEXT NOT NULL DEFAULT '', ancestors INTEGER NOT NULL, vftables_summary TEXT NOT NULL DEFAULT '', attributed_functions INTEGER NOT NULL, file TEXT NOT NULL DEFAULT '') WITHOUT ROWID;
             CREATE TABLE rtti_tree (line_no INTEGER PRIMARY KEY, indent INTEGER NOT NULL, text TEXT NOT NULL);
             CREATE TABLE data_references (function_va INTEGER NOT NULL, referrer_va INTEGER NOT NULL, PRIMARY KEY (function_va, referrer_va)) WITHOUT ROWID;
             INSERT INTO meta VALUES ('ghidra_schema_version', '1');
             INSERT INTO meta VALUES ('ghidra_sha256', 'pin_abc');
             INSERT INTO functions VALUES (5368713216, 4096, 'FUN_140001000', 16, 'Foo', '', 'classes/Foo.c', '', 2, 'void FUN_140001000() { return; }');
             INSERT INTO vtables (class_name, vftable_va, vftable_rva, this_offset) VALUES ('Foo', 5368778752, 69632, 0);
             INSERT INTO vtable_slots VALUES (1, 0, 5368713216, 4096, 'FUN_140001000');",
        )
        .unwrap();
    }

    // Legacy v1 `ghidra.db` still readable directly via fallback!
    {
        let legacy_ro = Database::open_ghidra_ro(&legacy_ghidra).unwrap();
        assert_eq!(
            legacy_ro.ghidra().pseudo_c(0x140001000).unwrap().as_deref(),
            Some("void FUN_140001000() { return; }")
        );
    }

    let analysis_db = dir.path().join("analysis.db");
    migrate_ghidra_to_analysis(&legacy_ghidra, &analysis_db).unwrap();
    // Legacy v1 lacked `strings.tsv`, so migration stamps v2 (prompting `rebyte setup` to build
    // full v3 with `strings.tsv`) while still populating RTTI/pseudo-C mined tables immediately.
    assert!(!ghidra_db_matches_pin(&analysis_db, "pin_abc").unwrap());

    let ro = Database::open_ghidra_ro(&analysis_db).unwrap();
    let f = ro.ghidra().function(0x140001000).unwrap().unwrap();
    assert_eq!(f.name, "FUN_140001000");
    assert_eq!(f.pseudo_c, "void FUN_140001000() { return; }");
    assert!(ro.ghidra().function_metrics(0x140001000).unwrap().is_some());
    assert_eq!(
        ro.ghidra().pseudo_c(0x140001000).unwrap().as_deref(),
        Some("void FUN_140001000() { return; }")
    );
    let idx: Option<String> = ro
        .conn
        .query_row(
            "SELECT name FROM ghidra.sqlite_master WHERE type = 'index' AND name = 'idx_export_vtable_slots_fn'",
            [],
            |r| r.get(0),
        )
        .ok();
    assert_eq!(idx.as_deref(), Some("idx_export_vtable_slots_fn"));
}
