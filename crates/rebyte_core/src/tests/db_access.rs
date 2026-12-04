use std::sync::{Arc, Barrier};

use rebyte_storage::{Database, FunctionState};

use super::fixtures::{create_temp_checkout, log_unit_fixture, sample_unit_doc};
use crate::resources::context::CoreContext;
use crate::resources::db_access::{
    DbContext, StorageOverrides, ensure_export_db_migrated, ensure_fresh_at,
    ensure_rebyte_db_migrated, ensure_trace_db_migrated, log_cache, open_ro_fresh_at,
};
use crate::resources::workspace::{
    Workspace, export_db_path_for, legacy_workstation_for, rebyte_db_path_for, trace_db_path_for,
};

#[test]
fn freshness_guard_caches_the_log_and_keeps_unrecorded_edits() {
    let dir = create_temp_checkout();
    let root = dir.path();
    let db_path = rebyte_db_path_for(root);
    let unit = sample_unit_doc("ai-brain", "SuppressCache", 0x1413ab8ac);
    log_unit_fixture(root, &db_path, &unit);

    // 1. First freshness check caches the logged class.
    let summary = ensure_fresh_at(root, &db_path, "main").unwrap();
    assert_eq!(summary.units_written, 1);

    // 2. Second freshness check does nothing (clean).
    let summary = ensure_fresh_at(root, &db_path, "main").unwrap();
    assert_eq!(summary.units_written, 0);

    // 3. Single-open RO fast path reads the clean DB directly.
    let ro = open_ro_fresh_at(root, &db_path, "main").unwrap();
    let loaded = ro
        .units()
        .load_doc("main", "ai-brain", "SuppressCache")
        .unwrap()
        .unwrap();
    assert_eq!(loaded.rows.len(), 1);
    assert_eq!(loaded.rows[0].address, 0x1413ab8ac);
    drop(ro);

    // 4. An unrecorded edit survives a refresh, then reaches another checkout once recorded.
    let rw = Database::open_rw(&db_path).unwrap();
    rw.units()
        .update_function_state(
            "main",
            0x1413ab8ac,
            FunctionState::Identical,
            "",
            "",
            "",
            &[],
            100,
        )
        .unwrap();
    log_cache::refresh(&rw, "main", root).unwrap();
    let state = |db: &Database, worktree: &str| {
        db.units()
            .load_doc(worktree, "ai-brain", "SuppressCache")
            .unwrap()
            .unwrap()
            .rows[0]
            .state
    };
    assert_eq!(state(&rw, "main"), FunctionState::Identical);
    assert_eq!(log_cache::record_dirty_units(&rw, "main", root).unwrap(), 1);
    drop(rw);
    ensure_fresh_at(root, &db_path, "other").unwrap();
    let ro = open_ro_fresh_at(root, &db_path, "other").unwrap();
    assert_eq!(state(&ro, "other"), FunctionState::Identical);
}

#[test]
fn cold_start_concurrent_threads_serialize_without_sqlite_busy() {
    let dir = create_temp_checkout();
    let root = dir.path().to_path_buf();
    let db_path = rebyte_db_path_for(&root);
    let unit = sample_unit_doc("ai-brain", "SuppressCache", 0x1413ab8ac);
    log_unit_fixture(&root, &db_path, &unit);

    let ctx = DbContext::new(StorageOverrides {
        db_path: Some(db_path.clone()),
        ..Default::default()
    });
    assert!(ctx.is_standalone());
    assert!(!ctx.ipc_freshness_enabled());

    let barrier = Arc::new(Barrier::new(6));
    let mut handles = Vec::with_capacity(6);
    for idx in 0..6usize {
        let ctx_t = ctx.clone();
        let root_t = root.clone();
        let db_t = db_path.clone();
        let barrier_t = Arc::clone(&barrier);
        handles.push(std::thread::spawn(move || {
            barrier_t.wait();
            if idx.is_multiple_of(2) {
                let db = ctx_t
                    .open_ro_fresh_at(&root_t, &db_t, "main")
                    .expect("concurrent open_ro_fresh_at must not hit SQLITE_BUSY");
                let (units, fns) = db.units().count_units_and_functions("main").unwrap();
                assert_eq!((units, fns), (1, 1));
            } else {
                let summary = ctx_t
                    .ensure_fresh_at(&root_t, &db_t, "main")
                    .expect("concurrent ensure_fresh_at must not hit SQLITE_BUSY");
                assert!(summary.units_written <= 1);
                let db = ctx_t.open_ro_fresh_at(&root_t, &db_t, "main").unwrap();
                let doc = db
                    .units()
                    .load_doc("main", "ai-brain", "SuppressCache")
                    .unwrap()
                    .unwrap();
                assert_eq!(doc.rows[0].address, 0x1413ab8ac);
            }
        }));
    }
    for handle in handles {
        handle.join().expect("worker thread panicked");
    }
}

#[test]
fn core_context_delegates_workspace_and_isolated_db_operations() {
    let dir = create_temp_checkout();
    let unit = sample_unit_doc("uav", "UavController", 0x140001000);
    let custom_db = dir.path().join("isolated.db");
    log_unit_fixture(dir.path(), &custom_db, &unit);

    let ws = Workspace::for_root(dir.path());
    let db = DbContext::new(StorageOverrides {
        db_path: Some(custom_db.clone()),
        worktree: Some("custom-wt".to_string()),
        ..Default::default()
    });
    let ctx = CoreContext::with(ws, db);

    assert_eq!(ctx.root(), ctx.workspace().root());
    assert_eq!(ctx.worktree(), "custom-wt");
    assert_eq!(ctx.db_path(), custom_db);

    let summary = ctx.ensure_fresh().unwrap();
    assert_eq!(summary.units_written, 1);

    let updated = ctx
        .write_db(|rw, wt| {
            assert_eq!(wt, "custom-wt");
            rw.units().update_function_state(
                wt,
                0x140001000,
                FunctionState::Equivalent,
                "",
                "",
                "",
                &[],
                42,
            )?;
            Ok(true)
        })
        .unwrap();
    assert!(updated);

    let ro = ctx.open_ro_fresh().unwrap();
    let doc = ro
        .units()
        .load_doc("custom-wt", "uav", "UavController")
        .unwrap()
        .unwrap();
    assert_eq!(doc.rows[0].state, FunctionState::Equivalent);
    assert!(ctx.open_ghidra_ro().is_err());
}

#[test]
fn legacy_dbs_migrate_non_destructively_including_wal_and_fail_closed_on_legacy_daemon() {
    let dir = create_temp_checkout();
    let root = dir.path();
    let legacy_db_dir = legacy_workstation_for(root).join("rebyte").join("db");
    let legacy_rebyte = legacy_db_dir.join("rebyte.db");
    let legacy_ghidra = legacy_db_dir.join("ghidra.db");

    // Populate legacy `.workstation/rebyte/db/rebyte.db` in WAL mode with signed ops.
    {
        let rw = Database::open_rw(&legacy_rebyte).unwrap();
        let key = rebyte_storage::PeerKey::generate().unwrap();
        rw.oplog()
            .append(
                &key,
                1,
                rebyte_storage::OpBody::PeerGenesis { name: "Sam".into() },
            )
            .unwrap();
        rw.oplog()
            .append(
                &key,
                2,
                rebyte_storage::OpBody::PinSet {
                    name: "export".into(),
                    digest: "pin-1".into(),
                },
            )
            .unwrap();
        rw.checkpoint_truncate().unwrap();
    }
    // Build a valid synthetic export DB at `legacy_ghidra`.
    let synth_export = dir.path().join("synth_export");
    std::fs::create_dir_all(synth_export.join("classes")).unwrap();
    std::fs::write(
        synth_export.join("functions.tsv"),
        "rva\tname\tbytes\towner\tattribution\tfile\tstatus\n0x1000\tFUN_140001000\t16\tLegacyClass\t\tclasses/LegacyClass.c\t\n",
    )
    .unwrap();
    std::fs::write(
        synth_export.join("classes/LegacyClass.c"),
        "// ---- FUN_140001000 | VA 0x140001000 | 16 B ----\nvoid FUN_140001000() {}\n",
    )
    .unwrap();
    std::fs::write(
        synth_export.join("callgraph-functions.tsv"),
        "rva\tcallers\tcallee_rvas\n",
    )
    .unwrap();
    std::fs::write(
        synth_export.join("vtables.tsv"),
        "class\tvftable_rva\tthis_offset\tslot\tfunction_rva\tfunction\n",
    )
    .unwrap();
    std::fs::write(
        synth_export.join("rtti-classes.tsv"),
        "class\ttype_descriptor_rva\tnum_bases\tdirect_bases\tancestors\tvftables\tattributed_functions\tfile\n",
    )
    .unwrap();
    std::fs::write(synth_export.join("rtti-tree.txt"), "").unwrap();
    std::fs::write(
        synth_export.join("data-references.tsv"),
        "function_rva\treferrer_rva\n",
    )
    .unwrap();
    rebyte_storage::build_ghidra_db(&synth_export, &legacy_ghidra, "pin-1", 0x140000000).unwrap();

    // Active legacy nested daemon lock must cause migration to fail closed without creating target DBs.
    let legacy_lock_path = crate::daemon_ipc::daemon_files::legacy_rebyte_app_lock_path_for(root);
    std::fs::create_dir_all(legacy_lock_path.parent().unwrap()).unwrap();
    let lock_file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&legacy_lock_path)
        .unwrap();
    lock_file.lock().unwrap();
    let err = ensure_rebyte_db_migrated(root)
        .expect_err("active legacy daemon lock must block migration");
    assert!(err.to_string().contains("daemon.lock"), "{err}");
    assert!(!rebyte_db_path_for(root).exists());
    lock_file.unlock().unwrap();
    drop(lock_file);

    // Once legacy daemon stops, migration builds `state.db`, `telemetry.db`, `cache.db`, and `analysis.db`.
    assert!(ensure_rebyte_db_migrated(root).unwrap());
    assert!(!ensure_trace_db_migrated(root).unwrap());
    assert!(ensure_export_db_migrated(root).unwrap());
    // Subsequent calls are idempotent no-ops.
    assert!(!ensure_rebyte_db_migrated(root).unwrap());
    assert!(!ensure_trace_db_migrated(root).unwrap());
    assert!(!ensure_export_db_migrated(root).unwrap());

    // Original files remain untouched as backups.
    assert!(legacy_rebyte.is_file());
    assert!(legacy_ghidra.is_file());

    let migrated = Database::open_ro(&rebyte_db_path_for(root)).unwrap();
    assert_eq!(migrated.oplog().op_count().unwrap(), 2);
    assert_eq!(
        migrated.oplog().pins().unwrap(),
        vec![("export".to_string(), "pin-1".to_string())]
    );
    assert!(trace_db_path_for(root).is_file());
    assert!(crate::resources::workspace::cache_db_path_for(root).is_file());
    let analysis = Database::open_ghidra_ro(&export_db_path_for(root)).unwrap();
    assert_eq!(
        analysis
            .ghidra()
            .pseudo_c(0x140001000)
            .unwrap()
            .as_deref()
            .map(|s| s.contains("FUN_140001000")),
        Some(true)
    );
    drop(migrated);
}

#[test]
fn log_cache_projects_absent_branch_sources_as_open_and_tracks_stale_reviews() {
    let dir = create_temp_checkout();
    let main_root = dir.path();
    let branch_dir = create_temp_checkout();
    let branch_root = branch_dir.path();
    let db_path = rebyte_db_path_for(main_root);

    // Copy peer key so both checkouts share the same signed oplog DB.
    let unit = rebyte_storage::UnitDoc {
        area: "unreached".to_string(),
        stem: "free_141a95df0".to_string(),
        class_name: "free_141a95df0".to_string(),
        rows: vec![
            rebyte_storage::FunctionRow {
                address: 0x141a95df0,
                bytes: 196,
                state: FunctionState::Open,
                source: String::new(),
                symbol: String::new(),
                flags: String::new(),
                waiver: Vec::new(),
                updated_at: 0,
            },
            rebyte_storage::FunctionRow {
                address: 0x141a95ec0,
                bytes: 196,
                state: FunctionState::Open,
                source: String::new(),
                symbol: String::new(),
                flags: String::new(),
                waiver: Vec::new(),
                updated_at: 0,
            },
        ],
    };
    log_unit_fixture(main_root, &db_path, &unit);
    let key_bytes =
        std::fs::read(crate::resources::workspace::peer_key_path_for(main_root)).unwrap();
    let branch_key = crate::resources::workspace::peer_key_path_for(branch_root);
    std::fs::create_dir_all(branch_key.parent().unwrap()).unwrap();
    std::fs::write(&branch_key, &key_bytes).unwrap();

    // 1. Branch reconstructs fn1 as `review` in `src/unreached/free_141a95df0.cpp`.
    let rel = "src/unreached/free_141a95df0.cpp";
    let fn1_cpp =
        "#include \"unreached/free_141a95df0.h\"\n\n// ---- 0x141a95df0\nvoid FUN_141a95df0() {}\n";
    let branch_cpp = branch_root.join("engine").join(rel);
    std::fs::create_dir_all(branch_cpp.parent().unwrap()).unwrap();
    std::fs::write(&branch_cpp, fn1_cpp).unwrap();
    ensure_fresh_at(branch_root, &db_path, "branch").unwrap();
    {
        let rw = Database::open_rw(&db_path).unwrap();
        rw.units()
            .update_function_state(
                "branch",
                0x141a95df0,
                FunctionState::Review,
                rel,
                "",
                "",
                &[],
                1,
            )
            .unwrap();
        assert_eq!(
            log_cache::record_dirty_units(&rw, "branch", branch_root).unwrap(),
            1
        );
    }

    // 2. On `main`, the `.cpp` does not exist yet -> fn1 projects as Open (NOT ghost Review) and 0 stale.
    ensure_fresh_at(main_root, &db_path, "main").unwrap();
    {
        let ro = open_ro_fresh_at(main_root, &db_path, "main").unwrap();
        let doc = ro
            .units()
            .load_doc("main", "unreached", "free_141a95df0")
            .unwrap()
            .unwrap();
        assert_eq!(doc.rows[0].state, FunctionState::Open);
        assert!(doc.rows[0].source.is_empty());
        assert_eq!(doc.rows[1].state, FunctionState::Open);
    }

    // 3. Even if `main` has an empty `#include`-only stub `.cpp`, fn1 still projects as Open.
    let main_cpp = main_root.join("engine").join(rel);
    std::fs::create_dir_all(main_cpp.parent().unwrap()).unwrap();
    std::fs::write(&main_cpp, "#include \"unreached/free_141a95df0.h\"\n").unwrap();
    ensure_fresh_at(main_root, &db_path, "main").unwrap();
    {
        let ro = open_ro_fresh_at(main_root, &db_path, "main").unwrap();
        let doc = ro
            .units()
            .load_doc("main", "unreached", "free_141a95df0")
            .unwrap()
            .unwrap();
        assert_eq!(doc.rows[0].state, FunctionState::Open);
        assert!(doc.rows[0].source.is_empty());
    }

    // 4. Merging fn1's `.cpp` onto `main` restores its exact logged `Review` verdict.
    std::fs::write(&main_cpp, fn1_cpp).unwrap();
    ensure_fresh_at(main_root, &db_path, "main").unwrap();
    {
        let ro = open_ro_fresh_at(main_root, &db_path, "main").unwrap();
        let doc = ro
            .units()
            .load_doc("main", "unreached", "free_141a95df0")
            .unwrap()
            .unwrap();
        assert_eq!(doc.rows[0].state, FunctionState::Review);
        assert_eq!(doc.rows[0].source, rel);
    }

    // 5. Branch appends fn2 (`Equivalent`) to the same `.cpp`. `record_dirty_units` must stamp BOTH
    //    fn2 AND the already-`Review` sibling fn1 at the new source hash (0 stale on branch!).
    let both_cpp = format!("{fn1_cpp}\n// ---- 0x141a95ec0\nvoid FUN_141a95ec0() {{}}\n");
    std::fs::write(&branch_cpp, &both_cpp).unwrap();
    {
        let rw = Database::open_rw(&db_path).unwrap();
        rw.units()
            .update_function_state(
                "branch",
                0x141a95ec0,
                FunctionState::Equivalent,
                rel,
                "",
                "",
                &[],
                2,
            )
            .unwrap();
        // Both fn1 (stale Review at new hash) and fn2 (newly Equivalent) are appended.
        assert_eq!(
            log_cache::record_dirty_units(&rw, "branch", branch_root).unwrap(),
            2
        );
    }
    // On `main` (which still only has fn1), fn1 stays `Review` (exact hash match for fn1_cpp)
    // and fn2 (whose section is absent on `main`) stays `Open`!
    ensure_fresh_at(main_root, &db_path, "main").unwrap();
    {
        let ro = open_ro_fresh_at(main_root, &db_path, "main").unwrap();
        let doc = ro
            .units()
            .load_doc("main", "unreached", "free_141a95df0")
            .unwrap()
            .unwrap();
        assert_eq!(doc.rows[0].state, FunctionState::Review);
        assert_eq!(doc.rows[1].state, FunctionState::Open);
        assert!(doc.rows[1].source.is_empty());
    }

    // 6. Manual edit to fn1's existing section on `main` still makes fn1 stale (Law 2 preserved!).
    let edited_cpp = "#include \"unreached/free_141a95df0.h\"\n\n// ---- 0x141a95df0\nvoid FUN_141a95df0() { /* manual edit */ }\n";
    std::fs::write(&main_cpp, edited_cpp).unwrap();
    ensure_fresh_at(main_root, &db_path, "main").unwrap();
    {
        let ro = open_ro_fresh_at(main_root, &db_path, "main").unwrap();
        let doc = ro
            .units()
            .load_doc("main", "unreached", "free_141a95df0")
            .unwrap()
            .unwrap();
        assert_eq!(doc.rows[0].state, FunctionState::Review);
        assert_eq!(doc.rows[0].source, rel);
    }
}
