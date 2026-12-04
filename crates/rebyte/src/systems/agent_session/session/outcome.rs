//! Per-turn call logging, progress printing, next-prompt assembly, and post-loop session parking.

use super::super::AgentOptions;
use super::page::SessionContext;
use super::session_state::{SessionState, build_stateless_agent_prompt};
use super::tool_turn::ToolTurnResult;
use crate::engines::llm::call_log::{self, CallRecord};
use rebyte_core::number_text;
use rebyte_core::units as recipe;

/// Control outcome after recording and reporting a tool-executing turn.
pub(super) enum TurnFinish {
    /// Proceed to the next turn with the updated prompt.
    Continue,
    /// Return immediately from `run_agent_session` with an accepted outcome.
    Return(String),
    /// Break out of the turn loop to run post-loop finalization (`give_up`).
    BreakLoop,
}

/// Records the turn's `CallRecord`, prints its progress summary, checks acceptance or early exit,
/// and prepares the next turn's prompt.
#[allow(clippy::too_many_arguments)]
pub(super) fn record_and_report_turn(
    ctx: &SessionContext,
    unit_name: &str,
    turn: u64,
    started: std::time::Instant,
    log: &CallRecord,
    result: ToolTurnResult,
    early_exit: &Option<(&'static str, String)>,
    state: &SessionState,
    session: &Option<String>,
    stateless_history: &mut Vec<(String, String)>,
    prompt: &mut String,
) -> Result<TurnFinish, crate::Error> {
    let address = ctx.address;
    let size = ctx.size;
    let budget = ctx.budget;

    let check_seconds = Some(call_log::py_round_int(started.elapsed().as_secs_f64()) as f64);
    let runs_col = result.turn_result.report.as_ref().map(|r| r.runs as u64);
    let coverage_col = result.turn_result.report.as_ref().map(|r| r.coverage);
    call_log::record(&CallRecord {
        check_seconds,
        outcome: result.turn_outcome.clone(),
        identical_bytes: result.turn_result.same.map(|s| s as u64),
        unit_bytes: result.turn_result.bytes.map(|b| b as u64),
        runs: runs_col,
        coverage: coverage_col,
        ..log.clone()
    })?;
    let extra_note = match early_exit {
        Some(("gave-up", reason)) => format!(" ({})", number_text::head(reason, 160)),
        _ => String::new(),
    };
    rebyte_core::job_context::emit_stdout(format!(
        "  {unit_name} {address:#x} ({size} B) L3 turn {turn} [check {}/{budget}] ({}): {}{extra_note}  out {} tokens",
        state.checks_used,
        result.turn_labels.join(", "),
        result.turn_outcome,
        log.output_tokens.unwrap_or(0),
    ));

    if let Some(done_outcome) = result.accepted {
        return Ok(TurnFinish::Return(done_outcome));
    }
    if early_exit.is_some() {
        return Ok(TurnFinish::BreakLoop);
    }

    let combined = format!(
        "{}\n\n[L3 budget: {}/{budget} checker runs used, {} remaining]",
        result.outputs.join("\n\n---\n\n"),
        state.checks_used,
        budget.saturating_sub(state.checks_used),
    );
    *prompt = if session.is_none() {
        stateless_history.push((result.turn_labels.join(", "), combined.clone()));
        build_stateless_agent_prompt(
            &ctx.base_page,
            stateless_history,
            state.best.as_ref(),
            &combined,
            state.checks_used,
            budget,
        )
    } else {
        combined
    };
    Ok(TurnFinish::Continue)
}

/// Finalizes an unaccepted session after budget exhaustion, `give_up`, or `loop-stopped`:
/// persists a compact `stuck_note.md` for future retries, marks the function `parked` when
/// `options.park_on_exhaust` is enabled, or returns the last outcome.
pub(super) fn finalize_session(
    ctx: &SessionContext,
    unit: &mut recipe::UnitFile,
    options: &AgentOptions,
    state: &SessionState,
    early_exit: Option<(&'static str, String)>,
) -> Result<String, crate::Error> {
    let address = ctx.address;
    let size = ctx.size;
    let budget = ctx.budget;

    // Persist a reusable stuck-note under `.rebyte/trials/` so a future retry
    // inherits what already failed without burning tokens repeating the same dead end.
    let stop_summary = match &early_exit {
        Some((kind, reason)) => format!("{kind}: {}", number_text::head(reason, 400)),
        None => format!(
            "exhausted ({}/{budget} checks, last={})",
            state.checks_used, state.last_outcome
        ),
    };
    let best_summary = state
        .best
        .as_ref()
        .map(|b| {
            format!(
                "Best prior draft: {} ({} agreeing runs, {}/{} identical bytes)\n",
                b.verdict, b.runs, b.same, b.bytes
            )
        })
        .unwrap_or_default();
    let note =
        format!("# Prior L3 Session Note ({address:#x})\n\nStatus: {stop_summary}\n{best_summary}");
    let _ = crate::engines::llm::work_files::write_text(&ctx.l3_dir.join("stuck_note.md"), &note);

    if options.park_on_exhaust {
        if let Some(row) = unit.row_mut(address) {
            row.state = recipe::FunctionState::Parked;
            // Keep `source` empty so `a3 verify` stays green.
        }
        rebyte_core::units::save_unit(unit, &ctx.core)?;
        let stop_desc = match early_exit {
            Some((kind, ref reason)) => format!("{kind}: {}", number_text::head(reason, 160)),
            None => "exhausted".to_string(),
        };
        rebyte_core::job_context::emit_stdout(format!(
            "  {} {address:#x} ({size} B) L3 {stop_desc} ({}/{budget} checks): marked parked{}",
            unit.name,
            state.checks_used,
            state
                .best
                .as_ref()
                .map(|b| format!(
                    " (best: {}, {} runs, {}/{} B)",
                    b.verdict, b.runs, b.same, b.bytes
                ))
                .unwrap_or_default(),
        ));
        return Ok("parked".to_string());
    }
    Ok(state.last_outcome.clone())
}
