//! Deduplicated turn lifecycle guards shared by `model_loop` and `agent_session`:
//! - [`InspectLoopGuard`] for repeated / runaway read-only inspection turns,
//! - [`check_candidate_guards`] for pre-compile raw-offset / forbidden-macro / header-patch checks,
//! - [`StopBudget`] + [`check_stopped`] for deadline, token-budget, and quota-outage checks.

use std::collections::HashSet;

use crate::engines::llm::model_reply::{
    HeaderEdit, forbidden_symbol_macro, hole_placeholder_refusal, raw_offsets,
    resolve_session_header_edit,
};
use crate::engines::llm::stop_rules;
use rebyte_core::units as recipe;

/// Extra non-check model turns allowed for read-only inspection (`disasm`,
/// `pseudo`, `data`, `read_file`) before hard-capping a session.
pub const MAX_INSPECT_TURNS: u64 = 12;

/// Maximum consecutive read-only / non-check turns allowed without a `check`,
/// `diagnose_seed`, or `finish_review`.
pub const MAX_CONSECUTIVE_READONLY_TURNS: u64 = 5;

/// Standard session note appended to failure feedback when an earlier trial header edit remains
/// active across turns.
pub const ACTIVE_HEADER_NOTE: &str = "\n\nNote: your earlier trial header edit in this session is still active for retries; send a `// HEADER_PATCH` against it (or a full `// HEADER`) if you want to modify or revert it.";

/// Canonical fingerprint of a read-only inspection tool call used to detect
/// repeated or ping-ponging inspection loops.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ReadOnlyKey {
    /// Disassembly window at `(target, bytes)`.
    Disasm { target: u64, bytes: usize },
    /// Decompiled pseudo-C lookup at `address`.
    Pseudo { address: u64 },
    /// Static binary data inspection at `(address, bytes)`.
    Data { address: u64, bytes: usize },
    /// Workspace source/header read over `[start_line, end_line]`.
    ReadFile {
        path: String,
        start_line: usize,
        end_line: usize,
    },
}

/// Decision returned by [`InspectLoopGuard`] after observing one non-check turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InspectLoopVerdict {
    /// Proceed with the turn, optionally appending a warning to tool output.
    Continue(Option<String>),
    /// Immediately stop the session with the given explanation.
    Abort(String),
}

/// Guards a tool-using session against runaway read-only tool loops:
/// - aborts immediately when a read-only turn repeats or ping-pongs previously
///   executed read-only calls without an intervening `check` / `diagnose_seed`,
/// - caps consecutive non-check turns at [`MAX_CONSECUTIVE_READONLY_TURNS`], and
/// - caps total non-check turns per session at [`MAX_INSPECT_TURNS`].
#[derive(Debug, Default)]
pub struct InspectLoopGuard {
    consecutive_readonly: u64,
    total_inspect: u64,
    seen_since_check: HashSet<ReadOnlyKey>,
}

impl InspectLoopGuard {
    /// Creates a fresh read-only loop guard with zero counters.
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets consecutive read-only counters and seen keys after a productive check/action turn.
    pub fn record_productive_turn(&mut self) {
        self.consecutive_readonly = 0;
        self.seen_since_check.clear();
    }

    /// Records a turn that emitted neither a valid tool call nor a code block.
    pub fn record_no_tool_turn(&mut self) -> InspectLoopVerdict {
        self.record_readonly_turn(&[])
    }

    /// Records a pure read-only inspection turn and decides whether to continue or abort.
    pub fn record_readonly_turn(&mut self, keys: &[ReadOnlyKey]) -> InspectLoopVerdict {
        self.consecutive_readonly += 1;
        self.total_inspect += 1;

        if !keys.is_empty() && keys.iter().all(|k| self.seen_since_check.contains(k)) {
            return InspectLoopVerdict::Abort(
                "repeated/ping-ponging read-only tool call(s) without an intervening check"
                    .to_string(),
            );
        }
        if self.consecutive_readonly > MAX_CONSECUTIVE_READONLY_TURNS {
            return InspectLoopVerdict::Abort(format!(
                "exceeded {MAX_CONSECUTIVE_READONLY_TURNS} consecutive read-only turns without check/diagnose_seed"
            ));
        }
        if self.total_inspect > MAX_INSPECT_TURNS {
            return InspectLoopVerdict::Abort(format!(
                "exceeded {MAX_INSPECT_TURNS} total read-only inspection turns in this L3 session"
            ));
        }

        for key in keys {
            self.seen_since_check.insert(key.clone());
        }

        if self.consecutive_readonly == MAX_CONSECUTIVE_READONLY_TURNS {
            return InspectLoopVerdict::Continue(Some(format!(
                "[Warning: reached {MAX_CONSECUTIVE_READONLY_TURNS}/{MAX_CONSECUTIVE_READONLY_TURNS} consecutive inspection turns. Your next turn MUST call `check`, `diagnose_seed`, `finish_review`, or `give_up`, or this session will abort.]"
            )));
        }
        if self.total_inspect == MAX_INSPECT_TURNS {
            return InspectLoopVerdict::Continue(Some(format!(
                "[Warning: reached {MAX_INSPECT_TURNS}/{MAX_INSPECT_TURNS} total read-only inspection turns for this session. Remaining turns must call `check`, `diagnose_seed`, `finish_review`, or `give_up`.]"
            )));
        }
        InspectLoopVerdict::Continue(None)
    }
}

/// Pre-compile rejection produced by [`check_candidate_guards`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreCompileRejection {
    /// Reply lacked a `// UNIT` C++ block.
    NoBlock,
    /// Candidate C++ body used prohibited raw `this + offset` pointer arithmetic.
    RawOffsets(String),
    /// Candidate C++ body still contains unfilled `HOLE_` skeleton placeholder(s) (Law 2).
    HolePlaceholder(String),
    /// Candidate header defined a forbidden symbol macro (`#define FUN_...` / `DAT_...`).
    ForbiddenHeaderMacro(String),
    /// Applying a `// HEADER_PATCH` or `// HEADER_FIELDS` directive failed.
    HeaderPatchFailed(String),
}

impl PreCompileRejection {
    /// Returns the canonical outcome label stored in telemetry for this rejection.
    pub const fn outcome_label(&self) -> &'static str {
        match self {
            Self::NoBlock => "no-block",
            Self::RawOffsets(_) | Self::ForbiddenHeaderMacro(_) => "refused-raw-offsets",
            Self::HolePlaceholder(_) => "refused-hole-placeholder",
            Self::HeaderPatchFailed(_) => "header-patch-failed",
        }
    }

    /// Returns the human-readable diagnostic message returned to the model.
    pub fn feedback(self, no_block_msg: &str) -> String {
        match self {
            Self::NoBlock => no_block_msg.to_string(),
            Self::RawOffsets(msg)
            | Self::HolePlaceholder(msg)
            | Self::ForbiddenHeaderMacro(msg)
            | Self::HeaderPatchFailed(msg) => msg,
        }
    }
}

/// Runs the shared pre-compile candidate guards (`// UNIT` presence, `raw_offsets`,
/// `hole_placeholder_refusal`, `resolve_session_header_edit`, and `forbidden_symbol_macro`)
/// and returns `(raw_code, resolved_header_text)` when safe to compile.
pub fn check_candidate_guards<'a>(
    unit: &recipe::UnitFile,
    raw_header: &str,
    active_header: Option<&str>,
    header_edit: Option<&HeaderEdit>,
    code: Option<&'a str>,
) -> Result<(&'a str, Option<String>), PreCompileRejection> {
    let Some(raw_code) = code else {
        return Err(PreCompileRejection::NoBlock);
    };
    let refusal = raw_offsets(unit, raw_code);
    if !refusal.is_empty() {
        return Err(PreCompileRejection::RawOffsets(refusal));
    }
    let hole_refusal = hole_placeholder_refusal(raw_code);
    if !hole_refusal.is_empty() {
        return Err(PreCompileRejection::HolePlaceholder(hole_refusal));
    }
    let resolved_header = resolve_session_header_edit(raw_header, active_header, header_edit)
        .map_err(PreCompileRejection::HeaderPatchFailed)?;
    if let Some(ref hdr) = resolved_header {
        let macro_refusal = forbidden_symbol_macro(hdr);
        if !macro_refusal.is_empty() {
            return Err(PreCompileRejection::ForbiddenHeaderMacro(macro_refusal));
        }
    }
    Ok((raw_code, resolved_header))
}

/// Shared stop-rule budget parameters checked before every model turn.
#[derive(Debug, Clone, Default)]
pub struct StopBudget<'a> {
    /// Quota group / provider pool name checked for pause or outage.
    pub pool: Option<&'a str>,
    /// Optional wall-clock Unix epoch deadline.
    pub deadline: Option<f64>,
    /// Optional output-token budget cap.
    pub token_budget: Option<u64>,
    /// Starting telemetry call offset for token-budget accounting.
    pub calls_offset: u64,
}

/// Returns `Ok(true)` if any stop condition (user stop, quota outage, deadline, or token budget)
/// has fired for `budget`.
pub fn check_stopped(budget: &StopBudget<'_>) -> Result<bool, crate::Error> {
    Ok(!stop_rules::stopped_for(
        budget.pool,
        budget.deadline,
        budget.token_budget,
        budget.calls_offset,
    )?
    .is_empty())
}
