//! Evaluates agent `check` and `finish_review` tool calls against MSVC and the emulator.

use std::collections::HashMap;
use std::sync::Arc;

use super::super::session::{
    BestAttempt, ReviewCandidate, SessionState, format_not_covered_feedback, persist_best,
};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::llm::{
    model_reply,
    work_files::{self, AcceptedCommit},
};
use crate::engines::msvc;
use crate::systems::pattern_generator;
use crate::systems::session::{ACTIVE_HEADER_NOTE, PreCompileRejection, check_candidate_guards};
use crate::systems::verify::service as verify_service;
use crate::systems::verify::unit_check as judge;
use rebyte_core::units as recipe;

/// Evaluates one `check` tool call against MSVC and the emulator.
///
/// Returns `(tool_response_text, accepted_outcome_if_done, check_result_summary, outcome_label)`.
#[allow(clippy::too_many_arguments)]
pub(in crate::systems::agent_session) fn execute_check(
    core: &rebyte_core::CoreContext,
    image: &Arc<OrigImage>,
    unit: &mut recipe::UnitFile,
    address: u64,
    size: u64,
    requested_runs: u64,
    header: Option<model_reply::HeaderEdit>,
    code: Option<String>,
    state: &mut SessionState,
    baseline_identities: &mut HashMap<u64, String>,
    record_embeddings: bool,
) -> Result<(String, Option<String>, judge::FunctionCheck, String), crate::Error> {
    let (raw_code, new_header_text) = match check_candidate_guards(
        unit,
        &state.raw_header,
        state.active_header.as_deref(),
        header.as_ref(),
        code.as_deref(),
    ) {
        Ok((raw_code, hdr)) => {
            state.active_header.clone_from(&hdr);
            (raw_code, hdr)
        }
        Err(rej) => {
            let is_patch_err = matches!(rej, PreCompileRejection::HeaderPatchFailed(_));
            let outcome = rej.outcome_label().to_string();
            state.last_outcome.clone_from(&outcome);
            let mut msg = rej.feedback(
                "Check failed: no `// UNIT` C++ block was found in your reply (or `\"code\"` field).",
            );
            if is_patch_err && state.active_header.is_some() {
                msg.push_str(ACTIVE_HEADER_NOTE);
            }
            return Ok((msg, None, judge::FunctionCheck::default(), outcome));
        }
    };

    let settled: Vec<u64> = unit
        .rows
        .iter()
        .filter(|row| row.source == state.relative)
        .map(|row| row.address)
        .collect();
    let code = model_reply::sanitize_unit_code(raw_code, address, &settled);
    let verifier = verify_service::default_verifier();

    let l3_root = state.folder.join("l3");
    let trial = work_files::fresh_trial(&l3_root, state.checks_used, &unit.area)?;
    if let Some(ref hdr) = new_header_text {
        let trial_header = trial
            .join("include")
            .join(&unit.area)
            .join(format!("{}.h", unit.stem));
        work_files::write_text(&trial_header, hdr)?;
    }
    let mut source_text =
        rebyte_core::source_sections::upsert_cpp_section(&state.raw_source, address, &code);
    let trial_source = trial.join(state.source_path.file_name().unwrap_or_default());
    work_files::write_text(&trial_source, &source_text)?;
    state.last_trial = Some((trial_source.clone(), trial.join("include")));

    let compiled = verifier.compile_only(
        unit,
        &trial_source,
        &[trial.join("include")],
        msvc::toolset::FLAGS,
        Some(&format!(
            "{}__{address:x}_l3_{}",
            unit.stem, state.checks_used
        )),
    )?;
    let mut retained = match compiled {
        Err(err_text) => {
            let result = judge::FunctionCheck {
                verdict: "no-build".to_string(),
                text: Some(err_text),
                ..judge::FunctionCheck::default()
            };
            state.last_outcome = "no-build".to_string();
            let mut fb =
                judge::feedback_for_with_context(&result, size, &state.raw_source, None, address);
            if state.active_header.is_some() {
                fb.push_str(ACTIVE_HEADER_NOTE);
            }
            return Ok((fb, None, result, "no-build".to_string()));
        }
        Ok(obj) => obj,
    };

    let undec_clashes = judge::demangle_fun_overloads(&retained.coff);
    if let Some(clash) = model_reply::inspect_same_tu_extern_clash(
        &retained.coff,
        &source_text,
        address,
        &undec_clashes,
    ) {
        let mut reconciled = false;
        if let model_reply::ExternClash::Reconcilable {
            stale_extern,
            replacement_extern,
            ..
        } = &clash
            && let Some(rec_src) =
                model_reply::rewrite_stale_extern(&source_text, stale_extern, replacement_extern)
        {
            let rec_path = trial.join(format!("{}_extfix.cpp", unit.stem));
            work_files::write_text(&rec_path, &rec_src)?;
            if let Ok(Ok(rec_obj)) = verifier.compile_only(
                unit,
                &rec_path,
                &[trial.join("include")],
                msvc::toolset::FLAGS,
                Some(&format!(
                    "{}__{address:x}_l3_{}_ef",
                    unit.stem, state.checks_used
                )),
            ) && rec_obj.coff.conflicting_fun_overloads().is_empty()
            {
                source_text = rec_src;
                retained = rec_obj;
                reconciled = true;
            }
        }
        if !reconciled {
            let msg = match clash {
                model_reply::ExternClash::HardClash { message, .. }
                | model_reply::ExternClash::Reconcilable { message, .. } => message,
            };
            state.last_outcome = "extern-signature-clash".to_string();
            return Ok((
                msg,
                None,
                judge::FunctionCheck::default(),
                "extern-signature-clash".to_string(),
            ));
        }
    }

    // Single full-run emulation check: still exits early on the first differing seed,
    // eliminates duplicate probe setup/seeds, and hits `OrigRunCache` across turns.
    let result = verifier
        .check_object(
            &retained.coff,
            unit,
            Some(&[address]),
            judge::RUNS.max(requested_runs),
            None,
        )?
        .remove(&address)
        .ok_or_else(|| {
            crate::Error::Service(format!(
                "the judge returned no verdict for {address:#x} in {}",
                unit.name
            ))
        })?;
    let promoted_note = if requested_runs < judge::RUNS
        && (result.verdict != "differs"
            || result
                .report
                .as_ref()
                .is_some_and(|r| r.seed > requested_runs))
    {
        format!(
            "(Fast {requested_runs}-run probe passed; auto-promoted to full {}-run check.)\n",
            judge::RUNS
        )
    } else {
        String::new()
    };

    let mut outcome = result.verdict.clone();
    let mut broken = Vec::new();
    let mut trial_settled_ids = HashMap::new();
    if matches!(outcome.as_str(), "identical" | "equivalent" | "not-covered") && !settled.is_empty()
    {
        let sib = verifier.check_siblings(
            &retained.coff,
            unit,
            &state.source_path,
            &settled,
            baseline_identities,
            Some((address, &source_text)),
        )?;
        broken = sib.broken;
        trial_settled_ids = sib.trial_settled_ids;
    }

    if !broken.is_empty() {
        outcome = "breaks-accepted".to_string();
    }

    // Track best attempt across all checks and persist on improvement.
    let runs_val = result.report.as_ref().map(|r| r.runs).unwrap_or(0);
    let same_val = result.same.unwrap_or(0);
    let bytes_val = result.bytes.unwrap_or(0);
    let rank = BestAttempt::rank_of(&outcome, runs_val, same_val);
    let is_better = state.best.as_ref().is_none_or(|prev| rank > prev.rank);
    if is_better {
        let candidate_best = BestAttempt {
            rank,
            verdict: outcome.clone(),
            code: code.clone(),
            header: new_header_text.clone(),
            runs: runs_val,
            same: same_val,
            bytes: bytes_val,
            check_num: state.checks_used,
        };
        persist_best(&state.folder, &candidate_best)?;
        state.best = Some(candidate_best);
    }

    let own_identity = judge::function_identities(&retained.coff, unit, &[address])
        .ok()
        .and_then(|mut m| m.remove(&address));
    state.last_coff = Some(retained.coff.clone());
    state.last_obj = std::fs::read(&retained.path).ok().map(Into::into);
    state.last_outcome.clone_from(&outcome);

    if outcome == "breaks-accepted" {
        let mut msg = format!(
            "{promoted_note}Your function passes, but with your change these functions of the unit, \
             accepted before, no longer do:\n- {}\nKeep what they use as it is (add to the header, do not reshape it).",
            broken.join("\n- ")
        );
        if state.active_header.is_some() {
            msg.push_str(ACTIVE_HEADER_NOTE);
        }
        return Ok((msg, None, result, outcome));
    }

    // Full acceptance (`identical` or non-timed-out `equivalent`): commit immediately and index clone.
    let unsettled_timeout = outcome == "equivalent" && result.timed_out();
    if outcome == "identical" || (outcome == "equivalent" && !unsettled_timeout) {
        let new_state = match judge::state_for(&outcome, false) {
            Some(state_str) => recipe::FunctionState::parse(state_str)?,
            None => unit
                .row(address)
                .map(|r| r.state)
                .unwrap_or(recipe::FunctionState::Open),
        };
        pattern_generator::commit_accepted_with_clone(
            unit,
            AcceptedCommit {
                ctx: core,
                address,
                size,
                new_state,
                relative_source: &state.relative,
                source_text: &source_text,
                header_text: new_header_text.as_deref(),
                code: &code,
                trial_settled_ids,
                own_identity,
                record_embedding: record_embeddings,
            },
            baseline_identities,
            Some(image.as_ref()),
        )?;
        return Ok((
            format!("{promoted_note}Accepted: {outcome}."),
            Some(outcome.clone()),
            result,
            outcome,
        ));
    }

    if unsettled_timeout {
        // Store timed-out equivalent as `review` immediately, matching model-loop contract.
        pattern_generator::commit_accepted_with_clone(
            unit,
            AcceptedCommit {
                ctx: core,
                address,
                size,
                new_state: recipe::FunctionState::Review,
                relative_source: &state.relative,
                source_text: &source_text,
                header_text: new_header_text.as_deref(),
                code: &code,
                trial_settled_ids,
                own_identity,
                record_embedding: false,
            },
            baseline_identities,
            None,
        )?;
        return Ok((
            format!("{promoted_note}Check timed out while agreeing; stored as review."),
            Some("equivalent-out-of-time".to_string()),
            result,
            "equivalent-out-of-time".to_string(),
        ));
    }

    if outcome == "not-covered" {
        // Hold this verified full-5,000-run candidate so `finish_review` can commit it,
        // while letting the agent inspect missed addresses to try for 100% coverage.
        state.review_candidate = Some(ReviewCandidate {
            source_text,
            header_text: new_header_text,
            code,
            trial_settled_ids,
            own_identity,
        });
        let msg = format!(
            "{promoted_note}{}",
            format_not_covered_feedback(&result, size)
        );
        return Ok((msg, None, result, outcome));
    }

    let fb = format!(
        "{promoted_note}{}",
        judge::feedback_for_with_context(
            &result,
            size,
            &state.raw_source,
            state.last_coff.as_ref(),
            address,
        )
    );
    Ok((fb, None, result, outcome))
}

/// Commits the held verified `not-covered` candidate as `review`.
pub(in crate::systems::agent_session) fn execute_finish_review(
    core: &rebyte_core::CoreContext,
    unit: &mut recipe::UnitFile,
    address: u64,
    state: &mut SessionState,
    baseline_identities: &mut HashMap<u64, String>,
) -> Result<(String, Option<String>), crate::Error> {
    let Some(cand) = state.review_candidate.take() else {
        return Ok((
            "`finish_review` refused: no verified full 5,000-run `not-covered` candidate with \
             0 broken siblings exists in this session yet. Run `check` first."
                .to_string(),
            None,
        ));
    };
    let hole_refusal = model_reply::hole_placeholder_refusal(&cand.code);
    if !hole_refusal.is_empty() {
        state.last_outcome = "refused-hole-placeholder".to_string();
        return Ok((hole_refusal, None));
    }
    pattern_generator::commit_accepted_with_clone(
        unit,
        AcceptedCommit {
            ctx: core,
            address,
            size: 0,
            new_state: recipe::FunctionState::Review,
            relative_source: &state.relative,
            source_text: &cand.source_text,
            header_text: cand.header_text.as_deref(),
            code: &cand.code,
            trial_settled_ids: cand.trial_settled_ids,
            own_identity: cand.own_identity,
            record_embedding: false,
        },
        baseline_identities,
        None,
    )?;
    state.last_outcome = "not-covered".to_string();
    Ok((
        "Committed verified `not-covered` candidate as `review`.".to_string(),
        Some("not-covered".to_string()),
    ))
}
