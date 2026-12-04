//! End-to-end sync on a tiny fixture checkout: the operation log cached into `rebyte.db`,
//! split `UnitIndex`/`CallIndex` reuse, typed `RecentCall`, zero-disk live overlay, and tails.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rebyte_core::FunctionState;
use rebyte_core::daemon_ipc::{LiveAgent, SchedulerSnapshot};
use rebyte_core::db_access;
use rebyte_core::project::ConfigKey;
use rebyte_core::ui_data::snapshot::{
    AttemptStep, LiveStatus, apply_live, band_area_rows, collect,
};
use rebyte_core::ui_data::sync::{IndexSync, resolve};
use rebyte_storage::{CallRecord, Database, FunctionRow, OpBody, PeerKey, UnitDoc};

fn fixture(now: i64) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("sync_flow");
    let _ = std::fs::remove_dir_all(&root);
    let write = |rel: &str, text: &str| {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().expect("parent dir")).expect("create fixture parent");
        std::fs::write(path, text).expect("write fixture file");
    };
    write(".repository_root", "a3-cpp repository root marker.\n");
    write("engine/src/uav/UavPilot.cpp", "int f() { return 0; }\n");
    write("engine/include/uav/UavPilot.h", "#pragma once\n");
    write(".rebyte/config/config.json", "{}\n");

    let db = Database::open_rw(&rebyte_core::workspace::rebyte_db_path_for(&root))
        .expect("open fixture rebyte.db");
    let key = PeerKey::load_or_create(&rebyte_core::workspace::peer_key_path_for(&root))
        .expect("peer key");
    let log = db.oplog();
    let mut clock = 0;
    let mut append = |body: OpBody| {
        clock += 1;
        log.append(&key, clock, body).expect("append fixture op");
    };
    append(OpBody::PeerGenesis { name: "Sam".into() });
    let bands = r#"[
      {"id": "p1", "description": "Pilot area", "min_bytes": 0, "max_bytes": 1000,
       "all_engine": false, "areas": ["uav"]},
      {"id": "sub25", "description": "Tiny functions", "min_bytes": 0, "max_bytes": 25,
       "all_engine": true, "areas": ["all-engine"]}
    ]"#;
    append(OpBody::ConfigSet {
        key: ConfigKey::SizeBands.name().to_string(),
        value: ConfigKey::SizeBands.encode_text(bands).expect("bands"),
    });
    append(OpBody::ClaimAdd {
        owner: "Sam".into(),
        area: "car".into(),
        min_bytes: 0,
        max_bytes: 999_999,
        status: "deferred".into(),
        note: "deferred vendor work".into(),
    });
    let row = |address: u64, bytes: u64, state: FunctionState, source: &str| FunctionRow {
        address,
        bytes,
        state,
        source: source.to_string(),
        symbol: String::new(),
        flags: String::new(),
        waiver: Vec::new(),
        updated_at: 0,
    };
    let units = [
        (
            "uav",
            "UavPilot",
            vec![
                row(
                    0x140000100,
                    8,
                    FunctionState::Identical,
                    "src/uav/UavPilot.cpp",
                ),
                row(0x140000108, 12, FunctionState::Open, ""),
                row(
                    0x140000200,
                    200,
                    FunctionState::Review,
                    "src/uav/UavPilot.cpp",
                ),
            ],
        ),
        (
            "uav",
            "UavPilotType",
            vec![row(0x140000300, 8, FunctionState::Open, "")],
        ),
        (
            "car",
            "Car",
            vec![row(0x140000400, 30, FunctionState::Open, "")],
        ),
    ];
    for (area, stem, rows) in units {
        let doc = UnitDoc {
            area: area.to_string(),
            stem: stem.to_string(),
            class_name: stem.to_string(),
            rows,
        };
        db.units()
            .upsert_doc("fixture", &doc, true, 0)
            .expect("stage unit");
    }
    db_access::log_cache::record_dirty_units(&db, "fixture", &root).expect("record units");

    db.calls()
        .insert(&CallRecord {
            id: None,
            logged_at: now - 20,
            worktree: "main".to_string(),
            job_id: None,
            class: "UavPilot".to_string(),
            address: Some(0x140000100),
            address_text: "0x140000100".to_string(),
            bytes: Some(8),
            level: "L1".to_string(),
            try_no: Some(1),
            model: "muse-spark".to_string(),
            input_tokens: Some(10),
            output_tokens: Some(20),
            cache_read_tokens: Some(0),
            cache_write_tokens: Some(0),
            cost_usd: Some(0.001),
            model_seconds: Some(1.5),
            check_seconds: Some(0.5),
            outcome: "identical".to_string(),
            identical_bytes: Some(8),
            unit_bytes: Some(8),
            runs: Some(100),
            coverage: Some(1.0),
            ..CallRecord::default()
        })
        .expect("insert call 1");
    db.calls()
        .insert(&CallRecord {
            id: None,
            logged_at: now - 10,
            worktree: "main".to_string(),
            job_id: None,
            class: "UavPilot".to_string(),
            address: Some(0x140000108),
            address_text: "0x140000108".to_string(),
            bytes: Some(12),
            level: "L1".to_string(),
            try_no: Some(2),
            model: "sonnet".to_string(),
            input_tokens: Some(5),
            output_tokens: Some(6),
            cache_read_tokens: Some(0),
            cache_write_tokens: Some(0),
            cost_usd: Some(0.002),
            model_seconds: Some(2.0),
            check_seconds: Some(1.0),
            outcome: "differs".to_string(),
            identical_bytes: Some(0),
            unit_bytes: Some(12),
            runs: Some(100),
            coverage: Some(0.5),
            ..CallRecord::default()
        })
        .expect("insert call 2");
    db.skipped_addrs()
        .replace(&[(0x140000108, "generated".to_string())])
        .expect("insert skipped addr");

    root
}

fn append_call(root: &Path, logged_at: i64, try_no: i64, cost_usd: f64) {
    let db = Database::open_rw(&rebyte_core::workspace::rebyte_db_path_for(root))
        .expect("reopen fixture rebyte.db");
    db.calls()
        .insert(&CallRecord {
            id: None,
            logged_at,
            worktree: "main".to_string(),
            job_id: None,
            class: "Car".to_string(),
            address: Some(0x140000400),
            address_text: "0x140000400".to_string(),
            bytes: Some(30),
            level: "L1".to_string(),
            try_no: Some(try_no),
            model: "sonnet".to_string(),
            input_tokens: Some(1),
            output_tokens: Some(2),
            cache_read_tokens: Some(0),
            cache_write_tokens: Some(0),
            cost_usd: Some(cost_usd),
            model_seconds: Some(1.0),
            check_seconds: Some(1.0),
            outcome: "open".to_string(),
            identical_bytes: Some(0),
            unit_bytes: Some(30),
            runs: None,
            coverage: None,
            ..CallRecord::default()
        })
        .expect("insert appended call");
}

#[test]
fn sync_flow_matches_hand_computed_values() {
    let now = db_access::unix_now();
    let root = fixture(now);
    let mut store = IndexSync::new();

    let (report, index) = store.sync_once(&root).expect("initial sync");
    assert_eq!(report.total_unit_files, 3);
    assert_eq!(report.changed_units, 3);
    assert_eq!(report.new_calls, 2);

    let layout = resolve(&root);
    assert!(!layout.trials.exists());

    let mut snap = collect(&index, &layout);
    assert_eq!(snap.overall.total, 5);
    assert_eq!(snap.overall.identical, 1);
    assert_eq!(snap.overall.review, 1);
    assert_eq!(snap.overall.parked, 0);
    assert_eq!(snap.overall.open, 3);
    assert_eq!(snap.calls.total_calls, 2);
    assert_eq!(snap.calls.muse_usd, 0.001);
    assert_eq!(snap.calls.recent.len(), 2);
    assert_eq!(snap.calls.recent[0].model, "sonnet"); // newest first
    assert_eq!(snap.calls.recent[0].area.as_deref(), Some("uav"));
    assert_eq!(snap.calls.recent[0].stem.as_deref(), Some("UavPilot"));
    assert_eq!(snap.calls.recent[1].model, "muse-spark");

    // Zero-disk done list derived from recent calls + current UnitIndex state.
    assert_eq!(snap.done.len(), 1);
    assert_eq!(snap.done[0].addr, 0x140000100);
    assert_eq!(snap.done[0].state, FunctionState::Identical);
    assert_eq!(snap.done[0].tries, 1);

    let p1 = snap.phases.iter().find(|p| p.id == "p1").expect("p1 phase");
    assert_eq!((p1.open, p1.done, p1.new_headers), (1, 2, 1));
    let sub25 = snap
        .phases
        .iter()
        .find(|p| p.id == "sub25")
        .expect("sub25 phase");
    assert_eq!((sub25.open, sub25.done, sub25.new_headers), (1, 1, 1));

    let areas = index.units.areas_overview();
    assert_eq!(areas.len(), 2);
    let classes = index.units.classes_in_area("uav");
    assert_eq!(classes.len(), 2);
    assert_eq!(classes[0].total, 3);
    assert_eq!(index.units.header_count_in_area("uav"), 1);
    let fns = index.units.functions_in_class("uav", "UavPilot");
    assert_eq!(fns.len(), 3);
    assert!(fns.windows(2).all(|w| w[0].address < w[1].address));
    assert_eq!(fns[0].state, FunctionState::Identical);
    let tries = index.calls.calls_for(0x140000100);
    assert_eq!(tries.len(), 1);
    assert_eq!(tries[0].outcome, "identical");
    assert_eq!(index.calls.function_cost(0x140000100), 0.001);

    let sub25_band = rebyte_core::project::load_for_or_default(&root)
        .size_bands
        .bands
        .iter()
        .find(|band| band.id == "sub25")
        .expect("sub25 band")
        .clone();
    let wave = band_area_rows(&index.units, &layout, &sub25_band);
    assert_eq!(wave.len(), 1); // `car` is deferred out
    assert_eq!((wave[0].done, wave[0].open), (1, 1));
    let (headlines, total, open) = index.units.band_functions("uav", 0, 25, 8);
    assert_eq!((headlines.len() as i64, total, open), (1, 2, 1));

    // Zero-disk live overlay populates `snap.active` purely from `LiveStatus`.
    let live = LiveStatus::from_event(
        SchedulerSnapshot::default(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        vec![LiveAgent {
            worktree: "main".to_string(),
            job_id: Some(7),
            area: "uav".to_string(),
            stem: "UavPilot".to_string(),
            addr: 0x140000108,
            stage: "L1".to_string(),
            try_no: 2,
            since_unix: now,
        }],
        Vec::new(),
    );
    apply_live(&mut snap, &index, &layout, &live);
    assert_eq!(snap.active.len(), 1);
    assert_eq!(snap.active[0].addr, 0x140000108);
    assert_eq!(snap.active[0].stage, AttemptStep::CallingModel);
    assert_eq!(snap.active[0].tries, 2);
    assert_eq!(snap.active[0].recorded, 1);

    // Incremental: one state recorded by another checkout re-caches one unit without
    // rebuilding CallIndex.
    {
        let db = Database::open_rw(&rebyte_core::workspace::rebyte_db_path_for(&root))
            .expect("reopen fixture rebyte.db");
        db.units()
            .update_function_state(
                "fixture",
                0x140000200,
                FunctionState::Equivalent,
                "src/uav/UavPilot.cpp",
                "",
                "",
                &[],
                now,
            )
            .expect("edit UavPilot");
        db_access::log_cache::record_dirty_units(&db, "fixture", &root).expect("record edit");
    }
    let (report, idx1) = store.sync_once(&root).expect("sync after unit edit");
    assert_eq!(report.changed_units, 1);
    assert_eq!(report.new_calls, 0);
    assert!(!Arc::ptr_eq(&index.units, &idx1.units));
    assert!(Arc::ptr_eq(&index.calls, &idx1.calls));

    // Appending a call tails CallIndex ONLY and reuses the cached UnitIndex Arc.
    append_call(&root, now + 1, 1, 0.003);
    let (report, idx2) = store.sync_once(&root).expect("sync after call append");
    assert_eq!(report.changed_units, 0);
    assert_eq!(report.new_calls, 1);
    assert!(Arc::ptr_eq(&idx1.units, &idx2.units));
    assert!(!Arc::ptr_eq(&idx1.calls, &idx2.calls));
    let snap = collect(&idx2, &layout);
    assert_eq!(snap.calls.total_calls, 3);

    // Work-only sync skips refreshing the unit cache while still tailing new calls.
    append_call(&root, now + 2, 2, 0.004);
    let (report, idx3) = store
        .sync_with(&root, false)
        .expect("work-only sync after call append");
    assert_eq!(report.changed_units, 0);
    assert_eq!(report.total_unit_files, 3);
    assert_eq!(report.new_calls, 1);
    assert!(Arc::ptr_eq(&idx2.units, &idx3.units));
    assert_eq!(idx3.calls.calls_total_lines(), 4);
}
