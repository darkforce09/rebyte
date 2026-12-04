//! Rules that map function verdicts to recorded unit states and parse waiver cells.

use std::collections::HashSet;

use rebyte_core::number_text::parse_hex;

/// Returns whether `verdict` keeps a function's recorded `state` valid.
pub fn holds(state: &str, verdict: &str) -> bool {
    match state {
        "identical" => verdict == "identical",
        "generated" | "library" | "equivalent" => {
            matches!(verdict, "identical" | "equivalent")
        }
        "review" => matches!(verdict, "identical" | "equivalent" | "not-covered"),
        _ => false,
    }
}

/// Returns the unit state earned by `verdict`, or `None` when the function stays unchanged.
///
/// An `equivalent` verdict from a check that `timed_out` rests only on partial runs and is
/// stored as `review` until settled with a larger budget.
pub fn state_for(verdict: &str, timed_out: bool) -> Option<&'static str> {
    match verdict {
        "identical" => Some("identical"),
        "equivalent" if !timed_out => Some("equivalent"),
        "equivalent" | "not-covered" => Some("review"),
        _ => None,
    }
}

/// Parses a comma-separated waiver cell (`0x1413ab910, 0x1413ab920`) into orig addresses.
pub fn parse_waiver(cell: &str) -> HashSet<u64> {
    cell.split(',')
        .filter_map(|part| parse_hex(part.trim()))
        .collect()
}
