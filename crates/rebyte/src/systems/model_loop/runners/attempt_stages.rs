//! Passive state types and per-step helper stages for [`super::attempt_loop`].

use super::super::stages::{
    build_continuation_prompt, build_cross_unit_continuation_prompt, divergence_kind,
    maybe_prepare_phase_a_prompt, with_prior_step_summary,
};
use super::super::state::{ResumedSession, WarmReuseKind, match_warm_session, next_warm_session};
use super::attempt_types::{
    AttemptDecision, AttemptEvalInput, AttemptEvaluator, EscalationContext, LoopCarry,
    ReplyErrorFlow, StepState, clear_warm, render_cached_page,
};
use super::best_of_n::{SampleLog, try_step1_best_of_n};
use crate::engines::llm::call_log::{CallRecord, record};
use crate::engines::llm::catalog::{self, LadderStep, RetryStyle, WarmSession};
use crate::engines::llm::model_reply;
use crate::engines::llm::prompts::build_stateless_retry_prompt;
use crate::engines::llm::providers::{CallErrorKind, ModelReply};
use crate::engines::llm::stop_rules::call_failed_reply;
use crate::engines::llm::work_files::{fresh_trial, write_text};
use crate::systems::session::{
    ACTIVE_HEADER_NOTE, SessionMode, TurnRequest, check_candidate_guards, invoke_turn,
    is_warm_resume_recoverable_error,
};
use crate::systems::verify::unit_check as judge;
use rebyte_core::number_text::head;
use rebyte_core::units as recipe;

pub(super) fn prepare_step_state<'a>(
    step_idx: usize,
    step: &'a LadderStep,
    unit: &recipe::UnitFile,
    ctx: &EscalationContext<'_>,
    carry: &mut LoopCarry,
    warm_session: &mut Option<&mut Option<ResumedSession>>,
) -> Result<StepState<'a>, crate::Error> {
    let stage = step.stored_label.as_str();
    let model = step.model.backend_model();
    let profile = catalog::resolve(&step.model);
    let reuses_warm_session = profile.warm_session != WarmSession::Off;
    if step_idx > 0 {
        clear_warm(warm_session);
    }

    let warm_hit = if step_idx == 0
        && reuses_warm_session
        && let Some(Some(warm)) = warm_session.as_deref()
        && let Some(kind) = match_warm_session(
            warm,
            carry.warm_limits,
            &model,
            &unit.area,
            &unit.stem,
            ctx.raw_header,
        ) {
        Some((
            kind,
            warm.session_id.clone(),
            warm.fns_completed,
            warm.last_fn_accepted,
        ))
    } else {
        None
    };

    let (page, attribution_json, orig_kuna_c, session, using_warm, prev_warm_fns) =
        if let Some((kind, sid, fns_done, prev_accepted)) = warm_hit {
            let cont = match kind {
                WarmReuseKind::SameUnit => build_continuation_prompt(
                    unit,
                    ctx.address,
                    ctx.size,
                    ctx.raw_header,
                    ctx.raw_source,
                    ctx.image,
                    ctx.listing,
                    ctx.references,
                    &ctx.options.ladder.context,
                    prev_accepted,
                )?,
                WarmReuseKind::CrossUnit => build_cross_unit_continuation_prompt(
                    unit,
                    ctx.address,
                    ctx.size,
                    &profile,
                    ctx.raw_header,
                    ctx.raw_source,
                    ctx.image,
                    ctx.listing,
                    ctx.references,
                    &ctx.options.ladder.context,
                )?,
            };
            let suffix = match kind {
                WarmReuseKind::SameUnit => "cont",
                WarmReuseKind::CrossUnit => "xcont",
            };
            let cont_text =
                with_prior_step_summary(&cont.text, carry.prior_step_summary.as_deref());
            write_text(
                &ctx.folder.join(format!("page-{stage}-{suffix}.md")),
                &cont_text,
            )?;
            (
                cont_text,
                cont.attribution_json,
                cont.orig_kuna_c,
                Some(sid),
                true,
                fns_done,
            )
        } else {
            if step_idx == 0 {
                clear_warm(warm_session);
            }
            let (page, attr, orig_c) = render_cached_page(
                &mut carry.base_page,
                unit,
                ctx,
                &carry.page_profile,
                carry.prior_step_summary.as_deref(),
            )?;
            write_text(&ctx.folder.join(format!("page-{stage}.md")), &page)?;
            (page, attr, orig_c, None, false, 0)
        };

    let initial_prompt = if using_warm {
        page.clone()
    } else {
        maybe_prepare_phase_a_prompt(
            &page,
            ctx.image,
            ctx.address,
            ctx.size,
            orig_kuna_c.as_deref().unwrap_or(""),
            &ctx.options.ladder.context,
            profile.retry,
        )
    };

    Ok(StepState {
        step_idx,
        stage,
        model,
        profile,
        reuses_warm_session,
        using_warm,
        prev_warm_fns,
        last_turn_context_tokens: 0,
        session,
        prompt: initial_prompt,
        page,
        prior_outcomes: Vec::new(),
        step_last_draft: String::new(),
        step_last_feedback: String::new(),
        active_header: None,
        step_had_header: false,
        pool: step.model.quota_group(),
        context_providers_json: Some(attribution_json),
        orig_kuna_c,
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn invoke_with_warm_fallback(
    unit: &recipe::UnitFile,
    step: &LadderStep,
    state: &mut StepState<'_>,
    ctx: &EscalationContext<'_>,
    carry: &mut LoopCarry,
    warm_session: &mut Option<&mut Option<ResumedSession>>,
    sample_log: &SampleLog<'_>,
    attempt: u64,
) -> Result<(ModelReply, Option<u64>), crate::Error> {
    let (bon_reply, bon_sample) = if state.step_idx == 0 && attempt == 1 && !state.using_warm {
        try_step1_best_of_n(
            unit,
            ctx.address,
            ctx.size,
            &state.prompt,
            ctx.raw_header,
            ctx.raw_source,
            ctx.folder,
            sample_log,
            &step.samples,
        )
        .map_or((None, None), |(reply, index)| (Some(reply), Some(index)))
    } else {
        (None, None)
    };
    let reply_path = ctx
        .folder
        .join(format!("reply-{:02}.json", carry.attempt_number));
    let mut reply = bon_reply.unwrap_or_else(|| {
        invoke_turn(&TurnRequest {
            mode: SessionMode::OneShot,
            model: step.model,
            area: &unit.area,
            stem: &unit.stem,
            address: ctx.address,
            stage_label: state.stage,
            turn: attempt,
            prompt: &state.prompt,
            session_id: state.session.as_deref(),
            reply_path: &reply_path,
        })
    });
    // If resuming a warm intra-unit session failed on try 1 (stale/evicted
    // session, NOT quota/timeout), cleanly fall back to a fresh full prompt.
    if state.using_warm && attempt == 1 && is_warm_resume_recoverable_error(&reply) {
        clear_warm(warm_session);
        state.session = None;
        state.using_warm = false;
        state.prev_warm_fns = 0;
        let (fresh_page, attr, orig_c) = render_cached_page(
            &mut carry.base_page,
            unit,
            ctx,
            &carry.page_profile,
            carry.prior_step_summary.as_deref(),
        )?;
        state.page = fresh_page;
        state.context_providers_json = Some(attr);
        state.orig_kuna_c = orig_c;
        write_text(
            &ctx.folder.join(format!("page-{}.md", state.stage)),
            &state.page,
        )?;
        state.prompt = state.page.clone();
        reply = invoke_turn(&TurnRequest {
            mode: SessionMode::OneShot,
            model: step.model,
            area: &unit.area,
            stem: &unit.stem,
            address: ctx.address,
            stage_label: state.stage,
            turn: attempt,
            prompt: &state.prompt,
            session_id: None,
            reply_path: &reply_path,
        });
    }
    Ok((reply, bon_sample))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn handle_reply_failure(
    unit: &recipe::UnitFile,
    step: &LadderStep,
    state: &mut StepState<'_>,
    ctx: &EscalationContext<'_>,
    carry: &mut LoopCarry,
    warm_session: &mut Option<&mut Option<ResumedSession>>,
    reply: &ModelReply,
    log: CallRecord,
    attempt: u64,
) -> Result<ReplyErrorFlow, crate::Error> {
    if reply.error_kind == CallErrorKind::MaxOutputTokens {
        clear_warm(warm_session);
        state.session = None;
        state.active_header = None;
        if state.using_warm {
            state.using_warm = false;
            state.prev_warm_fns = 0;
            let (fresh_page, attr, orig_c) = render_cached_page(
                &mut carry.base_page,
                unit,
                ctx,
                &carry.page_profile,
                carry.prior_step_summary.as_deref(),
            )?;
            state.page = fresh_page;
            state.context_providers_json = Some(attr);
            state.orig_kuna_c = orig_c;
            write_text(
                &ctx.folder.join(format!("page-{}.md", state.stage)),
                &state.page,
            )?;
        }
        state.prompt = state.page.clone();
        record(&CallRecord {
            outcome: "truncated".to_string(),
            ..log
        })?;
        rebyte_core::job_context::emit_stdout(format!(
            "  {} {:#x} {} try {attempt}: truncated at max output tokens (not counting as outage)",
            unit.name, ctx.address, state.stage
        ));
        carry.outcome = "truncated".to_string();
        return Ok(ReplyErrorFlow::Continue);
    }

    clear_warm(warm_session);
    let _ = call_failed_reply(&step.model, reply)?;
    record(&CallRecord {
        outcome: "call-error".to_string(),
        ..log
    })?;
    rebyte_core::job_context::emit_stdout(format!(
        "  {} {:#x} {} try {attempt}: call error: {}",
        unit.name,
        ctx.address,
        state.stage,
        head(&reply.result, 160)
    ));
    carry.outcome = "call-error".to_string();
    Ok(ReplyErrorFlow::BreakStep)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn evaluate_and_prepare_retry(
    eval: &mut impl AttemptEvaluator,
    state: &mut StepState<'_>,
    ctx: &EscalationContext<'_>,
    carry: &mut LoopCarry,
    reply: &ModelReply,
    header_edit: Option<&model_reply::HeaderEdit>,
    code: Option<&str>,
    attempt: u64,
) -> Result<AttemptDecision, crate::Error> {
    let area = eval.unit().area.clone();
    let trial = fresh_trial(ctx.folder, carry.attempt_number, &area)?;

    let outcome;
    let mut result = judge::FunctionCheck::default();
    let mut last_draft = reply.result.clone();
    let mut accepted_code = None;
    let mut accepted_header = None;
    let mut attempt_updated_header = None;
    let mut unfixable_clash = false;

    let mut feedback = match check_candidate_guards(
        eval.unit(),
        ctx.raw_header,
        state.active_header.as_deref(),
        header_edit,
        code,
    ) {
        Err(rej) => {
            outcome = rej.outcome_label().to_string();
            rej.feedback("Your reply had no `// UNIT` block.")
        }
        Ok((raw_code, updated_header)) => {
            if updated_header.is_some() {
                state.step_had_header = true;
            }
            if state.session.is_some() {
                state.active_header.clone_from(&updated_header);
            }
            let eval_out = eval.evaluate(AttemptEvalInput {
                raw_code,
                updated_header: updated_header.as_deref(),
                trial: &trial,
                attempt_number: carry.attempt_number,
                pool: &state.pool,
                orig_kuna_c: state.orig_kuna_c.as_deref(),
            })?;
            attempt_updated_header = updated_header;
            outcome = eval_out.check.outcome;
            result = eval_out.check.result;
            last_draft = eval_out.check.last_draft;
            unfixable_clash = eval_out.check.unfixable_clash;
            accepted_code = eval_out.accepted_code;
            accepted_header = eval_out.accepted_header;
            eval_out.check.feedback
        }
    };

    carry.outcome.clone_from(&outcome);
    carry.last_divergence = divergence_kind(&result);
    state
        .prior_outcomes
        .push(format!("try {attempt}: {outcome}"));

    let mut try_feedback = None;
    if !feedback.is_empty() {
        if state.active_header.is_some()
            && matches!(
                outcome.as_str(),
                "no-build" | "breaks-accepted" | "header-patch-failed"
            )
        {
            feedback.push_str(ACTIVE_HEADER_NOTE);
        }
        state.step_last_draft = last_draft.clone();
        state.step_last_feedback = feedback.clone();
        carry.last_step_draft = Some(last_draft.clone());
        carry.last_step_feedback = Some(feedback.clone());
        try_feedback = Some(feedback.clone());
        if state.profile.retry == RetryStyle::StatelessFull {
            state.session = None;
        }
        state.prompt = if state.session.is_none() {
            build_stateless_retry_prompt(
                &state.profile.clips,
                &state.page,
                attempt,
                &last_draft,
                &feedback,
                &state.prior_outcomes,
            )
        } else {
            feedback
        };
    }

    let abort_escalation =
        unfixable_clash || (outcome == "breaks-accepted" && !state.step_had_header);
    Ok(AttemptDecision {
        outcome,
        result,
        accepted_code,
        accepted_header,
        attempt_updated_header,
        try_feedback,
        abort_escalation,
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn save_warm_session(
    unit: &recipe::UnitFile,
    state: &StepState<'_>,
    ctx: &EscalationContext<'_>,
    carry: &LoopCarry,
    warm_session: &mut Option<&mut Option<ResumedSession>>,
    attempt: u64,
    attempt_updated_header: Option<String>,
    last_fn_accepted: bool,
) {
    let Some(ws) = warm_session.as_deref_mut() else {
        return;
    };
    let header_snapshot = attempt_updated_header.unwrap_or_else(|| ctx.raw_header.to_string());
    *ws = next_warm_session(
        state.reuses_warm_session,
        state.step_idx,
        attempt,
        state.prev_warm_fns,
        state.last_turn_context_tokens,
        carry.warm_limits,
        state.session.as_deref(),
        &state.model,
        &unit.area,
        &unit.stem,
        header_snapshot,
        last_fn_accepted,
    );
}
