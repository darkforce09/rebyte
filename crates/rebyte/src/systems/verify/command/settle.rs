//! Decision rules for `verify --update` settlement and small text formatting helpers.

/// Action `verify --update` writes for one checked function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settle {
    /// Leave the recorded state unchanged.
    Keep,
    /// Promote a passing `review` function to this accepted state.
    Accept(&'static str),
    /// Promote a named `open`/`parked` function present in the unit's `.cpp` to this state.
    AcceptOpen(&'static str),
    /// Reopen a differing or named non-building function to `open`.
    Reopen,
}

/// Decides what `verify --update` writes for a function recorded as `state` with check `verdict`.
///
/// A `review` function settles either way unless the check `timed_out`, which accepts nothing.
/// An `equivalent` function that differs, or a function in a non-building unit, reopens only when
/// explicitly `named` via `--reopen`.
pub fn settle(state: &str, verdict: &str, timed_out: bool, named: bool) -> Settle {
    settle_with_accept(state, verdict, timed_out, named, false)
}

/// Like [`settle`], also promoting explicitly named `--accept` `open`/`parked` functions whose
/// manual C++ passes verification (`identical`, `equivalent`, or `not-covered` -> `review`).
pub(super) fn settle_with_accept(
    state: &str,
    verdict: &str,
    timed_out: bool,
    reopen_named: bool,
    accept_named: bool,
) -> Settle {
    if accept_named && matches!(state, "open" | "parked") {
        return match verdict {
            "identical" => Settle::AcceptOpen("identical"),
            "equivalent" if !timed_out => Settle::AcceptOpen("equivalent"),
            "not-covered" if !timed_out => Settle::AcceptOpen("review"),
            _ => Settle::Keep,
        };
    }
    match (state, verdict) {
        ("review", "identical") => Settle::Accept("identical"),
        ("review", "equivalent") if !timed_out => Settle::Accept("equivalent"),
        ("review", "differs") => Settle::Reopen,
        ("equivalent", "differs") if reopen_named => Settle::Reopen,
        ("identical" | "equivalent" | "review", "no-build" | "no-function") if reopen_named => {
            Settle::Reopen
        }
        _ => Settle::Keep,
    }
}

/// Formats an optional byte count, using `"-"` when absent.
pub(super) fn option_number(value: Option<usize>) -> String {
    value.map_or_else(|| "-".to_string(), |number| number.to_string())
}

/// Returns the first `keep` Unicode scalar values of `text`.
pub(super) fn head(text: &str, keep: usize) -> String {
    text.chars().take(keep).collect()
}
