//! Unit tests for `ui_data`: typed call rows, live status parsing, zero-alloc hex search,
//! split `UnitIndex`/`CallIndex`, `Parked` accounting, `IndexSync` caching, and zero-disk snapshots.

use std::sync::Arc;

use rebyte_storage::{CallRecord, Database, FunctionState, UiFunctionRow, UiUnitIndex, UiUnitMeta};

use crate::daemon_ipc::{LiveAgent, LiveCompile, LiveEmu, PausedPool, SchedulerSnapshot};
use crate::db_access;
use crate::ui_data::snapshot::{apply_live, band_area_rows, collect_with_live, source_unit};
use crate::ui_data::sync::resolve;
use crate::ui_data::{
    AttemptStep, CallIndex, CallRow, IndexSync, LiveStatus, SourceUnit, UiIndex, UnitIndex,
    hex_contains,
};

fn make_call(
    logged_at: i64,
    class: &str,
    addr: Option<u64>,
    level: &str,
    model: &str,
    cost_usd: Option<f64>,
    outcome: &str,
) -> CallRow {
    CallRow::from(CallRecord {
        id: Some(logged_at),
        logged_at,
        worktree: "main".to_string(),
        class: class.to_string(),
        address: addr,
        address_text: addr
            .map(rebyte_storage::format_hex_addr)
            .unwrap_or_default(),
        bytes: Some(16),
        level: level.to_string(),
        try_no: Some(1),
        model: model.to_string(),
        output_tokens: Some(42),
        cost_usd,
        model_seconds: Some(1.25),
        outcome: outcome.to_string(),
        ..CallRecord::default()
    })
}

#[test]
fn call_row_from_record_populates_addr_and_logged_at() {
    let from_numeric = CallRow::from(CallRecord {
        id: Some(7),
        logged_at: 1_700_000_123,
        class: "UavPilot".to_string(),
        address: Some(0x140000100),
        address_text: String::new(),
        bytes: Some(24),
        level: "L1".to_string(),
        try_no: Some(2),
        model: "muse-spark".to_string(),
        cost_usd: Some(0.005),
        outcome: "identical".to_string(),
        ..CallRecord::default()
    });
    assert_eq!(from_numeric.id, 7);
    assert_eq!(from_numeric.logged_at, 1_700_000_123);
    assert_eq!(from_numeric.address, "0x140000100");
    assert_eq!(from_numeric.addr, Some(0x140000100));
    assert_eq!(from_numeric.bytes, Some(24));

    let from_text = CallRow::from(CallRecord {
        logged_at: 1_700_000_200,
        address: None,
        address_text: "0x1400_0200".to_string(),
        ..CallRecord::default()
    });
    assert_eq!(from_text.addr, Some(0x1400_0200));

    let header_call = CallRow::from(CallRecord {
        logged_at: 1_700_000_300,
        class: "UavPilot".to_string(),
        address: None,
        address_text: String::new(),
        level: "H".to_string(),
        ..CallRecord::default()
    });
    assert_eq!(header_call.addr, None);
    assert!(header_call.address.is_empty());
}

#[test]
fn source_unit_parses_unix_and_windows_try_paths() {
    assert_eq!(
        source_unit("/repo/.rebyte/trials/uav/UavPilot/140000100/try02/UavPilot.cpp"),
        Some(SourceUnit {
            area: "uav".to_string(),
            stem: "UavPilot".to_string(),
            address: 0x140000100,
            try_no: 2,
        })
    );
    assert_eq!(
        source_unit(r"J:\a3-cpp\.rebyte\trials\network\NMMA_17\0\try01\NMMA_17__header_t1.cpp"),
        Some(SourceUnit {
            area: "network".to_string(),
            stem: "NMMA_17".to_string(),
            address: 0,
            try_no: 1,
        })
    );
    assert_eq!(source_unit("engine/src/uav/UavPilot.cpp"), None);
    assert_eq!(source_unit("uav/UavPilot/nothex/try01/a.cpp"), None);
}

#[test]
fn attempt_step_and_stopped_banner_cover_daemon_payloads() {
    assert_eq!(AttemptStep::parse("preparing"), AttemptStep::Preparing);
    assert_eq!(AttemptStep::parse("PROMPT"), AttemptStep::Preparing);
    assert_eq!(AttemptStep::parse("writing"), AttemptStep::Writing);
    assert_eq!(AttemptStep::parse("building"), AttemptStep::Building);
    assert_eq!(AttemptStep::parse("compiling"), AttemptStep::Building);
    assert_eq!(AttemptStep::parse("checking"), AttemptStep::Building);
    assert_eq!(AttemptStep::parse("L1"), AttemptStep::CallingModel);
    assert_eq!(AttemptStep::parse("H"), AttemptStep::CallingModel);
    assert_eq!(AttemptStep::parse("L3"), AttemptStep::CallingModel);

    let live = LiveStatus::from_event(
        SchedulerSnapshot::default(),
        Vec::new(),
        vec![LiveCompile {
            id: 42,
            worktree: "main".to_string(),
            job_id: Some(1),
            name: "UavPilot__header_t1".to_string(),
            source: "/work/uav/UavPilot/0/try01/UavPilot__header_t1.cpp".to_string(),
            slots: 1,
            start_unix: 100,
            header_probe: false,
        }],
        vec![LiveEmu {
            id: 9,
            worktree: "main".to_string(),
            job_id: Some(1),
            address: 0x140000100,
            run: 50,
            of: 100,
            start_unix: 105,
        }],
        Vec::new(),
        vec![
            PausedPool {
                pool: "sonnet".to_string(),
                reason: "rate limit".to_string(),
            },
            PausedPool {
                pool: "muse".to_string(),
                reason: "quota reached".to_string(),
            },
        ],
    );
    assert!(live.compiles[0].header_probe);
    assert_eq!(live.compiles[0].pid, 42);
    assert_eq!(live.emulations[0].address, 0x140000100);
    assert_eq!(
        live.stopped_banner(),
        "[muse] quota reached | [sonnet] rate limit"
    );
}

#[test]
fn hex_contains_matches_lowercase_substrings_for_all_edges() {
    assert!(hex_contains(0, ""));
    assert!(hex_contains(0, "0"));
    assert!(!hex_contains(0, "00"));
    assert!(hex_contains(0x140000100, "140"));
    assert!(hex_contains(0x140000100, "0010"));
    assert!(hex_contains(0x140000100, "100"));
    assert!(!hex_contains(0x140000100, "200"));
    assert!(hex_contains(0xdead_beef_cafe_babe, "beefcafe"));
    assert!(!hex_contains(0xdead_beef_cafe_babe, "BEEF"));
    assert!(hex_contains(u64::MAX, "ffffffffffffffff"));
    assert!(!hex_contains(u64::MAX, "0123456789abcdef0"));
}

#[test]
fn unit_index_handles_parked_lookups_and_area_headers() {
    let dir = tempfile::tempdir().expect("tempdir");
    let include_root = dir.path().join("include");
    std::fs::create_dir_all(include_root.join("uav")).expect("create uav include dir");
    std::fs::write(include_root.join("uav/UavPilot.h"), "#pragma once\n").expect("write header");
    std::fs::write(include_root.join("uav/free_140000900.h"), "#pragma once\n")
        .expect("write free header");

    // Deliberately pass units unsorted to verify normalization preserves invariants.
    let ui = UiUnitIndex {
        units: vec![
            UiUnitMeta {
                area: "uav".to_string(),
                stem: "UavPilotType".to_string(),
                class_name: "UavPilotType".to_string(),
            },
            UiUnitMeta {
                area: "car".to_string(),
                stem: "Car".to_string(),
                class_name: "Car".to_string(),
            },
            UiUnitMeta {
                area: "uav".to_string(),
                stem: "free_140000900".to_string(),
                class_name: "free_140000900".to_string(),
            },
            UiUnitMeta {
                area: "uav".to_string(),
                stem: "UavPilot".to_string(),
                class_name: "UavPilotClass".to_string(),
            },
        ],
        rows: vec![
            UiFunctionRow {
                unit_idx: 3,
                address: 0x140000100,
                bytes: 12,
                state: FunctionState::Identical,
                skipped: false,
            },
            UiFunctionRow {
                unit_idx: 3,
                address: 0x140000110,
                bytes: 16,
                state: FunctionState::Open,
                skipped: false,
            },
            UiFunctionRow {
                unit_idx: 3,
                address: 0x140000120,
                bytes: 20,
                state: FunctionState::Review,
                skipped: false,
            },
            UiFunctionRow {
                unit_idx: 3,
                address: 0x140000130,
                bytes: 18,
                state: FunctionState::Parked,
                skipped: false,
            },
            UiFunctionRow {
                unit_idx: 0,
                address: 0x140000200,
                bytes: 14,
                state: FunctionState::Open,
                skipped: true,
            },
            UiFunctionRow {
                unit_idx: 2,
                address: 0x140000900,
                bytes: 10,
                state: FunctionState::Open,
                skipped: false,
            },
            UiFunctionRow {
                unit_idx: 1,
                address: 0x140000400,
                bytes: 22,
                state: FunctionState::Library,
                skipped: false,
            },
        ],
    };

    let units = UnitIndex::from_storage(&ui, &include_root);
    assert_eq!(units.unit_file_count(), 4);
    assert_eq!(units.areas().len(), 2);
    assert_eq!(units.areas()[0].area, "car");
    assert_eq!(units.areas()[1].area, "uav");
    // Parked is NOT counted in done or review.
    assert_eq!(
        (
            units.areas()[1].total,
            units.areas()[1].done,
            units.areas()[1].review
        ),
        (6, 1, 1)
    );

    assert_eq!(units.find_address(0x140000130), Some(("uav", "UavPilot")));
    assert_eq!(units.area_of(0x140000400), Some("car"));
    assert_eq!(
        units.state_of("uav", "UavPilot", 0x140000130),
        Some(FunctionState::Parked)
    );
    assert_eq!(units.state_of("car", "UavPilot", 0x140000130), None);
    assert_eq!(
        units.class_name_of("uav", "UavPilot"),
        Some("UavPilotClass")
    );

    let uav_classes = units.classes_in_area("uav");
    assert_eq!(uav_classes.len(), 3);
    assert_eq!(uav_classes[0].stem, "UavPilot");
    assert_eq!(uav_classes[1].stem, "UavPilotType");
    assert_eq!(uav_classes[2].stem, "free_140000900");

    // Non-free `.h` only (`free_140000900.h` is excluded).
    assert_eq!(units.header_count_in_area("uav"), 1);
    assert_eq!(units.header_count_in_area("car"), 0);

    let pilot_fns = units.functions_in_class("uav", "UavPilot");
    assert_eq!(pilot_fns.len(), 4);
    assert_eq!(pilot_fns[3].state, FunctionState::Parked);

    // Band [0, 50) in uav: Identical + Review headlines; Open (0x140000110 + 0x140000900) = 2;
    // Parked (0x140000130) and skipped (0x140000200) excluded from total/open/headlines.
    let (headlines, total, open) = units.band_functions("uav", 0, 50, 10);
    assert_eq!(total, 4);
    assert_eq!(open, 2);
    assert_eq!(headlines.len(), 2);
    assert_eq!(headlines[0].state, FunctionState::Identical);
    assert_eq!(headlines[1].state, FunctionState::Review);
}

#[test]
fn call_index_and_ui_index_resolve_tries_costs_and_recent_done() {
    let dir = tempfile::tempdir().expect("tempdir");
    let ui = UiUnitIndex {
        units: vec![
            UiUnitMeta {
                area: "car".to_string(),
                stem: "Car".to_string(),
                class_name: "Car".to_string(),
            },
            UiUnitMeta {
                area: "uav".to_string(),
                stem: "UavPilot".to_string(),
                class_name: "UavPilotClass".to_string(),
            },
        ],
        rows: vec![
            UiFunctionRow {
                unit_idx: 0,
                address: 0x140000400,
                bytes: 20,
                state: FunctionState::Open,
                skipped: false,
            },
            UiFunctionRow {
                unit_idx: 1,
                address: 0x140000100,
                bytes: 12,
                state: FunctionState::Identical,
                skipped: false,
            },
            UiFunctionRow {
                unit_idx: 1,
                address: 0x140000108,
                bytes: 16,
                state: FunctionState::Review,
                skipped: false,
            },
        ],
    };

    let now = 1_700_005_000;
    let calls = CallIndex::from_calls(vec![
        // Too old for 30-min window, still counts toward total tries & costs.
        make_call(
            now - 3600,
            "UavPilotClass",
            Some(0x140000100),
            "L1",
            "muse-spark",
            Some(0.002),
            "differs",
        ),
        make_call(
            now - 120,
            "UavPilotClass",
            None,
            "H",
            "sonnet",
            Some(0.010),
            "ok",
        ),
        make_call(
            now - 60,
            "UavPilotClass",
            Some(0x140000100),
            "L2",
            "muse-pro",
            Some(0.003),
            "identical",
        ),
        make_call(
            now - 30,
            "Car",
            Some(0x140000400),
            "L1",
            "sonnet",
            Some(0.004),
            "differs",
        ),
        make_call(
            now - 10,
            "UavPilotClass",
            Some(0x140000108),
            "L1",
            "sonnet",
            Some(0.005),
            "review",
        ),
    ]);

    assert_eq!(calls.call_count(), 5);
    assert_eq!(calls.calls_total_lines(), 5);
    assert!((calls.muse_usd() - 0.005).abs() < 1e-12);
    assert_eq!(calls.header_tries("UavPilotClass"), 1);
    assert_eq!(calls.tries_for_addr(0x140000100), 2);
    assert_eq!(calls.calls_for(0x140000100).len(), 2);
    assert!((calls.function_cost(0x140000100) - 0.005).abs() < 1e-12);

    let index = UiIndex {
        units: Arc::new(UnitIndex::from_storage(&ui, dir.path())),
        calls: Arc::new(calls),
    };

    assert_eq!(index.recorded_tries("uav", "UavPilot", 0), 1);
    assert_eq!(index.recorded_tries("uav", "UavPilot", 0x140000100), 2);

    let costs = index.area_costs();
    assert!((costs["uav"] - 0.010).abs() < 1e-12);
    assert!((costs["car"] - 0.004).abs() < 1e-12);

    let recent = index.recent_calls(2);
    assert_eq!(recent.len(), 2);
    assert_eq!(recent[0].addr, Some(0x140000108));
    assert_eq!(recent[0].area.as_deref(), Some("uav"));
    assert_eq!(recent[0].stem.as_deref(), Some("UavPilot"));
    assert_eq!(recent[1].area.as_deref(), Some("car"));

    // Recent done units (newest first): 0x140000108 (Review, 1 try), 0x140000100 (Identical, 2 tries);
    // 0x140000400 is Open so excluded; header call has no addr so excluded.
    let done = index.recent_done_units(now, 30 * 60);
    assert_eq!(done.len(), 2);
    assert_eq!(done[0].addr, 0x140000108);
    assert_eq!(done[0].state, FunctionState::Review);
    assert_eq!(done[0].tries, 1);
    assert_eq!(done[1].addr, 0x140000100);
    assert_eq!(done[1].state, FunctionState::Identical);
    assert_eq!(done[1].tries, 2);
}

#[test]
fn snapshot_tracks_parked_separately_and_builds_live_without_disk_walk() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    std::fs::write(root.join(".repository_root"), "marker\n").expect("write marker");
    super::fixtures::log_config_fixture(
        root,
        &[(
            "size_bands.bands",
            r#"[{"id": "p1", "description": "Pilot area", "min_bytes": 0, "max_bytes": 100,
                 "all_engine": false, "areas": ["uav"]}]"#,
        )],
    );
    let layout = resolve(root);
    assert!(!layout.trials.exists());

    let ui = UiUnitIndex {
        units: vec![UiUnitMeta {
            area: "uav".to_string(),
            stem: "UavPilot".to_string(),
            class_name: "UavPilot".to_string(),
        }],
        rows: vec![
            UiFunctionRow {
                unit_idx: 0,
                address: 0x140000100,
                bytes: 10,
                state: FunctionState::Identical,
                skipped: false,
            },
            UiFunctionRow {
                unit_idx: 0,
                address: 0x140000110,
                bytes: 10,
                state: FunctionState::Equivalent,
                skipped: false,
            },
            UiFunctionRow {
                unit_idx: 0,
                address: 0x140000120,
                bytes: 10,
                state: FunctionState::Generated,
                skipped: false,
            },
            UiFunctionRow {
                unit_idx: 0,
                address: 0x140000130,
                bytes: 10,
                state: FunctionState::Library,
                skipped: false,
            },
            UiFunctionRow {
                unit_idx: 0,
                address: 0x140000140,
                bytes: 10,
                state: FunctionState::Review,
                skipped: false,
            },
            UiFunctionRow {
                unit_idx: 0,
                address: 0x140000150,
                bytes: 10,
                state: FunctionState::Parked,
                skipped: false,
            },
            UiFunctionRow {
                unit_idx: 0,
                address: 0x140000160,
                bytes: 10,
                state: FunctionState::Open,
                skipped: false,
            },
        ],
    };

    let now = db_access::unix_now();
    let calls = CallIndex::from_calls(vec![make_call(
        now - 5,
        "UavPilot",
        Some(0x140000100),
        "L1",
        "muse-spark",
        Some(0.001),
        "identical",
    )]);
    let index = UiIndex {
        units: Arc::new(UnitIndex::from_storage(&ui, &root.join("engine/include"))),
        calls: Arc::new(calls),
    };

    let live = LiveStatus::from_event(
        SchedulerSnapshot::default(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        vec![
            LiveAgent {
                worktree: "main".to_string(),
                job_id: Some(1),
                area: "uav".to_string(),
                stem: "UavPilot".to_string(),
                addr: 0x140000160,
                stage: "writing".to_string(),
                try_no: 1,
                since_unix: now - 20,
            },
            LiveAgent {
                worktree: "main".to_string(),
                job_id: Some(1),
                area: "uav".to_string(),
                stem: "UavPilot".to_string(),
                addr: 0,
                stage: "H".to_string(),
                try_no: 2,
                since_unix: now - 5,
            },
        ],
        Vec::new(),
    );

    let mut snap = collect_with_live(&index, &layout, Some(&live));
    assert_eq!(snap.overall.identical, 1);
    assert_eq!(snap.overall.equivalent, 3);
    assert_eq!(snap.overall.review, 1);
    assert_eq!(snap.overall.parked, 1);
    assert_eq!(snap.overall.open, 1);
    assert_eq!(snap.overall.total, 7);

    let p1 = snap
        .phases
        .iter()
        .find(|phase| phase.id == "p1")
        .expect("p1 phase");
    // Parked is counted in `p1.parked` only, never in `p1.done`, `p1.equivalent`, or `p1.open`.
    assert_eq!(p1.parked, 1);
    assert_eq!(p1.open, 1);
    assert_eq!(p1.done, 5);
    assert_eq!(p1.identical, 1);
    assert_eq!(p1.equivalent, 3);
    assert_eq!(p1.review, 1);

    let p1_band = crate::resources::project::load_for_or_default(root)
        .size_bands
        .bands[0]
        .clone();
    let rows = band_area_rows(&index.units, &layout, &p1_band);
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].done, rows[0].open), (5, 1));

    // Active sorted by last_active_unix DESC.
    assert_eq!(snap.active.len(), 2);
    assert_eq!(snap.active[0].addr, 0);
    assert_eq!(snap.active[0].stage, AttemptStep::CallingModel);
    assert_eq!(snap.active[1].addr, 0x140000160);
    assert_eq!(snap.active[1].stage, AttemptStep::Writing);

    // Done derived purely from in-memory call history despite missing `.workstation/work`.
    assert_eq!(snap.done.len(), 1);
    assert_eq!(snap.done[0].addr, 0x140000100);
    assert_eq!(snap.done[0].state, FunctionState::Identical);

    // `apply_live` replaces live fields cleanly with zero filesystem access.
    let updated_live = LiveStatus::from_event(
        SchedulerSnapshot::default(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        vec![PausedPool {
            pool: "muse".to_string(),
            reason: "paused".to_string(),
        }],
    );
    apply_live(&mut snap, &index, &layout, &updated_live);
    assert!(snap.active.is_empty());
    assert_eq!(snap.stopped, "[muse] paused");
}

#[test]
fn index_sync_caches_units_and_calls_independently_and_is_send() {
    fn assert_send<T: Send>() {}
    assert_send::<IndexSync>();
    assert_send::<UiIndex>();

    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    std::fs::write(root.join(".repository_root"), "marker\n").expect("write marker");
    let mut unit = super::fixtures::sample_unit_doc("uav", "UavPilot", 0x140000100);
    unit.rows.push(rebyte_storage::FunctionRow {
        address: 0x140000108,
        bytes: 12,
        ..unit.rows[0].clone()
    });
    super::fixtures::log_unit_fixture(root, &crate::workspace::rebyte_db_path_for(root), &unit);

    let mut sync = IndexSync::new();
    let (r1, i1) = sync.sync_once(root).expect("initial sync");
    assert_eq!(r1.changed_units, 1);
    assert_eq!(r1.new_calls, 0);

    // No DB writes -> data_version fast path reuses both Arcs.
    let (r2, i2) = sync.sync_once(root).expect("idle sync");
    assert_eq!((r2.changed_units, r2.new_calls), (0, 0));
    assert!(Arc::ptr_eq(&i1.units, &i2.units));
    assert!(Arc::ptr_eq(&i1.calls, &i2.calls));

    // Append a call -> rebuilds CallIndex ONLY, reuses UnitIndex Arc.
    let db_path = crate::workspace::rebyte_db_path_for(root);
    {
        let rw = Database::open_rw(&db_path).expect("open rw");
        rw.calls()
            .insert(&CallRecord {
                logged_at: 1_700_000_001,
                worktree: "main".to_string(),
                class: "UavPilot".to_string(),
                address: Some(0x140000100),
                address_text: "0x140000100".to_string(),
                level: "L1".to_string(),
                model: "sonnet".to_string(),
                outcome: "differs".to_string(),
                ..CallRecord::default()
            })
            .expect("insert call");
    }
    let (r3, i3) = sync.sync_with(root, false).expect("call-only sync");
    assert_eq!((r3.changed_units, r3.new_calls), (0, 1));
    assert!(Arc::ptr_eq(&i2.units, &i3.units));
    assert!(!Arc::ptr_eq(&i2.calls, &i3.calls));

    // Mutate function state -> rebuilds UnitIndex ONLY, reuses CallIndex Arc.
    {
        let rw = Database::open_rw(&db_path).expect("open rw");
        rw.units()
            .update_function_state(
                "main",
                0x140000100,
                FunctionState::Identical,
                "",
                "",
                "",
                &[],
                1_700_000_002,
            )
            .expect("update state");
    }
    let (r4, i4) = sync.sync_with(root, false).expect("unit-only sync");
    assert_eq!((r4.changed_units, r4.new_calls), (1, 0));
    assert!(!Arc::ptr_eq(&i3.units, &i4.units));
    assert!(Arc::ptr_eq(&i3.calls, &i4.calls));
    assert_eq!(
        i4.units.state_of("uav", "UavPilot", 0x140000100),
        Some(FunctionState::Identical)
    );

    // Mutate skipped_addrs -> bumps units_revision, rebuilds UnitIndex ONLY.
    {
        let rw = Database::open_rw(&db_path).expect("open rw");
        rw.skipped_addrs()
            .upsert(0x140000108, "thunk")
            .expect("upsert skipped");
    }
    let (r5, i5) = sync.sync_with(root, false).expect("skipped sync");
    assert_eq!((r5.changed_units, r5.new_calls), (1, 0));
    assert!(!Arc::ptr_eq(&i4.units, &i5.units));
    assert!(Arc::ptr_eq(&i4.calls, &i5.calls));
    let skipped_row = i5
        .units
        .unit_rows()
        .find(|row| row.address == 0x140000108)
        .expect("row present");
    assert!(skipped_row.skipped);
}
