//! Unit tests for state transition rules, waiver parsing, timeout detection, and log tailing.

use std::collections::{HashMap, HashSet};

use super::compile::tail;
use super::*;
use crate::systems::verify::emulation_check;

#[test]
fn holds_matches_python_holds_table() {
    assert!(holds("identical", "identical"));
    assert!(!holds("identical", "equivalent"));
    for state in ["generated", "library", "equivalent"] {
        assert!(holds(state, "identical"));
        assert!(holds(state, "equivalent"));
        assert!(!holds(state, "not-covered"));
        assert!(!holds(state, "differs"));
    }
    for verdict in ["identical", "equivalent", "not-covered"] {
        assert!(holds("review", verdict));
    }
    assert!(!holds("review", "differs"));
    for state in ["open", "parked", "no-such-state"] {
        for verdict in [
            "identical",
            "equivalent",
            "not-covered",
            "differs",
            "no-build",
            "no-function",
        ] {
            assert!(
                !holds(state, verdict),
                "{state} holds nothing, not {verdict}"
            );
        }
    }
    assert!(!holds("equivalent", "no-build"));
}

#[test]
fn state_for_matches_python_when_the_check_finished() {
    assert_eq!(state_for("identical", false), Some("identical"));
    assert_eq!(state_for("equivalent", false), Some("equivalent"));
    assert_eq!(state_for("not-covered", false), Some("review"));
    for verdict in ["differs", "no-build", "no-function", ""] {
        assert_eq!(state_for(verdict, false), None);
    }
}

#[test]
fn an_equivalent_from_a_check_out_of_time_is_stored_as_review() {
    assert_eq!(state_for("equivalent", true), Some("review"));
    // Identical bytes need no runs, and `not-covered` is `review` either way.
    assert_eq!(state_for("identical", true), Some("identical"));
    assert_eq!(state_for("not-covered", true), Some("review"));
    for verdict in ["differs", "no-build", "no-function", ""] {
        assert_eq!(state_for(verdict, true), None);
    }
}

#[test]
fn waiver_parses_cells_and_ignores_blanks() {
    assert_eq!(parse_waiver(""), HashSet::new());
    assert_eq!(parse_waiver(" , ,"), HashSet::new());
    assert_eq!(
        parse_waiver("0x1413ab910,0x1413AB920"),
        HashSet::from([0x1413ab910, 0x1413ab920])
    );
    assert_eq!(
        parse_waiver("  1413ab910 , not-hex ,"),
        HashSet::from([0x1413ab910])
    );
}

fn result_stopped(stopped: &str) -> FunctionCheck {
    FunctionCheck {
        verdict: "not-covered".to_string(),
        report: Some(emulation_check::Report {
            verdict: "not-covered".to_string(),
            seed: 0,
            detail: Vec::new(),
            runs: 15,
            skipped: 0,
            coverage: 0.967,
            missed: Vec::new(),
            missed_total: 0,
            statuses: HashMap::new(),
            stopped: stopped.to_string(),
            seconds: 150.2,
            signature: String::new(),
            cached: false,
            divergence: None,
        }),
        ..FunctionCheck::default()
    }
}

#[test]
fn only_a_time_budget_stop_counts_as_timed_out() {
    assert!(result_stopped(TIME_BUDGET).timed_out());
    assert!(!result_stopped("all runs done").timed_out());
    assert!(!result_stopped("every instruction reached").timed_out());
    assert!(!FunctionCheck::default().timed_out());
}

#[test]
fn the_time_budget_defaults_to_the_python_one() {
    assert_eq!(SECONDS, 150);
    // The emulator loop names its stop with this exact text.
    assert!(
        include_str!("../emulation_check/runner/seed_loop.rs")
            .contains(&format!("stopped = \"{TIME_BUDGET}\";"))
    );
}

#[test]
fn tail_keeps_the_end() {
    assert_eq!(tail("short", 3000), "short");
    assert_eq!(tail("abcdef", 3), "def");
    assert_eq!(tail("", 10), "");
}

#[test]
fn check_config_defaults_and_overrides_without_global_state() {
    assert_eq!(
        CheckConfig::default(),
        CheckConfig {
            runs: RUNS,
            seconds: SECONDS,
        }
    );
    assert_eq!(CheckConfig::with_seconds(None), CheckConfig::default());
    assert_eq!(
        CheckConfig::with_seconds(Some(0)),
        CheckConfig {
            runs: RUNS,
            seconds: 1,
        }
    );
    assert_eq!(
        CheckConfig::with_seconds(Some(45)),
        CheckConfig {
            runs: RUNS,
            seconds: 45,
        }
    );
}

#[test]
fn shadow_tu_strips_large_sibling_bodies_while_preserving_preamble_and_externs() {
    let mut big = String::from("#include \"world/Entity.h\"\nextern int DAT_141000000;\n\n");
    for i in 0..40u64 {
        big.push_str(&format!(
            "// ---- {:#x}\nextern void FUN_140009999(int);\nint Entity::FUN_{:x}() {{ return {}; }}\n\n",
            0x140001000 + i * 0x20,
            0x140001000 + i * 0x20,
            i
        ));
    }
    assert!(big.len() > SHADOW_TU_MIN_BYTES);
    let shadow = build_shadow_source(
        &big,
        0x140099990,
        "int Entity::FUN_140099990() { return DAT_141000000; }",
    )
    .expect("shadow source");
    assert!(shadow.contains("#include \"world/Entity.h\""), "{shadow}");
    assert!(shadow.contains("extern int DAT_141000000;"), "{shadow}");
    assert!(
        shadow.contains("extern void FUN_140009999(int);"),
        "{shadow}"
    );
    assert!(shadow.contains("FUN_140099990"), "{shadow}");
    assert!(!shadow.contains("FUN_140001000"), "{shadow}");
    assert!(
        shadow.len() < 400,
        "shadow should stay tiny: {}",
        shadow.len()
    );

    // Small sources bypass shadow TU.
    assert!(
        build_shadow_source(
            "#include \"a.h\"\n// ---- 0x140001000\nint f() { return 1; }\n",
            0x140002000,
            "int g() { return 2; }"
        )
        .is_none()
    );
}

#[test]
fn source_check_refuses_hole_placeholder_before_compiling() {
    let dir = tempfile::tempdir().expect("tempdir");
    let src_path = dir.path().join("Foo.cpp");
    std::fs::write(
        &src_path,
        "#include \"shared/Foo.h\"\nvoid FUN_140001000() {\n  HOLE_0x120();\n}\n",
    )
    .expect("write cpp");
    let unit = rebyte_core::units::UnitFile {
        name: "Foo".to_string(),
        area: "shared".to_string(),
        stem: "Foo".to_string(),
        rows: vec![rebyte_core::units::UnitFunction {
            address: 0x140001000,
            bytes: 64,
            state: rebyte_core::units::FunctionState::Open,
            source: "src/shared/Foo.cpp".to_string(),
            symbol: String::new(),
            flags: String::new(),
            waiver: Vec::new(),
        }],
    };
    let verdicts = judge(
        &unit,
        &src_path,
        Some(&[0x140001000]),
        &[],
        Some("hole_test"),
        10,
    )
    .expect("law 2 guard should return verdict without invoking MSVC");
    let check = verdicts.get(&0x140001000).expect("row verdict");
    assert_eq!(check.verdict, "refused-hole-placeholder");
    assert!(
        check
            .text
            .as_deref()
            .is_some_and(|t| t.contains("HOLE_0x120")),
        "{:?}",
        check.text
    );
}

#[test]
fn preflight_settled_baseline_reports_missing_source_without_compiling() {
    let dir = tempfile::tempdir().expect("tempdir");
    let missing = dir.path().join("Missing.cpp");
    let unit = rebyte_core::units::UnitFile {
        name: "free_141a95df0".to_string(),
        area: "unreached".to_string(),
        stem: "free_141a95df0".to_string(),
        rows: vec![rebyte_core::units::UnitFunction {
            address: 0x141a95df0,
            bytes: 196,
            state: rebyte_core::units::FunctionState::Review,
            source: "src/unreached/free_141a95df0.cpp".to_string(),
            symbol: String::new(),
            flags: String::new(),
            waiver: Vec::new(),
        }],
    };
    let mut baseline = HashMap::new();
    // Empty settled list passes cleanly.
    assert!(
        preflight_settled_baseline(&unit, &missing, &[], &mut baseline)
            .unwrap()
            .is_empty()
    );
    // Missing baseline file fails fast with an actionable diagnostic.
    let issues = preflight_settled_baseline(&unit, &missing, &[0x141a95df0], &mut baseline)
        .expect("preflight should return diagnostic without error");
    assert_eq!(issues.len(), 1);
    assert!(issues[0].contains("0x141a95df0"), "{issues:?}");
    assert!(baseline.is_empty());
}
