//! Single model turn of an agent session: stop checks, model call, truncation/error handling, and loop guard.

use super::super::AgentOptions;
use super::super::tools::{
    InspectLoopGuard, InspectLoopVerdict, ReadOnlyKey, ToolCall, parse_tool_calls,
    read_only_key_from_call, tool_call_label,
};
use super::page::SessionContext;
use super::session_state::{SessionState, build_stateless_agent_prompt};
use crate::engines::llm::call_log::{self, CallRecord};
use crate::engines::llm::{stop_rules, work_files};
use crate::systems::session::{
    SessionMode, StopBudget, TurnReplyClass, TurnRequest, check_stopped, classify_reply,
    invoke_turn_with_warm_fallback,
};
use rebyte_core::number_text;
use rebyte_core::units as recipe;

/// Next control action produced after calling the model and validating its reply.
pub(super) enum TurnStep {
    /// Proceed directly to the next turn (after truncation or a `no-tool` warning).
    ContinueNextTurn,
    /// Return immediately from `run_agent_session` (`"stopped"` or `"call-error"`).
    ReturnOutcome(String),
    /// Break out of the turn loop to finalize/park (`"loop-stopped"`).
    BreakEarly,
    /// Execute parsed tool calls for this turn.
    RunTools {
        calls: Vec<ToolCall>,
        log: Box<CallRecord>,
        started: std::time::Instant,
        loop_warning: Option<String>,
    },
}

/// Runs stop checks, invokes the model caller in `AgentToolLoop` mode, handles truncation,
/// call errors, empty replies, and read-only loop guards.
#[allow(clippy::too_many_arguments)]
pub(super) fn run_model_turn(
    ctx: &SessionContext,
    unit: &recipe::UnitFile,
    options: &AgentOptions,
    turn: u64,
    prompt: &mut String,
    session: &mut Option<String>,
    using_warm_carry: &mut bool,
    stateless_history: &mut Vec<(String, String)>,
    state: &mut SessionState,
    loop_guard: &mut InspectLoopGuard,
    early_exit: &mut Option<(&'static str, String)>,
) -> Result<TurnStep, crate::Error> {
    let address = ctx.address;
    let size = ctx.size;
    let budget = ctx.budget;

    if check_stopped(&StopBudget {
        pool: Some(&ctx.stop_pool),
        deadline: options.deadline,
        token_budget: options.token_budget,
        calls_offset: options.calls_offset,
    })? {
        return Ok(TurnStep::ReturnOutcome("stopped".to_string()));
    }

    let backend_model = options.model.backend_model();
    let reply_path = ctx.l3_dir.join(format!("reply-{turn:03}.json"));
    let req = TurnRequest {
        mode: SessionMode::ToolAgent {
            max_turns: ctx.max_turns,
            check_budget: budget,
        },
        model: options.model,
        area: &unit.area,
        stem: &unit.stem,
        address,
        stage_label: rebyte_core::CallStage::AGENT,
        turn,
        prompt,
        session_id: session.as_deref(),
        reply_path: &reply_path,
    };
    let is_warm_first_turn = *using_warm_carry && turn == 1;
    let (reply, fell_back_cold) =
        invoke_turn_with_warm_fallback(&req, is_warm_first_turn, || Ok(ctx.base_page.clone()))?;
    if fell_back_cold {
        *using_warm_carry = false;
        *session = None;
        state.active_header = None;
        *prompt = ctx.base_page.clone();
    }
    let log = CallRecord {
        run_seq: Some(turn),
        ..call_log::log_call(
            &unit.name,
            address,
            size,
            rebyte_core::CallStage::AGENT,
            turn,
            &backend_model,
            &reply,
        )
    };
    match classify_reply(&reply) {
        TurnReplyClass::MaxOutputTokens => {
            call_log::record(&CallRecord {
                outcome: "truncated".to_string(),
                ..log
            })?;
            rebyte_core::job_context::emit_stdout(format!(
                "  {} {address:#x} L3 turn {turn}: output truncated at token cap (not counted as outage): {}",
                unit.name,
                number_text::head(&reply.result, 120)
            ));
            *session = None;
            *using_warm_carry = false;
            state.active_header = None;
            let feedback = "Your previous reply hit the maximum output-token limit and was truncated. \
                 Keep reasoning concise and emit ONLY the next compact ```tool block (and minimal ```cpp blocks)."
                .to_string();
            stateless_history.push(("truncated".to_string(), feedback.clone()));
            *prompt = build_stateless_agent_prompt(
                &ctx.base_page,
                stateless_history,
                state.best.as_ref(),
                &feedback,
                state.checks_used,
                budget,
            );
            return Ok(TurnStep::ContinueNextTurn);
        }
        TurnReplyClass::ErrorOrEmpty => {
            let _ = stop_rules::call_failed_reply(&options.model, &reply)?;
            call_log::record(&CallRecord {
                outcome: "call-error".to_string(),
                ..log
            })?;
            rebyte_core::job_context::emit_stdout(format!(
                "  {} {address:#x} L3 turn {turn}: call error: {}",
                unit.name,
                number_text::head(&reply.result, 160)
            ));
            return Ok(TurnStep::ReturnOutcome("call-error".to_string()));
        }
        TurnReplyClass::Ready => {}
    }
    stop_rules::call_succeeded(&options.model);
    if reply.session.is_some() {
        *session = reply.session.clone();
    }

    let started = std::time::Instant::now();
    let calls = parse_tool_calls(&reply.result);
    if calls.is_empty() {
        match loop_guard.record_no_tool_turn() {
            InspectLoopVerdict::Abort(reason) => {
                let _ = work_files::write_text(
                    &ctx.l3_dir.join("loop_stopped.txt"),
                    &format!("{reason}\n"),
                );
                call_log::record(&CallRecord {
                    check_seconds: Some(0.0),
                    outcome: "loop-stopped".to_string(),
                    ..log.clone()
                })?;
                rebyte_core::job_context::emit_stdout(format!(
                    "  {} {address:#x} ({size} B) L3 turn {turn} [check {}/{budget}] (no-tool): loop-stopped ({reason})  out {} tokens",
                    unit.name,
                    state.checks_used,
                    log.output_tokens.unwrap_or(0),
                ));
                state.last_outcome = "loop-stopped".to_string();
                *early_exit = Some(("loop-stopped", reason));
                return Ok(TurnStep::BreakEarly);
            }
            InspectLoopVerdict::Continue(warning) => {
                let mut feedback = "Your reply contained no ```tool block and no ```cpp `// UNIT` block. \
                     Call a tool (e.g. `disasm`, `pseudo`, `data`, `read_file`, `check`, or `give_up`) to continue."
                    .to_string();
                if let Some(warn) = warning {
                    feedback.push_str("\n\n");
                    feedback.push_str(&warn);
                }
                call_log::record(&CallRecord {
                    check_seconds: Some(0.0),
                    outcome: "no-tool".to_string(),
                    ..log
                })?;
                *prompt = if session.is_none() {
                    stateless_history.push(("no-tool".to_string(), feedback.clone()));
                    build_stateless_agent_prompt(
                        &ctx.base_page,
                        stateless_history,
                        state.best.as_ref(),
                        &feedback,
                        state.checks_used,
                        budget,
                    )
                } else {
                    feedback
                };
                return Ok(TurnStep::ContinueNextTurn);
            }
        }
    }

    let has_action = calls.iter().any(|c| {
        matches!(
            c,
            ToolCall::Check { .. }
                | ToolCall::DiagnoseSeed { .. }
                | ToolCall::DataflowSlice { .. }
                | ToolCall::C2Why
                | ToolCall::FinishReview
                | ToolCall::GiveUp { .. }
        )
    });
    let mut loop_warning: Option<String> = None;
    if has_action {
        if !calls.iter().any(|c| matches!(c, ToolCall::GiveUp { .. })) {
            loop_guard.record_productive_turn();
        }
    } else {
        let keys: Vec<ReadOnlyKey> = calls
            .iter()
            .filter_map(|c| read_only_key_from_call(address, c))
            .collect();
        match loop_guard.record_readonly_turn(&keys) {
            InspectLoopVerdict::Abort(reason) => {
                let labels: Vec<String> = calls.iter().map(tool_call_label).collect();
                let _ = work_files::write_text(
                    &ctx.l3_dir.join("loop_stopped.txt"),
                    &format!("{reason}\n"),
                );
                call_log::record(&CallRecord {
                    check_seconds: Some(0.0),
                    outcome: "loop-stopped".to_string(),
                    ..log.clone()
                })?;
                rebyte_core::job_context::emit_stdout(format!(
                    "  {} {address:#x} ({size} B) L3 turn {turn} [check {}/{budget}] ({}): loop-stopped ({reason})  out {} tokens",
                    unit.name,
                    state.checks_used,
                    labels.join(", "),
                    log.output_tokens.unwrap_or(0),
                ));
                state.last_outcome = "loop-stopped".to_string();
                *early_exit = Some(("loop-stopped", reason));
                return Ok(TurnStep::BreakEarly);
            }
            InspectLoopVerdict::Continue(warning) => {
                loop_warning = warning;
            }
        }
    }

    Ok(TurnStep::RunTools {
        calls,
        log: Box::new(log),
        started,
        loop_warning,
    })
}
