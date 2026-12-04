//! Shared escalation-step and per-attempt model-call loop used by serial and parallel workers.

use super::super::stages::{
    compute_match_pct, drive_warm_skeleton_fill, format_diff_summary_json, record_and_report_try,
    should_use_skeleton_split, unsolved_outcome,
};
use super::super::state::{LoopEvent, ResumedSession, publish_event};
use super::attempt_stages::{
    evaluate_and_prepare_retry, handle_reply_failure, invoke_with_warm_fallback,
    prepare_step_state, save_warm_session,
};
pub(super) use super::attempt_types::{
    AttemptEvalInput, AttemptEvalOutput, AttemptEvaluator, EscalationContext, EscalationOutcome,
};
use super::attempt_types::{LoopCarry, ReplyErrorFlow, clear_warm};
use super::best_of_n::SampleLog;
use crate::engines::llm::call_log::{self, CallRecord, CallTexts};
use crate::engines::llm::model_reply;
use crate::engines::llm::prompts::format_prior_step_summary;
use crate::engines::llm::stop_rules::call_succeeded;
use crate::systems::session::{
    StopBudget, TurnReplyClass, WarmCarry, check_stopped, classify_reply, context_tokens_of,
};

/// Runs the shared escalation-step and per-attempt retry loop with cached base-page rendering,
/// warm-session reuse across sibling functions where the profile allows it, unified call
/// logging, and progress reporting.
pub(super) fn run_escalation_loop(
    eval: &mut impl AttemptEvaluator,
    ctx: &EscalationContext<'_>,
    mut warm_session: Option<&mut Option<ResumedSession>>,
) -> Result<EscalationOutcome, crate::Error> {
    let options = ctx.options;
    let difficulty = crate::engines::ghidra_data::function_metrics_map()
        .ok()
        .and_then(|m| m.get(&ctx.address).map(|r| r.difficulty));
    let steps = options.ladder.steps_for_target(ctx.size, difficulty);
    let total_steps = steps.len();
    let mut carry = LoopCarry::new(&steps, ctx.address);
    if options.prior_summaries.is_aborted(ctx.address) {
        return Ok(carry.finish("aborted-prior-wave".to_string(), false, None, None));
    }
    carry.prior_step_summary = options.prior_summaries.get(ctx.address);

    if !steps.is_empty() {
        std::fs::create_dir_all(ctx.folder).map_err(|source| crate::Error::Io {
            op: "creating",
            path: ctx.folder.to_path_buf(),
            source,
        })?;
    }

    for (step_idx, step) in steps.into_iter().enumerate().skip(options.first_step) {
        let mut state = prepare_step_state(
            step_idx,
            step,
            eval.unit(),
            ctx,
            &mut carry,
            &mut warm_session,
        )?;

        for attempt in 1..=step.tries {
            if check_stopped(&StopBudget {
                pool: Some(&state.pool),
                deadline: options.deadline,
                token_budget: options.token_budget,
                calls_offset: options.calls_offset,
            })? {
                clear_warm(&mut warm_session);
                return Ok(carry.finish("stopped".to_string(), false, None, None));
            }
            carry.attempt_number += 1;
            let sample_log = SampleLog {
                stage: state.stage,
                attempt,
                run_seq: carry.attempt_number,
                ladder: &options.ladder.name,
                step_index: step_idx as u64 + 1,
            };
            let (reply, bon_sample) = invoke_with_warm_fallback(
                eval.unit(),
                step,
                &mut state,
                ctx,
                &mut carry,
                &mut warm_session,
                &sample_log,
                attempt,
            )?;

            let unit_name = eval.unit().name.clone();
            let log = CallRecord {
                sample_index: bon_sample,
                context_providers_json: state.context_providers_json.clone(),
                difficulty: carry.difficulty,
                ..sample_log.record(&unit_name, ctx.address, ctx.size, &state.model, &reply)
            };
            if classify_reply(&reply) != TurnReplyClass::Ready {
                match handle_reply_failure(
                    eval.unit(),
                    step,
                    &mut state,
                    ctx,
                    &mut carry,
                    &mut warm_session,
                    &reply,
                    log,
                    attempt,
                )? {
                    ReplyErrorFlow::Continue => continue,
                    ReplyErrorFlow::BreakStep => break,
                }
            }
            call_succeeded(&step.model);
            state.last_turn_context_tokens = context_tokens_of(&reply);
            if reply.session.is_some() {
                state.session = reply.session.clone();
            }

            let (mut header_edit, mut code) = model_reply::blocks_of_with_patch(&reply.result);
            let mut extra_in = 0u64;
            let mut extra_out = 0u64;
            let mut extra_cache = 0u64;
            if attempt == 1
                && should_use_skeleton_split(
                    ctx.size,
                    &ctx.options.ladder.context,
                    state.profile.retry,
                )
                && code
                    .as_deref()
                    .is_some_and(|c| !model_reply::find_skeleton_hole_markers(c).is_empty())
            {
                let filled = drive_warm_skeleton_fill(
                    step.model,
                    header_edit,
                    code,
                    state.session.clone(),
                    ctx.folder,
                    &format!("{:02}", carry.attempt_number),
                );
                header_edit = filled.header_edit;
                code = filled.code;
                if filled.session.is_some() {
                    state.session = filled.session;
                }
                extra_in = filled.extra_input_tokens;
                extra_out = filled.extra_output_tokens;
                extra_cache = filled.extra_cache_read_tokens;
            }
            let started = std::time::Instant::now();
            let decision = evaluate_and_prepare_retry(
                eval,
                &mut state,
                ctx,
                &mut carry,
                &reply,
                header_edit.as_ref(),
                code.as_deref(),
                attempt,
            )?;

            let match_pct = compute_match_pct(&decision.outcome, &decision.result);
            let mut log = CallRecord {
                accepted: Some(
                    matches!(
                        decision.outcome.as_str(),
                        "identical" | "equivalent" | "not-covered"
                    ) && !decision.result.timed_out(),
                ),
                divergence_kind: carry.last_divergence.map(|kind| kind.as_str().to_string()),
                checker_digest: decision
                    .result
                    .report
                    .as_ref()
                    .and_then(|_| call_log::checker_digest_for(ctx.address)),
                match_pct,
                diff_summary_json: format_diff_summary_json(&decision.result),
                texts: CallTexts {
                    feedback: decision.try_feedback,
                    candidate_source: code,
                    candidate_header: decision.attempt_updated_header.clone(),
                    ..log.texts
                },
                ..log
            };
            if extra_in > 0 {
                log.input_tokens = Some(log.input_tokens.unwrap_or(0).saturating_add(extra_in));
            }
            if extra_out > 0 {
                log.output_tokens = Some(log.output_tokens.unwrap_or(0).saturating_add(extra_out));
            }
            if extra_cache > 0 {
                log.cache_read_tokens = Some(
                    log.cache_read_tokens
                        .unwrap_or(0)
                        .saturating_add(extra_cache),
                );
            }
            let unsettled = record_and_report_try(
                &unit_name,
                ctx.address,
                ctx.size,
                state.stage,
                attempt,
                &decision.outcome,
                &decision.result,
                &log,
                started,
            )?;
            publish_event(LoopEvent::AttemptFinished {
                area: eval.unit().area.clone(),
                stem: eval.unit().stem.clone(),
                address: ctx.address,
                stage: state.stage.to_string(),
                attempt,
                outcome: decision.outcome.clone(),
                match_pct,
            });
            if unsettled {
                clear_warm(&mut warm_session);
                return Ok(carry.finish(
                    "equivalent-out-of-time".to_string(),
                    true,
                    decision.accepted_code,
                    decision.accepted_header,
                ));
            }
            if matches!(
                decision.outcome.as_str(),
                "identical" | "equivalent" | "not-covered"
            ) {
                options.prior_summaries.remove(ctx.address);
                save_warm_session(
                    eval.unit(),
                    &state,
                    ctx,
                    &carry,
                    &mut warm_session,
                    attempt,
                    decision.attempt_updated_header,
                    true,
                );
                let timed_out = decision.result.timed_out();
                return Ok(carry.finish(
                    decision.outcome,
                    timed_out,
                    decision.accepted_code,
                    decision.accepted_header,
                ));
            }
            if decision.abort_escalation {
                options.prior_summaries.mark_aborted(ctx.address);
                if total_steps == 1 && step_idx == 0 && state.session.is_some() {
                    save_warm_session(
                        eval.unit(),
                        &state,
                        ctx,
                        &carry,
                        &mut warm_session,
                        attempt,
                        None,
                        false,
                    );
                } else {
                    clear_warm(&mut warm_session);
                }
                rebyte_core::job_context::emit_stdout(format!(
                    "  {} {:#x}: fast-aborting retries/escalation ({})",
                    unit_name, ctx.address, decision.outcome
                ));
                return Ok(carry.finish(decision.outcome, false, None, None));
            }
        }

        if let Some(sid) = state.session.clone() {
            let agent_model = options.ladder.agent.model;
            let should_store = step.model == agent_model
                || carry
                    .warm_carry
                    .as_ref()
                    .is_none_or(|prev| prev.model != agent_model);
            if should_store {
                carry.warm_carry = Some(WarmCarry {
                    model: step.model,
                    provider_session_id: sid,
                    prior_feedback: (!state.step_last_feedback.is_empty())
                        .then(|| state.step_last_feedback.clone()),
                    best_code: (!state.step_last_draft.is_empty())
                        .then(|| state.step_last_draft.clone()),
                    best_header: state.active_header.clone(),
                    last_turn_context_tokens: state.last_turn_context_tokens,
                    last_outcome: carry.outcome.clone(),
                });
            }
        }
        let can_keep_warm = total_steps == 1
            && step_idx == 0
            && !matches!(
                carry.outcome.as_str(),
                "call-error" | "truncated" | "stopped"
            )
            && state.session.is_some();
        if can_keep_warm {
            save_warm_session(
                eval.unit(),
                &state,
                ctx,
                &carry,
                &mut warm_session,
                step.tries,
                None,
                false,
            );
        } else {
            clear_warm(&mut warm_session);
        }
        if !state.step_last_feedback.is_empty() {
            let summary = format_prior_step_summary(
                &state.profile.clips,
                state.stage,
                &state.model,
                &carry.outcome,
                &state.step_last_draft,
                &state.step_last_feedback,
                state.step_had_header,
            );
            options.prior_summaries.insert(ctx.address, summary.clone());
            carry.prior_step_summary = Some(summary);
        }
    }

    let final_outcome = unsolved_outcome(carry.outcome.clone(), carry.last_divergence);
    Ok(carry.finish(final_outcome, false, None, None))
}
