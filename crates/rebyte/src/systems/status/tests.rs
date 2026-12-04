//! Unit tests for fixed-width CLI status tables.

use rebyte_core::units::{FunctionState, UnitFile, UnitFunction};

use super::status_render;

fn unit(area: &str, rows: &[(&str, u64)]) -> UnitFile {
    UnitFile {
        area: area.to_string(),
        stem: "Thing".to_string(),
        name: "Thing".to_string(),
        rows: rows
            .iter()
            .enumerate()
            .map(|(index, (state, bytes))| UnitFunction {
                address: 0x140001000 + index as u64 * 0x10,
                bytes: *bytes,
                state: FunctionState::parse(state).expect("valid test state"),
                ..UnitFunction::default()
            })
            .collect(),
    }
}

#[test]
fn unknown_states_are_rejected_at_parse_time() {
    assert!(FunctionState::parse("spaceship").is_err());
}

#[test]
fn status_render_format_is_python_shaped() {
    let unit = UnitFile {
        area: "render".to_string(),
        stem: "Thing".to_string(),
        name: "Thing".to_string(),
        rows: vec![
            UnitFunction::new(0x140001000, 1000, FunctionState::Open),
            UnitFunction::new(0x140002000, 3000, FunctionState::Identical),
        ],
    };
    let mut out = String::new();
    assert_eq!(status_render(&[unit], None, &mut out), 0);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].starts_with(&" ".repeat(28)));
    assert!(lines[0].contains("open"));
    assert!(lines[0].ends_with("      done"));
    assert!(lines[1].starts_with("render"));
    assert!(lines[1].contains("75.00%"));
}

#[test]
fn status_no_units_is_exit_1() {
    let mut out = String::new();
    assert_eq!(status_render(&[], Some("nope"), &mut out), 1);
    assert_eq!(out, "no area or class named nope\n");
}

#[test]
fn status_render_skips_empty_units_and_emits_total_for_multiple_areas() {
    let units = vec![
        unit("alpha", &[("identical", 1000), ("open", 1000)]),
        unit("empty", &[]),
        unit("beta", &[("equivalent", 2000)]),
    ];
    let mut out = String::new();
    assert_eq!(status_render(&units, None, &mut out), 0);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 4, "{out}");
    assert!(!out.contains("empty"), "{out}");
    assert!(lines[1].starts_with("alpha") && lines[1].contains("50.00%"));
    assert!(lines[2].starts_with("beta") && lines[2].contains("100.00%"));
    assert!(lines[3].starts_with("TOTAL") && lines[3].contains("75.00%"));
}
