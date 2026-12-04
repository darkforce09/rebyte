//! Unit tests for dashboard state transitions, zero-I/O `Tick`, `LiveViewCache`,
//! `SelectSizeBand`, `RevealArea`/`RevealClass`, and `SyncError` handling.

use std::collections::HashMap;
use std::path::PathBuf;

use rebyte_core::FunctionState;
use rebyte_core::db_access::unix_now;
use rebyte_core::ui_data::{
    ActiveUnit, AreaOverview, AttemptStep, BandAreaRow, CallsSummary, CompileEntry, EmuEntry,
    FunctionInfo, IndexSync, LiveStatus, Overall, Snapshot, SourceUnit, UiIndex,
};

use crate::state::live_work::STALL_SECS;
use crate::state::{Activity, Agent, Data, Hit, Lane, Message, Tab, boot, update};

/// Starts `root`'s log with three size bands and two `uav` classes, cached through the
/// `fixture` worktree.
fn log_fixture(root: &std::path::Path) {
    use rebyte_core::project::ConfigKey;
    use rebyte_storage::{Database, FunctionRow, OpBody, PeerKey, UnitDoc};

    let db = Database::open_rw(&rebyte_core::workspace::rebyte_db_path_for(root))
        .expect("open fixture rebyte.db");
    let key = PeerKey::load_or_create(&rebyte_core::workspace::peer_key_path_for(root))
        .expect("fixture key");
    db.oplog()
        .append(&key, 1, OpBody::PeerGenesis { name: "Sam".into() })
        .expect("genesis");
    let bands = r#"[
      {"id": "p1", "description": "Pilot", "min_bytes": 0, "max_bytes": 100, "all_engine": false, "areas": ["uav"]},
      {"id": "sub25", "description": "Tiny", "min_bytes": 0, "max_bytes": 25, "all_engine": true, "areas": ["all-engine"]},
      {"id": "sub50", "description": "Small", "min_bytes": 25, "max_bytes": 50, "all_engine": true, "areas": ["all-engine"]}
    ]"#;
    db.oplog()
        .append(
            &key,
            2,
            OpBody::ConfigSet {
                key: ConfigKey::SizeBands.name().to_string(),
                value: ConfigKey::SizeBands.encode_text(bands).expect("bands"),
            },
        )
        .expect("config.set");
    let row = |address: u64, bytes: u64, state: FunctionState| FunctionRow {
        address,
        bytes,
        state,
        source: String::new(),
        symbol: String::new(),
        flags: String::new(),
        waiver: Vec::new(),
        updated_at: 0,
    };
    for (stem, class, rows) in [
        (
            "UavPilot",
            "UavPilotClass",
            vec![
                row(0x140000100, 16, FunctionState::Identical),
                row(0x140000120, 24, FunctionState::Open),
            ],
        ),
        (
            "free_140000900",
            "free_140000900",
            vec![row(0x140000900, 12, FunctionState::Open)],
        ),
    ] {
        let doc = UnitDoc {
            area: "uav".to_string(),
            stem: stem.to_string(),
            class_name: class.to_string(),
            rows,
        };
        db.units()
            .upsert_doc("fixture", &doc, true, 0)
            .expect("stage unit");
    }
    rebyte_core::db_access::log_cache::record_dirty_units(&db, "fixture", root)
        .expect("record units");
}

struct TempRepo {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl TempRepo {
    fn new(_tag: &str) -> Self {
        let dir = tempfile::tempdir().expect("create temp repo");
        let root = dir.path().to_path_buf();
        std::fs::create_dir_all(root.join("engine/include/uav")).expect("create include dir");
        std::fs::write(root.join(".repository_root"), "marker\n").expect("write root marker");
        log_fixture(&root);
        std::fs::write(root.join("engine/include/uav/UavPilot.h"), "#pragma once\n")
            .expect("write class header");
        std::fs::write(
            root.join("engine/include/uav/free_140000900.h"),
            "#pragma once\n",
        )
        .expect("write free header");
        Self { _dir: dir, root }
    }

    fn sync_index(&self) -> UiIndex {
        let mut sync = IndexSync::new();
        let (_report, index) = sync.sync_once(&self.root).expect("initial index sync");
        index
    }
}

fn empty_snapshot() -> Snapshot {
    Snapshot {
        timestamp: String::new(),
        checkout: "main".to_string(),
        stopped: String::new(),
        overall: Overall::default(),
        phases: Vec::new(),
        calls: CallsSummary {
            total_calls: 0,
            muse_usd: 0.0,
            recent: Vec::new(),
        },
        top_areas: Vec::new(),
        active: Vec::new(),
        done: Vec::new(),
        compile: Vec::new(),
        emu: Vec::new(),
    }
}

#[test]
fn tick_updates_pulse_now_and_stalled_in_memory_without_disk_io() {
    let (mut state, _task) = boot(PathBuf::from("nonexistent_repo_path_never_read"), None);
    let old_ts = unix_now() - STALL_SECS - 30;
    state.now = 1;
    state.pulse = false;
    state.live_work.agents = vec![
        Agent {
            area: "uav".into(),
            stem: "UavPilot".into(),
            addr: 0x140000100,
            activity: Activity::CallingModel,
            since_unix: old_ts,
            try_no: 1,
            stalled: false,
            signalled: false,
        },
        Agent {
            area: "network".into(),
            stem: "Socket".into(),
            addr: 0x140000200,
            activity: Activity::Compiling { header: false },
            since_unix: old_ts,
            try_no: 2,
            stalled: false,
            signalled: true,
        },
        Agent {
            area: "uav".into(),
            stem: "UavPilot".into(),
            addr: 0,
            activity: Activity::Writing,
            since_unix: old_ts,
            try_no: 1,
            stalled: false,
            signalled: false,
        },
    ];

    let _ = update(&mut state, Message::Tick);
    assert!(state.pulse);
    assert!(state.now >= old_ts + STALL_SECS);
    // Quiet header dropped; unsignalled function stalled; signalled compiler stays live.
    assert_eq!(state.live_work.agents.len(), 2);
    assert!(
        state
            .live_work
            .agent_for(0x140000100)
            .expect("stalled agent")
            .stalled
    );
    assert!(
        !state
            .live_work
            .agent_for(0x140000200)
            .expect("signalled agent")
            .stalled
    );
    // LiveViewCache rebuilt purely in memory to reflect the stall transition.
    assert_eq!(state.live_cache.working_agents.len(), 1);
    assert_eq!(state.live_cache.stalled_agents.len(), 1);
    assert!(!state.live_cache.by_addr.contains_key(&0x140000100));
    assert!(state.live_cache.by_addr.contains_key(&0x140000200));
    assert_eq!(state.live_cache.agents_in_lane(Lane::Compiler).len(), 1);
    assert!(state.live_cache.agents_in_lane(Lane::Model).is_empty());

    let _ = update(&mut state, Message::Tick);
    assert!(!state.pulse);
}

#[test]
fn live_view_cache_precomputes_sorted_areas_agents_bands_and_lanes() {
    let (mut state, _task) = boot(PathBuf::from("nonexistent_repo_for_cache_test"), None);
    let now = unix_now();
    state.now = now;

    let mut snap = empty_snapshot();
    snap.active = vec![
        ActiveUnit {
            area: "ai".into(),
            stem: "Brain".into(),
            addr: 0x140000100,
            last_active_unix: now - 40,
            stage_hint: "L1".into(),
            stage: AttemptStep::CallingModel,
            tries: 1,
            recorded: 0,
        },
        ActiveUnit {
            area: "uav".into(),
            stem: "UavPilot".into(),
            addr: 0x140000200,
            last_active_unix: now - 20,
            stage_hint: "building".into(),
            stage: AttemptStep::Building,
            tries: 1,
            recorded: 0,
        },
        ActiveUnit {
            area: "uav".into(),
            stem: "UavSensor".into(),
            addr: 0x140000210,
            last_active_unix: now - 10,
            stage_hint: "building".into(),
            stage: AttemptStep::Building,
            tries: 1,
            recorded: 0,
        },
        ActiveUnit {
            area: "sound".into(),
            stem: "Mixer".into(),
            addr: 0x140000300,
            last_active_unix: now - STALL_SECS - 60,
            stage_hint: "L1".into(),
            stage: AttemptStep::CallingModel,
            tries: 1,
            recorded: 0,
        },
    ];
    snap.compile = vec![CompileEntry {
        name: "UavPilot".into(),
        source: String::new(),
        pid: 1,
        start_unix: now - 15,
        unit: Some(SourceUnit {
            area: "uav".into(),
            stem: "UavPilot".into(),
            address: 0x140000200,
            try_no: 1,
        }),
        header_probe: false,
    }];
    snap.emu = vec![EmuEntry {
        address: 0x140000210,
        run: 10,
        of: 100,
        start_unix: now - 5,
    }];

    let data = Data {
        snapshot: snap,
        areas: vec![
            AreaOverview {
                area: "ai".into(),
                total: 10,
                done: 2,
                review: 0,
            },
            AreaOverview {
                area: "sound".into(),
                total: 5,
                done: 1,
                review: 0,
            },
            AreaOverview {
                area: "uav".into(),
                total: 20,
                done: 5,
                review: 1,
            },
        ],
        costs: HashMap::new(),
        size_band_areas: vec![
            BandAreaRow {
                area: "sound".into(),
                done: 50,
                open: 1,
            },
            BandAreaRow {
                area: "ai".into(),
                done: 1,
                open: 9,
            },
            BandAreaRow {
                area: "uav".into(),
                done: 5,
                open: 15,
            },
        ],
    };

    // Stale generation is ignored and does not clear `first_sync`.
    state.refresh_gen = 2;
    let _ = update(
        &mut state,
        Message::DataReady(1, Box::new(data.clone()), Vec::new()),
    );
    assert!(state.data.is_none());
    assert!(state.first_sync);

    // Current generation applies data, switches first_sync to Tab::Agents, and fills LiveViewCache.
    let _ = update(
        &mut state,
        Message::DataReady(2, Box::new(data), Vec::new()),
    );
    assert!(!state.first_sync);
    assert_eq!(state.tab, Tab::Agents);

    let cache = &state.live_cache;
    assert_eq!(cache.by_area.get("uav"), Some(&2));
    assert_eq!(cache.by_area.get("ai"), Some(&1));
    assert!(!cache.by_area.contains_key("sound"));
    assert_eq!(
        cache
            .by_class
            .get(&("uav".to_string(), "UavPilot".to_string())),
        Some(&1)
    );
    assert!(cache.by_addr.contains_key(&0x140000100));
    assert!(cache.by_addr.contains_key(&0x140000200));
    assert!(cache.by_addr.contains_key(&0x140000210));
    assert!(!cache.by_addr.contains_key(&0x140000300));

    // live_areas sorted by live DESC: uav (idx 2, live=2), ai (idx 0, live=1); idle: sound (idx 1).
    assert_eq!(cache.live_areas, vec![2, 0]);
    assert_eq!(cache.idle_areas, vec![1]);

    // working_agents grouped by busiest area first (uav: 2 agents oldest first, then ai: 1 agent).
    let working_addrs: Vec<u64> = cache
        .working_agents
        .iter()
        .map(|&i| state.live_work.agents[i].addr)
        .collect();
    assert_eq!(working_addrs, vec![0x140000200, 0x140000210, 0x140000100]);
    assert_eq!(cache.stalled_agents.len(), 1);
    assert_eq!(
        state.live_work.agents[cache.stalled_agents[0]].addr,
        0x140000300
    );

    // band_areas sorted by live DESC, done DESC, area ASC: uav (idx 2), ai (idx 1), sound (idx 0).
    assert_eq!(cache.band_areas, vec![2, 1, 0]);

    // lane_agents bucketed into Model / Compiler / Emulator.
    assert_eq!(cache.agents_in_lane(Lane::Model).len(), 1);
    assert_eq!(cache.agents_in_lane(Lane::Compiler).len(), 1);
    assert_eq!(cache.agents_in_lane(Lane::Emulator).len(), 1);
}

#[test]
fn select_size_band_clears_open_areas_and_cached_band_functions() {
    let tmp = TempRepo::new("band_test");
    let (mut state, _task) = boot(tmp.root.clone(), None);
    state.size_band = 1;
    state.size_band_open.insert("uav".to_string());
    state.size_band_fns.insert(
        "uav".to_string(),
        (
            vec![FunctionInfo {
                address: 0x140000100,
                bytes: 16,
                state: FunctionState::Identical,
            }],
            10,
            4,
        ),
    );

    let _ = update(&mut state, Message::SelectSizeBand(2));
    assert_eq!(state.size_band, 2);
    assert_eq!(state.tab, Tab::SizeBand);
    assert!(state.size_band_open.is_empty());
    assert!(state.size_band_fns.is_empty());
}

#[test]
fn reveal_area_keeps_open_area_expanded_and_counts_non_free_headers() {
    let tmp = TempRepo::new("reveal_area");
    let index = tmp.sync_index();
    let (mut state, _task) = boot(tmp.root.clone(), None);
    state.index = Some(index);
    state.open_areas.insert("uav".to_string());
    state.tab = Tab::Agents;

    let _ = update(&mut state, Message::RevealArea("uav".to_string()));
    assert!(state.open_areas.contains("uav"));
    assert_eq!(state.sel_area.as_deref(), Some("uav"));
    assert_eq!(state.tab, Tab::Function);
    assert_eq!(state.tree_classes.get("uav").map(Vec::len), Some(2));
    // Excludes `free_140000900` from both numerator and denominator.
    assert_eq!(state.headers_have, 1);
    assert_eq!(state.headers_total, 1);
}

#[test]
fn reveal_class_populates_tree_classes_and_tree_fns_and_toggle_loads_classes() {
    let tmp = TempRepo::new("reveal_class");
    let index = tmp.sync_index();
    let (mut state, _task) = boot(tmp.root.clone(), None);
    state.index = Some(index.clone());
    state.tab = Tab::Agents;

    let _ = update(
        &mut state,
        Message::RevealClass("uav".to_string(), "UavPilot".to_string()),
    );
    assert!(state.open_areas.contains("uav"));
    assert!(
        state
            .open_classes
            .contains(&("uav".to_string(), "UavPilot".to_string()))
    );
    assert!(state.tree_classes.contains_key("uav"));
    let fns = state
        .tree_fns
        .get(&("uav".to_string(), "UavPilot".to_string()))
        .expect("tree_fns populated");
    assert_eq!(fns.len(), 2);
    assert_eq!(fns[0].address, 0x140000100);
    assert_eq!(fns[0].state, FunctionState::Identical);
    assert_eq!(fns[1].address, 0x140000120);
    assert_eq!(fns[1].state, FunctionState::Open);
    assert_eq!(state.sel_area.as_deref(), Some("uav"));
    assert_eq!(
        state.sel_class,
        Some(("uav".to_string(), "UavPilot".to_string()))
    );
    assert!(state.sel_fn.is_none());
    assert_eq!(state.tab, Tab::Function);

    // ToggleClass on an unloaded area also populates `tree_classes` (preventing 0/0/0 header).
    let (mut state2, _task2) = boot(tmp.root.clone(), None);
    state2.index = Some(index);
    let _ = update(
        &mut state2,
        Message::ToggleClass("uav".to_string(), "UavPilot".to_string()),
    );
    assert!(state2.tree_classes.contains_key("uav"));
    assert!(
        state2
            .tree_fns
            .contains_key(&("uav".to_string(), "UavPilot".to_string()))
    );
}

#[test]
fn filter_matches_typed_function_hits_without_hex_allocations() {
    let tmp = TempRepo::new("filter_hits");
    let index = tmp.sync_index();
    let (mut state, _task) = boot(tmp.root.clone(), None);
    state.data = Some(Data {
        snapshot: empty_snapshot(),
        areas: index.units.areas_overview(),
        costs: HashMap::new(),
        size_band_areas: Vec::new(),
    });
    state.index = Some(index);

    let _ = update(&mut state, Message::Filter("0x140000120".to_string()));
    assert!(state.hits.iter().any(|hit| matches!(
        hit,
        Hit::Function {
            area,
            stem,
            addr: 0x140000120,
            state: FunctionState::Open,
        } if area == "uav" && stem == "UavPilot"
    )));
}

#[test]
fn sync_error_sets_banner_and_live_tick_clears_it() {
    let (mut state, _task) = boot(PathBuf::from("nonexistent_repo_sync_err"), None);
    assert!(state.sync_error.is_none());

    let _ = update(&mut state, Message::SyncError("daemon offline".to_string()));
    assert_eq!(state.sync_error.as_deref(), Some("daemon offline"));

    let _ = update(&mut state, Message::LiveTick(LiveStatus::default()));
    assert!(state.sync_error.is_none());
}
