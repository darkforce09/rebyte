//! Turn loop orchestrating one multi-turn tool-using agent session for a single function.

mod batch_run;
mod outcome;
mod page;
mod session_state;
mod tool_turn;
mod turn_loop;

use std::collections::HashMap;

use super::AgentOptions;
use super::tools::InspectLoopGuard;
use crate::engines::llm::{catalog, work_files};
use crate::systems::session::WarmCarry;
use outcome::{TurnFinish, finalize_session, record_and_report_turn};
use page::prepare_session_context;
pub(crate) use page::{AgentPageInputs, render_agent_page};
use rebyte_core::units as recipe;
use tool_turn::execute_tool_calls;
use turn_loop::{TurnStep, run_model_turn};

pub use batch_run::run_agent_batch;
pub use session_state::BestAttempt;
#[cfg(test)]
pub(super) use session_state::build_stateless_agent_prompt;
pub(super) use session_state::{
    ReviewCandidate, SessionState, format_not_covered_feedback, persist_best,
};

/// Runs the interactive tool-using agent session on one function (`address`, `size` B).
///
/// Returns the final outcome: `"identical"`, `"equivalent"`, `"not-covered"`,
/// `"equivalent-out-of-time"`, `"gave-up"`, `"loop-stopped"`, `"parked"`,
/// `"stopped"`, `"call-error"`, or the last failure verdict when
/// `park_on_exhaust` is false.
pub fn run_agent_session(
    unit: &mut recipe::UnitFile,
    address: u64,
    size: u64,
    prior_context: &str,
    options: &AgentOptions,
    baseline_identities: &mut HashMap<u64, String>,
) -> Result<String, crate::Error> {
    run_agent_session_with_warm(
        unit,
        address,
        size,
        prior_context,
        options,
        baseline_identities,
        None,
    )
}

/// Runs the interactive tool-using agent session on one function, optionally continuing a warm
/// provider session carried over from an exhausted same-model one-shot stage via [`WarmCarry`].
///
/// When `warm_carry` matches `options.model` and sits below the model's warm context cap, turn 1
/// sends a compact tool-unlock prompt on the existing `provider_session_id` (zero cold-start
/// penalty), transparently falling back to the full `AGENT_PAGE` if the provider rejects resume.
pub fn run_agent_session_with_warm(
    unit: &mut recipe::UnitFile,
    address: u64,
    size: u64,
    prior_context: &str,
    options: &AgentOptions,
    baseline_identities: &mut HashMap<u64, String>,
    warm_carry: Option<WarmCarry>,
) -> Result<String, crate::Error> {
    let (ctx, mut state) = prepare_session_context(unit, address, size, prior_context, options)?;
    let profile = catalog::resolve(&options.model);
    let max_ctx = WarmCarry::max_context_tokens_for(&profile);
    let (mut prompt, mut session, mut using_warm_carry) =
        if let Some(carry) = warm_carry.filter(|w| w.can_continue(options.model, max_ctx)) {
            let unlock = carry.build_tool_unlock_prompt(address, size, ctx.budget);
            let _ = work_files::write_text(&ctx.l3_dir.join("page-L3-warm.md"), &unlock);
            state.active_header = carry.best_header;
            (unlock, Some(carry.provider_session_id), true)
        } else {
            (ctx.base_page.clone(), None, false)
        };
    let mut stateless_history: Vec<(String, String)> = Vec::new();
    let mut loop_guard = InspectLoopGuard::new();
    let mut early_exit: Option<(&'static str, String)> = None;

    for turn in 1..=ctx.max_turns {
        if state.checks_used >= ctx.budget {
            break;
        }
        let step = run_model_turn(
            &ctx,
            unit,
            options,
            turn,
            &mut prompt,
            &mut session,
            &mut using_warm_carry,
            &mut stateless_history,
            &mut state,
            &mut loop_guard,
            &mut early_exit,
        )?;
        let (calls, log, started, loop_warning) = match step {
            TurnStep::ContinueNextTurn => continue,
            TurnStep::ReturnOutcome(out) => return Ok(out),
            TurnStep::BreakEarly => break,
            TurnStep::RunTools {
                calls,
                log,
                started,
                loop_warning,
            } => (calls, log, started, loop_warning),
        };

        let turn_result = execute_tool_calls(
            &ctx,
            unit,
            calls,
            loop_warning,
            &mut state,
            baseline_identities,
            &mut early_exit,
        )?;
        match record_and_report_turn(
            &ctx,
            &unit.name,
            turn,
            started,
            &log,
            turn_result,
            &early_exit,
            &state,
            &session,
            &mut stateless_history,
            &mut prompt,
        )? {
            TurnFinish::Continue => {}
            TurnFinish::Return(done) => return Ok(done),
            TurnFinish::BreakLoop => break,
        }
    }

    finalize_session(&ctx, unit, options, &state, early_exit)
}
