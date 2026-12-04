//! Unit tests for selection defaults and the per-function filter.

use std::collections::BTreeSet;

use super::*;

fn row(address: u64, bytes: u64, state: FunctionState) -> UnitFunction {
    UnitFunction {
        address,
        bytes,
        state,
        ..UnitFunction::default()
    }
}

#[test]
fn names_take_the_command_defaults() {
    let selection = Selection {
        names: vec!["audio".to_string()],
        ..Selection::default()
    };
    assert_eq!(selection.size_range(RUN_DEFAULTS).unwrap(), (0, 1000));
    assert_eq!(
        selection.size_range(AGENT_DEFAULTS).unwrap(),
        (1000, 1_000_000)
    );
    assert_eq!(selection.states(RUN_DEFAULTS), [FunctionState::Open]);
}

#[test]
fn a_function_turns_the_state_and_size_filters_off_unless_given() {
    let mut selection = Selection::function(0x1400);
    assert_eq!(selection.size_range(RUN_DEFAULTS).unwrap(), (0, u64::MAX));
    assert_eq!(
        selection.states(RUN_DEFAULTS),
        [
            FunctionState::Open,
            FunctionState::Parked,
            FunctionState::Review
        ]
    );
    selection.states = vec![WorkState::Parked];
    selection.max_bytes = Some(300);
    assert_eq!(selection.size_range(RUN_DEFAULTS).unwrap(), (0, 300));
    assert_eq!(selection.states(RUN_DEFAULTS), [FunctionState::Parked]);
}

#[test]
fn an_empty_size_range_is_refused() {
    let selection = Selection {
        names: vec!["audio".to_string()],
        min_bytes: Some(500),
        max_bytes: Some(500),
        ..Selection::default()
    };
    assert!(selection.size_range(RUN_DEFAULTS).is_err());
}

#[test]
fn the_filter_checks_state_size_and_address() {
    let filter = FunctionFilter {
        states: vec![FunctionState::Open],
        min_bytes: 10,
        max_bytes: 100,
        only: Some(BTreeSet::from([1, 2])),
        named: BTreeSet::new(),
    };
    assert!(filter.takes(&row(1, 50, FunctionState::Open)));
    assert!(!filter.takes(&row(1, 100, FunctionState::Open)));
    assert!(!filter.takes(&row(2, 50, FunctionState::Parked)));
    assert!(!filter.takes(&row(3, 50, FunctionState::Open)));
    assert_eq!(filter.size_text(), "in [10, 100) B");
}
