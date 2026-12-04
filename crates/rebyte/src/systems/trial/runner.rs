//! Isolated read-only variant execution against immutable per-function repository snapshots.

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use super::report::FunctionTrialResult;
#[cfg(test)]
pub(super) use super::spec::strip_target_section;
pub(super) use super::spec::{TargetSnapshot, VariantSpec, load_snapshots};
use crate::engines::llm::catalog::{self, RetryStyle};
use crate::engines::llm::model_reply::{self, resolve_session_header_edit};
use crate::engines::llm::prompts::build_stateless_retry_prompt;
use crate::engines::llm::providers::{
    self as callers, CallErrorKind, CallRequest, CallSink, PromptMode,
};
use crate::engines::llm::work_files::write_text;
use crate::systems::model_loop::{
    build_base_function_page_with_context, compute_match_pct, drive_warm_skeleton_fill,
    feedback_for_with_options, hole_placeholder_refusal, maybe_append_kuna_obj_diff,
    maybe_prepare_phase_a_prompt, pre_compile_sanitize, raw_offsets, repair_no_build,
    sanitize_unit_code, should_use_skeleton_split,
};
use crate::systems::verify::unit_check as judge;

/// Executes `variant` across all `snapshots` using up to `jobs` worker threads.
pub(super) fn run_variant(
    variant: &VariantSpec,
    snapshots: &[TargetSnapshot],
    variant_dir: &Path,
    jobs: usize,
) -> Result<Vec<FunctionTrialResult>, crate::Error> {
    std::fs::create_dir_all(variant_dir).map_err(|source| crate::Error::Io {
        op: "creating",
        path: variant_dir.to_path_buf(),
        source,
    })?;
    let next_idx = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, FunctionTrialResult)>> =
        Mutex::new(Vec::with_capacity(snapshots.len()));
    let first_err: Mutex<Option<crate::Error>> = Mutex::new(None);
    let workers = jobs.min(snapshots.len()).max(1);

    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    if first_err
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .is_some()
                    {
                        break;
                    }
                    let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                    let Some(snap) = snapshots.get(idx) else {
                        break;
                    };
                    match run_single_function(variant, snap, variant_dir) {
                        Ok(res) => {
                            println!(
                                "  [{}] {:#x} ({} B, {}/{}): {}  tries={}  match={}  in={} out={} cache={}  {:.1}s",
                                variant.name,
                                res.address,
                                res.bytes,
                                snap.unit.area,
                                snap.unit.stem,
                                res.final_outcome,
                                res.attempts,
                                res.best_match_pct
                                    .map(|p| format!("{p:.1}%"))
                                    .unwrap_or_else(|| "-".to_string()),
                                res.input_tokens,
                                res.output_tokens,
                                res.cache_read_tokens,
                                res.wall_secs,
                            );
                            results
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .push((idx, res));
                        }
                        Err(err) => {
                            let mut slot = first_err.lock().unwrap_or_else(|e| e.into_inner());
                            if slot.is_none() {
                                *slot = Some(err);
                            }
                            break;
                        }
                    }
                }
            });
        }
    });

    if let Some(err) = first_err.into_inner().unwrap_or_else(|e| e.into_inner()) {
        return Err(err);
    }
    let mut rows = results.into_inner().unwrap_or_else(|e| e.into_inner());
    rows.sort_by_key(|(idx, _)| *idx);
    Ok(rows.into_iter().map(|(_, r)| r).collect())
}

fn run_single_function(
    variant: &VariantSpec,
    snap: &TargetSnapshot,
    variant_dir: &Path,
) -> Result<FunctionTrialResult, crate::Error> {
    let started = Instant::now();
    let address = snap.target.address;
    let size = snap.target.bytes;
    let fn_dir = variant_dir.join(format!("{address:x}"));
    std::fs::create_dir_all(&fn_dir).map_err(|source| crate::Error::Io {
        op: "creating",
        path: fn_dir.clone(),
        source,
    })?;

    let profile = catalog::resolve(&variant.model);
    let base = build_base_function_page_with_context(
        &snap.unit,
        address,
        size,
        &profile,
        &snap.raw_header,
        &snap.raw_source,
        &snap.image,
        &snap.listing,
        &snap.references,
        &variant.context,
    )?;
    write_text(&fn_dir.join("page.md"), &base.text)?;

    let mut prompt = maybe_prepare_phase_a_prompt(
        &base.text,
        &snap.image,
        address,
        size,
        base.orig_kuna_c.as_deref().unwrap_or(""),
        &variant.context,
        profile.retry,
    );
    let mut session: Option<String> = None;
    let mut active_header: Option<String> = None;
    let mut prior_outcomes: Vec<String> = Vec::new();
    let mut final_outcome = "not-run".to_string();
    let mut accepted = false;
    let mut pass_try = None;
    let mut attempts = 0u64;
    let mut best_match_pct: Option<f64> = None;
    let mut had_no_build = false;
    let mut input_tokens = 0u64;
    let mut output_tokens = 0u64;
    let mut cache_read_tokens = 0u64;

    for attempt in 1..=variant.tries {
        attempts = attempt;
        let reply_path = fn_dir.join(format!("reply-{attempt:02}.json"));
        let reply = callers::call(
            &CallRequest::new(
                variant.model,
                PromptMode::CodeBlocksOnly,
                &prompt,
                session.as_deref(),
            ),
            &CallSink { out: &reply_path },
        );
        input_tokens = input_tokens.saturating_add(reply.usage.input);
        output_tokens = output_tokens.saturating_add(reply.usage.output);
        cache_read_tokens = cache_read_tokens.saturating_add(reply.usage.cache_read);

        if reply.error_kind == CallErrorKind::MaxOutputTokens {
            final_outcome = "truncated".to_string();
            session = None;
            active_header = None;
            prompt = base.text.clone();
            prior_outcomes.push(format!("try {attempt}: truncated"));
            continue;
        }
        if reply.is_error || reply.result.is_empty() {
            final_outcome = "call-error".to_string();
            break;
        }
        if reply.session.is_some() {
            session = reply.session.clone();
        }

        let (mut header_edit, mut code_opt) = model_reply::blocks_of_with_patch(&reply.result);
        if attempt == 1
            && should_use_skeleton_split(size, &variant.context, profile.retry)
            && code_opt
                .as_deref()
                .is_some_and(|c| !model_reply::find_skeleton_hole_markers(c).is_empty())
        {
            let filled = drive_warm_skeleton_fill(
                variant.model,
                header_edit,
                code_opt,
                session.clone(),
                &fn_dir,
                &format!("{attempt:02}"),
            );
            header_edit = filled.header_edit;
            code_opt = filled.code;
            if filled.session.is_some() {
                session = filled.session;
            }
            input_tokens = input_tokens.saturating_add(filled.extra_input_tokens);
            output_tokens = output_tokens.saturating_add(filled.extra_output_tokens);
            cache_read_tokens = cache_read_tokens.saturating_add(filled.extra_cache_read_tokens);
        }
        let resolved_header = resolve_session_header_edit(
            &snap.raw_header,
            active_header.as_deref(),
            header_edit.as_ref(),
        );
        let refusal = code_opt
            .as_deref()
            .map(|body| raw_offsets(&snap.unit, body))
            .unwrap_or_default();
        let hole_refusal = code_opt
            .as_deref()
            .map(hole_placeholder_refusal)
            .unwrap_or_default();

        let (outcome, feedback, last_draft, match_pct) = if code_opt.is_none() {
            (
                "no-block".to_string(),
                "Your reply had no `// UNIT` block.".to_string(),
                reply.result.clone(),
                None,
            )
        } else if !refusal.is_empty() {
            (
                "refused-raw-offsets".to_string(),
                refusal,
                reply.result.clone(),
                None,
            )
        } else if !hole_refusal.is_empty() {
            (
                "refused-hole-placeholder".to_string(),
                hole_refusal,
                reply.result.clone(),
                None,
            )
        } else if let Err(patch_err) = resolved_header {
            (
                "header-patch-failed".to_string(),
                patch_err,
                reply.result.clone(),
                None,
            )
        } else {
            let raw_code = code_opt.unwrap_or_default();
            let updated_header = resolved_header.ok().flatten();
            if session.is_some() {
                active_header.clone_from(&updated_header);
            }
            evaluate_trial_attempt(
                variant,
                snap,
                &fn_dir,
                attempt,
                &raw_code,
                updated_header.as_deref(),
                base.orig_kuna_c.as_deref(),
            )?
        };

        if outcome == "no-build" {
            had_no_build = true;
        }
        if let Some(pct) = match_pct {
            best_match_pct = Some(best_match_pct.map_or(pct, |prev| prev.max(pct)));
        }
        final_outcome = outcome.clone();
        prior_outcomes.push(format!("try {attempt}: {outcome}"));

        if matches!(outcome.as_str(), "identical" | "equivalent") {
            accepted = true;
            pass_try = Some(attempt);
            break;
        }
        if attempt < variant.tries && !feedback.is_empty() {
            if profile.retry == RetryStyle::StatelessFull {
                session = None;
            }
            prompt = if session.is_none() {
                build_stateless_retry_prompt(
                    &profile.clips,
                    &base.text,
                    attempt,
                    &last_draft,
                    &feedback,
                    &prior_outcomes,
                )
            } else {
                feedback
            };
        }
    }

    Ok(FunctionTrialResult {
        variant: variant.name.clone(),
        address,
        bytes: size,
        unit_label: format!("{}/{}", snap.unit.area, snap.unit.stem),
        final_outcome,
        accepted,
        pass_try,
        attempts,
        best_match_pct,
        had_no_build,
        input_tokens,
        output_tokens,
        cache_read_tokens,
        wall_secs: started.elapsed().as_secs_f64(),
    })
}

fn evaluate_trial_attempt(
    variant: &VariantSpec,
    snap: &TargetSnapshot,
    fn_dir: &Path,
    attempt: u64,
    raw_code: &str,
    updated_header: Option<&str>,
    orig_kuna_c: Option<&str>,
) -> Result<(String, String, String, Option<f64>), crate::Error> {
    let address = snap.target.address;
    let size = snap.target.bytes;
    let try_dir = fn_dir.join(format!("try-{attempt:02}"));
    let include_dir = try_dir.join("include");
    let hdr_path = include_dir
        .join(&snap.unit.area)
        .join(format!("{}.h", snap.unit.stem));
    let mut active_hdr = updated_header.unwrap_or(&snap.raw_header).to_string();
    write_text(&hdr_path, &active_hdr)?;

    let mut code = pre_compile_sanitize(
        &sanitize_unit_code(raw_code, address, &snap.settled),
        address,
    );
    let mut last_draft = code.clone();
    let src_path = try_dir.join(format!("{}.cpp", snap.unit.stem));
    let src_text =
        rebyte_core::source_sections::upsert_cpp_section(&snap.raw_source, address, &code);
    write_text(&src_path, &src_text)?;

    let obj_tag = format!("ab_{}__{address:x}_t{attempt}", variant.name);
    let mut compiled = judge::compile_object_retained(
        &snap.unit,
        &src_path,
        std::slice::from_ref(&include_dir),
        Some(&obj_tag),
    )?;
    if let Err(ref err_text) = compiled
        && let Some(repaired) = repair_no_build(
            &code,
            Some(&active_hdr),
            &snap.raw_source,
            err_text,
            address,
        )
    {
        if let Some(ref hdr) = repaired.header {
            active_hdr = hdr.clone();
            write_text(&hdr_path, &active_hdr)?;
        }
        let rep_src = try_dir.join(format!("{}_repair.cpp", snap.unit.stem));
        write_text(
            &rep_src,
            &rebyte_core::source_sections::upsert_cpp_section(
                &snap.raw_source,
                address,
                &repaired.code,
            ),
        )?;
        let rep_tag = format!("{obj_tag}_rep");
        if let Ok(Ok(rep_obj)) = judge::compile_object_retained(
            &snap.unit,
            &rep_src,
            std::slice::from_ref(&include_dir),
            Some(&rep_tag),
        ) {
            code = repaired.code;
            last_draft = code;
            compiled = Ok(rep_obj);
        }
    }

    match compiled {
        Err(err_text) => {
            let check = judge::FunctionCheck {
                verdict: "no-build".to_string(),
                text: Some(err_text),
                ..judge::FunctionCheck::default()
            };
            let fb = feedback_for_with_options(
                &check,
                size,
                &snap.raw_source,
                None,
                address,
                variant.context.checkpoint_feedback,
            );
            Ok(("no-build".to_string(), fb, last_draft, None))
        }
        Ok(retained) => {
            let judged =
                judge::judge_coff(&retained.coff, &snap.unit, Some(&[address]), judge::RUNS)?;
            let res = judged.get(&address).cloned().ok_or_else(|| {
                crate::Error::Service(format!(
                    "trial judge returned no verdict for {address:#x} in {}",
                    snap.unit.name
                ))
            })?;
            let outcome = if res.timed_out() && res.verdict == "equivalent" {
                "equivalent-out-of-time".to_string()
            } else {
                res.verdict.clone()
            };
            let match_pct = compute_match_pct(&outcome, &res);
            if matches!(outcome.as_str(), "identical" | "equivalent") {
                return Ok((outcome, String::new(), last_draft, match_pct));
            }
            let mut fb = feedback_for_with_options(
                &res,
                size,
                &snap.raw_source,
                Some(&retained.coff),
                address,
                variant.context.checkpoint_feedback,
            );
            maybe_append_kuna_obj_diff(
                &mut fb,
                &outcome,
                Some(&retained.path),
                address,
                orig_kuna_c,
                &variant.context,
            );
            Ok((outcome, fb, last_draft, match_pct))
        }
    }
}
