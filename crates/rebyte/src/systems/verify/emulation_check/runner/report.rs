//! Check options, targets, progress callbacks, reports, and divergence summaries.

use std::collections::HashMap;
use std::path::Path;

/// How a check runs: how many seeds, how much agreement and coverage a verdict needs.
#[derive(Debug, Clone)]
pub struct Options {
    pub runs: u64,
    pub min_runs: u64,
    pub min_coverage: f64,
    pub seconds: f64,
    /// Require bit-exact IEEE-754 float/double equality (rejecting `-0.0` vs `+0.0` and
    /// differing NaN payloads) and run the 256-seed IEEE-754 corner-case bank.
    pub strict_float: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            runs: 5000,
            min_runs: 5000,
            min_coverage: 1.0,
            seconds: 150.0,
            strict_float: false,
        }
    }
}

/// Which observation of a failing seed differs first between the game and our candidate.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DivergenceKind {
    /// The game's run faults and ours does not.
    GameFault,
    /// Our run faults and the game's does not.
    OurFault,
    /// One run hangs and the other ends.
    Hang,
    /// A memory write differs.
    Write,
    /// An outgoing call, or one of its arguments, differs.
    Call,
    /// The return value differs.
    Return,
    #[default]
    Other,
}

impl DivergenceKind {
    /// The kind's name as it appears in reports and run totals.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GameFault => "game-fault",
            Self::OurFault => "our-fault",
            Self::Hang => "hang",
            Self::Write => "write",
            Self::Call => "call",
            Self::Return => "return",
            Self::Other => "other",
        }
    }
}

/// Rich diagnostic report for the first failing seed:
/// the failing run's arguments, key memory values read by the game,
/// the game's calls up to the divergence, and the first differing call,
/// write, return value, or status.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Divergence {
    /// Input arguments passed on entry for the failing seed.
    pub inputs: Vec<String>,
    /// Key non-stack memory values read by the game's function.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub memory_reads: Vec<String>,
    /// The game's outgoing calls up to (and including) the divergence point.
    /// Formatted orig calls around the first difference.
    #[serde(rename = "game_calls", default, skip_serializing_if = "Vec::is_empty")]
    pub orig_calls: Vec<String>,
    /// Our function's outgoing calls when the call sequence or arguments diverged.
    /// Formatted recomp calls around the first difference.
    #[serde(rename = "our_calls", default, skip_serializing_if = "Vec::is_empty")]
    pub recomp_calls: Vec<String>,
    /// The earliest observed divergence (status, call, write, or return value).
    pub first_difference: String,
    /// Which observation `first_difference` is about.
    #[serde(default)]
    pub kind: DivergenceKind,
    /// Coalesced differing memory writes in execution order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub write_diffs: Vec<String>,
    /// Bounded backward causal dataflow slice in the game function leading to `first_difference`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub orig_slice: Vec<String>,
    /// Bounded backward causal dataflow slice in our function leading to `first_difference`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recomp_slice: Vec<String>,
    /// Aligned region checkpoint comparison and hang-loop localization summary (<= 6 lines).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub region_checkpoints: Vec<String>,
}

/// One check's verdict and the evidence for it.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Report {
    pub verdict: String,
    pub seed: u64,
    pub detail: Vec<String>,
    pub runs: usize,
    pub skipped: usize,
    pub coverage: f64,
    pub missed: Vec<String>,
    /// Total unreached instruction count (may exceed `missed.len()`, which is capped at
    /// `MISSED_LISTED`).
    #[serde(default)]
    pub missed_total: usize,
    pub statuses: HashMap<String, usize>,
    pub stopped: String,
    pub seconds: f64,
    pub signature: String,
    #[serde(default)]
    pub cached: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub divergence: Option<Divergence>,
}

/// One check's inputs: which function, and where its context lives.
///
/// `undecorated` maps decorated names to their declarations (from the compiler's own
/// undecorator); `export` is the `ghidra.db` SQLite file (for vftable placement); `cache` is
/// the `rebyte.db` SQLite path for persisting verdicts when given.
#[derive(Debug, Clone, Copy)]
pub struct Target<'a> {
    pub address: u64,
    pub size: usize,
    pub decorated: &'a str,
    pub symbols: &'a HashMap<String, u64>,
    pub undecorated: &'a HashMap<String, String>,
    pub export: &'a Path,
    pub cache: Option<&'a Path>,
    pub options: &'a Options,
    /// Live tick, or `None` to keep the check silent.
    pub progress: Option<ProgressCallback<'a>>,
}

/// Live tick `(completed, total)` every 250 runs, for the dashboard's emulator
/// line. A newtype so `Target` keeps its `Debug`/`Clone`/`Copy` derives.
#[derive(Clone, Copy)]
pub struct ProgressCallback<'a>(pub &'a dyn Fn(u64, u64));

impl std::fmt::Debug for ProgressCallback<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ProgressCallback(..)")
    }
}
