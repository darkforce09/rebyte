//! Compiles, checks, sibling-verifies, and commits or diagnoses one serial candidate attempt.

use std::collections::HashMap;
use std::path::Path;

use super::super::fixers::{
    ExternClash, apply_reconcile, feedback_for_with_options, hole_placeholder_refusal,
    inject_noinline, inspect_same_tu_extern_clash, is_unfixable_target_hard_clash,
    pre_compile_sanitize, repair_no_build, sanitize_unit_code, try_nmrewrite_to_identical,
};
use super::super::state::{JobOptions, verify_header_dependents};
use super::c2_hints::maybe_append_c2_hints;
use super::context_providers::maybe_append_kuna_obj_diff;
use super::serial_commit::commit_serial_accepted;
use super::timeout_retry::maybe_retry_timed_out_candidate;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::llm::work_files::write_text;
use crate::engines::msvc;
use crate::systems::verify::service as verify_service;
use crate::systems::verify::unit_check as judge;
use rebyte_core::units as recipe;

/// Result of compiling, checking, and (when accepted) committing one attempt.
pub(in crate::systems::model_loop) struct CandidateCheck {
    pub(in crate::systems::model_loop) outcome: String,
    pub(in crate::systems::model_loop) result: judge::FunctionCheck,
    pub(in crate::systems::model_loop) feedback: String,
    pub(in crate::systems::model_loop) last_draft: String,
    pub(in crate::systems::model_loop) unfixable_clash: bool,
}

/// Writes the trial files, compiles with MSVC, runs unit emulation, verifies accepted
/// siblings (with one zero-token `__declspec(noinline)` retry on `breaks-accepted`),
/// commits passing code to the unit, or formats failure feedback for the next attempt.
#[allow(clippy::too_many_arguments)]
pub(in crate::systems::model_loop) fn check_serial_candidate(
    unit: &mut recipe::UnitFile,
    address: u64,
    size: u64,
    relative: &str,
    source_path: &Path,
    raw_source: &str,
    raw_code: &str,
    updated_header: Option<&str>,
    trial: &Path,
    attempt_number: u64,
    pool: &str,
    options: &JobOptions,
    image: &OrigImage,
    orig_kuna_c: Option<&str>,
    baseline_identities: &mut HashMap<u64, String>,
) -> Result<CandidateCheck, crate::Error> {
    let verifier = verify_service::default_verifier();
    let settled: Vec<u64> = unit
        .rows
        .iter()
        .filter(|row| row.source == relative)
        .map(|row| row.address)
        .collect();
    let mut code = pre_compile_sanitize(&sanitize_unit_code(raw_code, address, &settled), address);
    let hole_refusal = hole_placeholder_refusal(&code);
    if !hole_refusal.is_empty() {
        return Ok(CandidateCheck {
            outcome: "refused-hole-placeholder".to_string(),
            result: judge::FunctionCheck {
                verdict: "refused-hole-placeholder".to_string(),
                text: Some(hole_refusal.clone()),
                ..judge::FunctionCheck::default()
            },
            feedback: hole_refusal,
            last_draft: code,
            unfixable_clash: false,
        });
    }
    let include_checkpoints = options.ladder.context.checkpoint_feedback;
    let mut active_header_buf: Option<String> = updated_header.map(str::to_string);
    let mut last_draft = code.clone();
    let new_header = active_header_buf.is_some();
    if let Some(hdr) = active_header_buf.as_deref() {
        let trial_header = trial
            .join("include")
            .join(&unit.area)
            .join(format!("{}.h", unit.stem));
        write_text(&trial_header, hdr)?;
    }
    let source = trial.join(source_path.file_name().unwrap_or_default());
    let mut source_text =
        rebyte_core::source_sections::upsert_cpp_section(raw_source, address, &code);
    // Fast Shadow TU pre-check on large units: compile only the unit preamble + candidate
    // function first so failing drafts skip compiling dozens of settled siblings. Passing
    // drafts ALWAYS recompile the full real unit `.cpp` below before committing.
    if let Some(shadow_text) = judge::build_shadow_source(raw_source, address, &code) {
        let shadow_path = trial.join(format!("{}_shadow.cpp", unit.stem));
        write_text(&shadow_path, &shadow_text)?;
        if let Ok(Ok(shadow_obj)) = verifier.compile_only(
            unit,
            &shadow_path,
            &[trial.join("include")],
            msvc::toolset::FLAGS,
            Some(&format!("{}__{address:x}_t{attempt_number}_sh", unit.stem)),
        ) && let Ok(shadow_cand) =
            verifier.check_object(&shadow_obj.coff, unit, Some(&[address]), judge::RUNS, None)
            && let Some(shadow_res) = shadow_cand.get(&address).cloned()
            && !matches!(
                shadow_res.verdict.as_str(),
                "identical" | "equivalent" | "not-covered"
            )
            && !shadow_res.timed_out()
        {
            let outcome = shadow_res.verdict.clone();
            let mut feedback = feedback_for_with_options(
                &shadow_res,
                size,
                raw_source,
                Some(&shadow_obj.coff),
                address,
                include_checkpoints,
            );
            maybe_append_kuna_obj_diff(
                &mut feedback,
                &outcome,
                Some(&shadow_obj.path),
                address,
                orig_kuna_c,
                &options.ladder.context,
            );
            return Ok(CandidateCheck {
                outcome,
                result: shadow_res,
                feedback,
                last_draft,
                unfixable_clash: false,
            });
        }
    }
    write_text(&source, &source_text)?;
    let mut compiled = verifier.compile_only(
        unit,
        &source,
        &[trial.join("include")],
        msvc::toolset::FLAGS,
        Some(&format!("{}__{address:x}_t{attempt_number}", unit.stem)),
    )?;
    // Zero-token one-shot local micro-repair on mechanical `no-build` diagnostics.
    if let Err(ref err_text) = compiled
        && let Some(repaired) = repair_no_build(
            &code,
            active_header_buf.as_deref(),
            raw_source,
            err_text,
            address,
        )
    {
        if let Some(ref hdr) = repaired.header {
            let trial_header = trial
                .join("include")
                .join(&unit.area)
                .join(format!("{}.h", unit.stem));
            write_text(&trial_header, hdr)?;
        }
        let rep_source_text =
            rebyte_core::source_sections::upsert_cpp_section(raw_source, address, &repaired.code);
        let rep_source = trial.join(format!("{}_repair.cpp", unit.stem));
        write_text(&rep_source, &rep_source_text)?;
        if let Ok(Ok(rep_obj)) = verifier.compile_only(
            unit,
            &rep_source,
            &[trial.join("include")],
            msvc::toolset::FLAGS,
            Some(&format!("{}__{address:x}_t{attempt_number}_rep", unit.stem)),
        ) {
            rebyte_core::job_context::emit_stdout(format!(
                "  {} {address:#x}: auto-repaired no-build (0 tokens: {})",
                unit.name,
                repaired.actions.join(", ")
            ));
            code = repaired.code;
            last_draft = code.clone();
            source_text = rep_source_text;
            if repaired.header.is_some() {
                active_header_buf = repaired.header;
            }
            compiled = Ok(rep_obj);
        }
    }
    let mut result;
    let mut outcome;
    let mut extern_clash_feedback: Option<String> = None;
    let mut unfixable_clash = false;
    let mut trial_settled_ids: HashMap<u64, String> = HashMap::new();
    let mut broken = Vec::new();
    let mut compiled_obj: Option<judge::RetainedObj> = None;
    match compiled {
        Err(err_text) => {
            result = judge::FunctionCheck {
                verdict: "no-build".to_string(),
                text: Some(err_text),
                ..judge::FunctionCheck::default()
            };
            outcome = result.verdict.clone();
        }
        Ok(mut retained) => {
            // Hybrid same-TU `extern` overload guard: detect duplicate C++ overloads for the same
            // `FUN_14...` address before evaluating/accepting. Same-arity type-only drift gets one
            // zero-token scratch reconcile + full sibling re-verification; arity mismatches reject.
            let undec_clashes = judge::demangle_fun_overloads(&retained.coff);
            if let Some(clash) =
                inspect_same_tu_extern_clash(&retained.coff, &source_text, address, &undec_clashes)
            {
                let mut reconciled = false;
                if let Some((rec_src, rec_code)) =
                    apply_reconcile(&source_text, &code, address, &clash)
                {
                    let rec_path = trial.join(format!("{}_extfix.cpp", unit.stem));
                    write_text(&rec_path, &rec_src)?;
                    if let Ok(Ok(rec_obj)) = verifier.compile_only(
                        unit,
                        &rec_path,
                        &[trial.join("include")],
                        msvc::toolset::FLAGS,
                        Some(&format!("{}__{address:x}_t{attempt_number}_ef", unit.stem)),
                    ) && rec_obj.coff.conflicting_fun_overloads().is_empty()
                    {
                        rebyte_core::job_context::emit_stdout(format!(
                            "  {} {address:#x}: auto-reconciled same-arity extern (0 tokens)",
                            unit.name
                        ));
                        source_text = rec_src;
                        if let Some(new_code) = rec_code {
                            code = new_code;
                            last_draft = code.clone();
                        }
                        retained = rec_obj;
                        reconciled = true;
                    }
                }
                if !reconciled {
                    unfixable_clash = is_unfixable_target_hard_clash(&clash, &source_text, address);
                    let msg = match clash {
                        ExternClash::HardClash { message, .. }
                        | ExternClash::Reconcilable { message, .. } => message,
                    };
                    extern_clash_feedback = Some(msg);
                }
            }
            if let Some(msg) = extern_clash_feedback.clone() {
                result = judge::FunctionCheck {
                    verdict: "extern-signature-clash".to_string(),
                    text: Some(msg),
                    ..judge::FunctionCheck::default()
                };
                outcome = result.verdict.clone();
            } else {
                let candidate = verifier.check_object(
                    &retained.coff,
                    unit,
                    Some(&[address]),
                    judge::RUNS,
                    None,
                )?;
                let initial = candidate.get(&address).cloned().ok_or_else(|| {
                    crate::Error::Service(format!(
                        "the judge returned no verdict for {address:#x} in {}",
                        unit.name
                    ))
                })?;
                result = maybe_retry_timed_out_candidate(
                    &retained.coff,
                    unit,
                    address,
                    pool,
                    options,
                    initial,
                )?;
                outcome = result.verdict.clone();
                // Opt-in bounded diff-aimed `nmrewrite`: promote `1..=10`-insn `equivalent`
                // near-misses to `identical` via one batched `/MP` compile + `byte_compare` only.
                let mut siblings_checked = false;
                if outcome == "equivalent"
                    && !result.timed_out()
                    && options.ladder.checks.nmrewrite
                    && let Some(promoted) = try_nmrewrite_to_identical(
                        unit,
                        address,
                        size,
                        raw_source,
                        &code,
                        &retained.coff,
                        trial,
                        attempt_number,
                        image,
                        &options.ladder.checks,
                    )?
                {
                    let promoted_sib = if !settled.is_empty() {
                        Some(judge::check_settled_siblings_for_target(
                            &promoted.retained.coff,
                            unit,
                            source_path,
                            &settled,
                            baseline_identities,
                            address,
                            &promoted.source_text,
                        )?)
                    } else {
                        None
                    };
                    if promoted_sib
                        .as_ref()
                        .is_none_or(|sib| sib.broken.is_empty())
                    {
                        code = promoted.code;
                        last_draft = code.clone();
                        source_text = promoted.source_text;
                        result = judge::FunctionCheck {
                            verdict: "identical".to_string(),
                            same: Some(promoted.compared.same),
                            bytes: Some(promoted.compared.bytes),
                            notes: promoted.compared.notes,
                            ..judge::FunctionCheck::default()
                        };
                        outcome = result.verdict.clone();
                        retained = promoted.retained;
                        if let Some(sib) = promoted_sib {
                            trial_settled_ids = sib.trial_settled_ids;
                            siblings_checked = true;
                        }
                    }
                }
                // Only check previously settled functions once the candidate itself passes.
                if !siblings_checked
                    && matches!(outcome.as_str(), "identical" | "equivalent" | "not-covered")
                    && !settled.is_empty()
                {
                    let sib = verifier.check_siblings(
                        &retained.coff,
                        unit,
                        source_path,
                        &settled,
                        baseline_identities,
                        Some((address, &source_text)),
                    )?;
                    broken = sib.broken;
                    trial_settled_ids = sib.trial_settled_ids;
                }
            }
            compiled_obj = Some(retained);
        }
    }
    // Zero-token auto-retry: when `breaks-accepted` happens with no header
    // change, MSVC `/O2` often inlined the newly added function into an
    // already-accepted sibling caller in the same `.cpp`. Retry once locally
    // with `__declspec(noinline)` before spending another model call.
    if matches!(outcome.as_str(), "identical" | "equivalent" | "not-covered")
        && !broken.is_empty()
        && !new_header
        && let Some(noinline_code) = inject_noinline(&code, address)
    {
        let ni_source = trial.join(format!("{}_noinline.cpp", unit.stem));
        let ni_source_text =
            rebyte_core::source_sections::upsert_cpp_section(raw_source, address, &noinline_code);
        write_text(&ni_source, &ni_source_text)?;
        if let Ok(Ok(ni_obj)) = verifier.compile_only(
            unit,
            &ni_source,
            &[trial.join("include")],
            msvc::toolset::FLAGS,
            Some(&format!("{}__{address:x}_t{attempt_number}_ni", unit.stem)),
        ) && let Ok(ni_cand) =
            verifier.check_object(&ni_obj.coff, unit, Some(&[address]), judge::RUNS, None)
            && let Some(ni_res) = ni_cand.get(&address).cloned()
            && matches!(
                ni_res.verdict.as_str(),
                "identical" | "equivalent" | "not-covered"
            )
        {
            let ni_sib = verifier.check_siblings(
                &ni_obj.coff,
                unit,
                source_path,
                &settled,
                baseline_identities,
                None,
            )?;
            if ni_sib.broken.is_empty() {
                rebyte_core::job_context::emit_stdout(format!(
                    "  {} {address:#x}: auto-fixed breaks-accepted via __declspec(noinline) (0 tokens)",
                    unit.name
                ));
                source_text = ni_source_text;
                code = noinline_code;
                last_draft = code.clone();
                result = ni_res;
                outcome.clone_from(&result.verdict);
                trial_settled_ids = ni_sib.trial_settled_ids;
                compiled_obj = Some(ni_obj);
                broken.clear();
            }
        }
    }
    // Cross-unit header regression guard: when a passing candidate edits the class header,
    // verify that no external unit `#include`-ing that header fails to build against it.
    if matches!(outcome.as_str(), "identical" | "equivalent" | "not-covered")
        && broken.is_empty()
        && active_header_buf.is_some()
        && let Ok(root) = rebyte_core::workspace::root()
        && let Err(dep_broken) = verify_header_dependents(
            &root,
            &unit.area,
            &unit.stem,
            &trial.join("include"),
            &format!("{address:x}_t{attempt_number}"),
        )?
    {
        broken.extend(dep_broken);
    }
    let feedback = if matches!(outcome.as_str(), "identical" | "equivalent" | "not-covered")
        && !broken.is_empty()
    {
        outcome = "breaks-accepted".to_string();
        "Your function passes, but with your change these functions of the unit, accepted before, no longer do:\n- ".to_string()
            + &broken.join("\n- ")
            + "\nKeep what they use as it is (add to the header, do not reshape it)."
    } else if matches!(outcome.as_str(), "identical" | "equivalent" | "not-covered") {
        let final_hole_refusal = hole_placeholder_refusal(&code);
        if !final_hole_refusal.is_empty() {
            return Ok(CandidateCheck {
                outcome: "refused-hole-placeholder".to_string(),
                result: judge::FunctionCheck {
                    verdict: "refused-hole-placeholder".to_string(),
                    text: Some(final_hole_refusal.clone()),
                    ..judge::FunctionCheck::default()
                },
                feedback: final_hole_refusal,
                last_draft,
                unfixable_clash: false,
            });
        }
        commit_serial_accepted(
            unit,
            address,
            size,
            relative,
            &outcome,
            &result,
            &source_text,
            active_header_buf.as_deref(),
            &code,
            compiled_obj.as_ref().map(|o| &o.coff),
            trial_settled_ids,
            baseline_identities,
            image,
        )?;
        String::new()
    } else if let Some(msg) = extern_clash_feedback {
        msg
    } else {
        let mut fb = feedback_for_with_options(
            &result,
            size,
            raw_source,
            compiled_obj.as_ref().map(|o| &o.coff),
            address,
            include_checkpoints,
        );
        maybe_append_kuna_obj_diff(
            &mut fb,
            &outcome,
            compiled_obj.as_ref().map(|o| o.path.as_path()),
            address,
            orig_kuna_c,
            &options.ladder.context,
        );
        maybe_append_c2_hints(
            &mut fb,
            &outcome,
            &result,
            address,
            &source,
            &trial.join("include"),
            &options.ladder.context,
        );
        fb
    };
    Ok(CandidateCheck {
        outcome,
        result,
        feedback,
        last_draft,
        unfixable_clash,
    })
}
