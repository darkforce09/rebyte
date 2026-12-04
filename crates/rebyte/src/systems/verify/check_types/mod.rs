//! Shared per-function verification types, check budgets, and execution configuration.

use super::emulation_check::Report;
use crate::engines::binary::constant_guard::HandedObjects;

/// Default number of seeded emulator runs required for a full equivalence check.
pub const RUNS: u64 = 5000;

/// Default wall-clock budget in seconds for one function's emulator check.
pub const SECONDS: u64 = 150;

/// Stop reason reported by the emulator when a check exhausts its time budget.
pub const TIME_BUDGET: &str = "time budget";

/// Per-check execution budget (`runs` seeds and `seconds` wall-clock cap).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckConfig {
    /// Target number of seeded emulator runs.
    pub runs: u64,
    /// Wall-clock time budget in seconds per function check.
    pub seconds: u64,
}

impl CheckConfig {
    /// Builds a check config with default run count and an optional wall-clock override in seconds.
    pub fn with_seconds(seconds: Option<u64>) -> Self {
        Self {
            runs: RUNS,
            seconds: seconds.map(|s| s.max(1)).unwrap_or(SECONDS),
        }
    }
}

impl Default for CheckConfig {
    fn default() -> Self {
        Self {
            runs: RUNS,
            seconds: SECONDS,
        }
    }
}

/// One function's verdict and supporting evidence: byte-comparison counts, disassembly diff,
/// emulator report, compiler error output, and signed-waiver metadata.
#[derive(Debug, Clone, Default)]
pub struct FunctionCheck {
    /// Outcome verdict (`identical`, `equivalent`, `not-covered`, `differs`, `no-build`, `no-function`).
    pub verdict: String,
    /// Number of matching bytes from static byte comparison, when run.
    pub same: Option<usize>,
    /// Total compiled function byte length from static byte comparison, when run.
    pub bytes: Option<usize>,
    /// Diagnostic notes from byte comparison or object lookup.
    pub notes: Vec<String>,
    /// Disassembly diff lines produced when the verdict is `differs`.
    pub diff: Vec<String>,
    /// Instruction-level similarity metrics computed alongside `diff`, when available.
    pub diff_metrics: Option<crate::engines::binary::disasm::DiffMetrics>,
    /// Emulation report when the function reached the emulator check.
    pub report: Option<Report>,
    /// Formatted compiler error output when the verdict is `no-build`.
    pub text: Option<String>,
    /// Signer name when a signed waiver promoted `not-covered` to `equivalent`.
    pub waived_by: Option<String>,
    /// Number of missed instructions covered by the signed waiver.
    pub waived_count: usize,
    /// True when `row.waiver` covers the missed instructions but lacks a signed ledger entry.
    pub unsigned_waiver: bool,
    /// For a function with unreached code: what our declarations say of the objects its calls
    /// are handed, which the proof that such code cannot run reads.
    pub handed: HandedObjects,
}

impl FunctionCheck {
    /// Returns `true` when the emulator stopped on its time budget instead of finishing all seeds.
    pub fn timed_out(&self) -> bool {
        self.report
            .as_ref()
            .is_some_and(|report| report.stopped == TIME_BUDGET)
    }
}
