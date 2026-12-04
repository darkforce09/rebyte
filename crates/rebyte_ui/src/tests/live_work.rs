//! Unit tests for joining live work-directory, compile, and emulator signals.

use rebyte_core::ui_data::{ActiveUnit, AttemptStep, CompileEntry, EmuEntry, SourceUnit};

use crate::state::live_work::{Activity, STALL_SECS, build};

fn unit(addr: u64, stage: AttemptStep, last: i64) -> ActiveUnit {
    ActiveUnit {
        area: "network".into(),
        stem: "NMMA_17".into(),
        addr,
        last_active_unix: last,
        stage_hint: String::new(),
        stage,
        tries: 2,
        recorded: 0,
    }
}

fn compile_for(addr: u64, start: i64) -> CompileEntry {
    CompileEntry {
        name: "NMMA_17__header_t2".into(),
        source: String::new(),
        pid: 1,
        start_unix: start,
        unit: Some(SourceUnit {
            area: "network".into(),
            stem: "NMMA_17".into(),
            address: addr,
            try_no: 2,
        }),
        header_probe: true,
    }
}

fn loose_compile(name: &str, header_probe: bool, start: i64) -> CompileEntry {
    CompileEntry {
        name: name.into(),
        source: String::new(),
        pid: 1,
        start_unix: start,
        unit: None,
        header_probe,
    }
}

#[test]
fn emulator_beats_compiler_beats_files() {
    let units = [
        unit(1, AttemptStep::Building, 100),
        unit(2, AttemptStep::Building, 100),
        unit(3, AttemptStep::CallingModel, 100),
    ];
    let emu = [EmuEntry {
        address: 1,
        run: 250,
        of: 5000,
        start_unix: 90,
    }];
    let live = build(&units, &[compile_for(2, 95)], &emu, 120);
    let by = |a| live.agent_for(a).expect("agent present").activity.clone();
    assert_eq!(by(1), Activity::Emulating { run: 250, of: 5000 });
    assert_eq!(by(2), Activity::Compiling { header: true });
    assert_eq!(by(3), Activity::CallingModel);
    assert_eq!(live.agent_for(3).expect("agent 3").try_no, 3);
    assert!(live.loose_compiles.is_empty() && live.loose_emu.is_empty());
}

#[test]
fn quiet_units_stall_but_signalled_ones_do_not() {
    let units = [
        unit(1, AttemptStep::CallingModel, 0),
        unit(2, AttemptStep::Building, 0),
    ];
    let live = build(&units, &[compile_for(2, 990)], &[], 1000);
    assert!(live.agent_for(1).expect("agent 1").stalled);
    assert!(!live.agent_for(2).expect("agent 2").stalled);
    assert_eq!(live.working_count(), 1);
    assert_eq!(live.stalled_count(), 1);
}

#[test]
fn unmatched_signals_stay_visible() {
    let live = build(
        &[],
        &[compile_for(9, 1)],
        &[EmuEntry {
            address: 9,
            run: 0,
            of: 1,
            start_unix: 0,
        }],
        2,
    );
    assert_eq!(live.loose_compiles.len(), 1);
    assert_eq!(live.loose_emu.len(), 1);
    assert!(live.is_live());
}

#[test]
fn quiet_header_folders_drop_out() {
    let live = build(&[unit(0, AttemptStep::Writing, 0)], &[], &[], 1000);
    assert!(live.agents.is_empty());
    let live = build(&[unit(0, AttemptStep::Writing, 990)], &[], &[], 1000);
    assert_eq!(live.agents[0].target(), "class header");
}

#[test]
fn judged_tries_leave_the_compiler_lane() {
    let mut header = unit(0, AttemptStep::Building, 990);
    header.recorded = 2;
    let mut function = unit(5, AttemptStep::Building, 990);
    function.recorded = 2;
    let live = build(&[header, function], &[], &[], 1000);
    assert_eq!(live.agents.len(), 1);
    assert_eq!(live.agents[0].activity, Activity::Preparing);
}

#[test]
fn compile_matches_fallback_name_variants_without_source_unit() {
    let units = [
        unit(0x140000100, AttemptStep::Building, 100),
        ActiveUnit {
            area: "uav".into(),
            stem: "UavPilot".into(),
            addr: 0x140000200,
            last_active_unix: 100,
            stage_hint: String::new(),
            stage: AttemptStep::Building,
            tries: 1,
            recorded: 0,
        },
        ActiveUnit {
            area: "ai".into(),
            stem: "Brain".into(),
            addr: 0x140000300,
            last_active_unix: 100,
            stage_hint: String::new(),
            stage: AttemptStep::Building,
            tries: 1,
            recorded: 0,
        },
        ActiveUnit {
            area: "sound".into(),
            stem: "Mixer".into(),
            addr: 0,
            last_active_unix: 100,
            stage_hint: String::new(),
            stage: AttemptStep::Building,
            tries: 1,
            recorded: 0,
        },
    ];
    let compiles = [
        loose_compile("NMMA_17__140000100_t2", false, 101),
        loose_compile("uav__UavPilot", false, 102),
        loose_compile("Brain", false, 103),
        loose_compile("Mixer__header_t1", true, 104),
        loose_compile("unrelated__140000999_t1", false, 105),
    ];
    let live = build(&units, &compiles, &[], 120);
    assert_eq!(
        live.agent_for(0x140000100).expect("hex suffix").activity,
        Activity::Compiling { header: false }
    );
    assert_eq!(
        live.agent_for(0x140000200).expect("area__stem").activity,
        Activity::Compiling { header: false }
    );
    assert_eq!(
        live.agent_for(0x140000300).expect("exact stem").activity,
        Activity::Compiling { header: false }
    );
    assert!(live.agents.iter().any(|a| a.stem == "Mixer"
        && a.is_header()
        && a.activity == Activity::Compiling { header: true }));
    assert_eq!(live.loose_compiles.len(), 1);
    assert_eq!(live.loose_compiles[0].name, "unrelated__140000999_t1");
}

#[test]
fn update_stalled_transitions_quiet_units_and_drops_quiet_headers_in_memory() {
    let units = [
        unit(1, AttemptStep::CallingModel, 1000),
        unit(2, AttemptStep::Building, 1000),
        unit(0, AttemptStep::Writing, 1000),
    ];
    let mut live = build(&units, &[compile_for(2, 1000)], &[], 1010);
    assert_eq!(live.working_count(), 3);
    assert_eq!(live.stalled_count(), 0);

    // At the exact boundary (now - since == STALL_SECS), nothing stalls yet.
    assert!(!live.update_stalled(1000 + STALL_SECS));
    assert_eq!(live.working_count(), 3);

    // One second later: unsignalled function stalls, unsignalled header drops, signalled stays live.
    assert!(live.update_stalled(1000 + STALL_SECS + 1));
    assert!(live.agent_for(1).expect("agent 1").stalled);
    assert!(!live.agent_for(2).expect("agent 2").stalled);
    assert!(!live.agents.iter().any(|a| a.is_header()));
    assert_eq!(live.working_count(), 1);
    assert_eq!(live.stalled_count(), 1);

    // Subsequent ticks with no transitions return false.
    assert!(!live.update_stalled(1000 + STALL_SECS + 2));
}

#[test]
fn a_long_named_unit_matches_its_short_trial_folder() {
    let stem = "InvokerLambda__public__void___cdecl_ParaglideAuto__AIPilot_AIBrain____ptr64_float";
    let folder = rebyte_core::workspace::trial_stem_folder(stem);
    assert_ne!(folder, stem);
    let mut long_named = unit(7, AttemptStep::Building, 100);
    long_named.stem = stem.into();
    let mut compile = compile_for(7, 95);
    compile.unit = Some(SourceUnit {
        area: "network".into(),
        stem: folder,
        address: 7,
        try_no: 2,
    });
    let live = build(&[long_named], &[compile], &[], 120);
    assert_eq!(
        live.agent_for(7).expect("agent present").activity,
        Activity::Compiling { header: true }
    );
    assert!(live.loose_compiles.is_empty());
}
