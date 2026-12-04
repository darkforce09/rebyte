//! Parallel per-function model loop executed against an immutable header and source snapshot.

use super::super::fixers::{
    ExternClash, feedback_for_with_options, hole_placeholder_refusal, inspect_same_tu_extern_clash,
    is_unfixable_target_hard_clash, pre_compile_sanitize, repair_no_build, sanitize_unit_code,
    try_nmrewrite_to_identical,
};
use super::super::stages::{
    CandidateCheck, function_listing, maybe_append_kuna_obj_diff, maybe_retry_timed_out_candidate,
};
use super::super::state::JobOptions;
use super::attempt_loop::{
    AttemptEvalInput, AttemptEvalOutput, AttemptEvaluator, EscalationContext, run_escalation_loop,
};
use super::parallel_functions::ParallelCandidate;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::ghidra_data::orig_image;
use crate::engines::llm::work_files::{work_dir, write_text};
use crate::engines::msvc;
use crate::systems::verify::service as verify_service;
use crate::systems::verify::unit_check as judge;
use rebyte_core::units as recipe;

struct ParallelEvaluator<'a> {
    unit: &'a recipe::UnitFile,
    address: u64,
    size: u64,
    base_source: &'a str,
    settled: &'a [u64],
    options: &'a JobOptions,
    image: &'a OrigImage,
}

impl AttemptEvaluator for ParallelEvaluator<'_> {
    fn unit(&self) -> &recipe::UnitFile {
        self.unit
    }

    fn evaluate(&mut self, input: AttemptEvalInput<'_>) -> Result<AttemptEvalOutput, crate::Error> {
        let verifier = verify_service::default_verifier();
        let mut code = pre_compile_sanitize(
            &sanitize_unit_code(input.raw_code, self.address, self.settled),
            self.address,
        );
        let hole_refusal = hole_placeholder_refusal(&code);
        if !hole_refusal.is_empty() {
            return Ok(AttemptEvalOutput {
                check: CandidateCheck {
                    outcome: "refused-hole-placeholder".to_string(),
                    result: judge::FunctionCheck {
                        verdict: "refused-hole-placeholder".to_string(),
                        text: Some(hole_refusal.clone()),
                        ..judge::FunctionCheck::default()
                    },
                    feedback: hole_refusal,
                    last_draft: code,
                    unfixable_clash: false,
                },
                accepted_code: None,
                accepted_header: None,
            });
        }
        let include_checkpoints = self.options.ladder.context.checkpoint_feedback;
        let mut active_header_buf = input.updated_header.map(str::to_string);
        let mut last_draft = code.clone();
        if let Some(hdr) = active_header_buf.as_deref() {
            let trial_header = input
                .trial
                .join("include")
                .join(&self.unit.area)
                .join(format!("{}.h", self.unit.stem));
            write_text(&trial_header, hdr)?;
        }
        let source = input.trial.join(format!("{}.cpp", self.unit.stem));
        if let Some(shadow_text) = judge::build_shadow_source(self.base_source, self.address, &code)
        {
            let shadow_path = input.trial.join(format!("{}_shadow.cpp", self.unit.stem));
            write_text(&shadow_path, &shadow_text)?;
            if let Ok(Ok(shadow_obj)) = verifier.compile_only(
                self.unit,
                &shadow_path,
                &[input.trial.join("include")],
                msvc::toolset::FLAGS,
                Some(&format!(
                    "{}__{:x}_t{}_sh",
                    self.unit.stem, self.address, input.attempt_number
                )),
            ) && let Ok(shadow_cand) = verifier.check_object(
                &shadow_obj.coff,
                self.unit,
                Some(&[self.address]),
                judge::RUNS,
                None,
            ) && let Some(shadow_res) = shadow_cand.get(&self.address).cloned()
                && !matches!(
                    shadow_res.verdict.as_str(),
                    "identical" | "equivalent" | "not-covered"
                )
                && !shadow_res.timed_out()
            {
                let outcome = shadow_res.verdict.clone();
                let mut feedback = feedback_for_with_options(
                    &shadow_res,
                    self.size,
                    self.base_source,
                    Some(&shadow_obj.coff),
                    self.address,
                    include_checkpoints,
                );
                maybe_append_kuna_obj_diff(
                    &mut feedback,
                    &outcome,
                    Some(&shadow_obj.path),
                    self.address,
                    input.orig_kuna_c,
                    &self.options.ladder.context,
                );
                return Ok(AttemptEvalOutput {
                    check: CandidateCheck {
                        outcome,
                        result: shadow_res,
                        feedback,
                        last_draft,
                        unfixable_clash: false,
                    },
                    accepted_code: None,
                    accepted_header: None,
                });
            }
        }
        let source_text =
            rebyte_core::source_sections::upsert_cpp_section(self.base_source, self.address, &code);
        write_text(&source, &source_text)?;
        let mut compiled = verifier.compile_only(
            self.unit,
            &source,
            &[input.trial.join("include")],
            msvc::toolset::FLAGS,
            Some(&format!(
                "{}__{:x}_t{}",
                self.unit.stem, self.address, input.attempt_number
            )),
        )?;
        if let Err(ref err_text) = compiled
            && let Some(repaired) = repair_no_build(
                &code,
                active_header_buf.as_deref(),
                self.base_source,
                err_text,
                self.address,
            )
        {
            if let Some(ref hdr) = repaired.header {
                let trial_header = input
                    .trial
                    .join("include")
                    .join(&self.unit.area)
                    .join(format!("{}.h", self.unit.stem));
                write_text(&trial_header, hdr)?;
            }
            let rep_source = input.trial.join(format!("{}_repair.cpp", self.unit.stem));
            write_text(
                &rep_source,
                &rebyte_core::source_sections::upsert_cpp_section(
                    self.base_source,
                    self.address,
                    &repaired.code,
                ),
            )?;
            if let Ok(Ok(rep_obj)) = verifier.compile_only(
                self.unit,
                &rep_source,
                &[input.trial.join("include")],
                msvc::toolset::FLAGS,
                Some(&format!(
                    "{}__{:x}_t{}_rep",
                    self.unit.stem, self.address, input.attempt_number
                )),
            ) {
                rebyte_core::job_context::emit_stdout(format!(
                    "  {} {:#x}: auto-repaired no-build (0 tokens: {})",
                    self.unit.name,
                    self.address,
                    repaired.actions.join(", ")
                ));
                code = repaired.code;
                last_draft = code.clone();
                if repaired.header.is_some() {
                    active_header_buf = repaired.header;
                }
                compiled = Ok(rep_obj);
            }
        }
        let mut compiled_obj: Option<judge::RetainedObj> = None;
        let mut extern_clash_feedback: Option<String> = None;
        let mut unfixable_clash = false;
        let result = match compiled {
            Err(err_text) => judge::FunctionCheck {
                verdict: "no-build".to_string(),
                text: Some(err_text),
                ..judge::FunctionCheck::default()
            },
            Ok(retained) => {
                let undec_clashes = judge::demangle_fun_overloads(&retained.coff);
                if let Some(clash) = inspect_same_tu_extern_clash(
                    &retained.coff,
                    &source_text,
                    self.address,
                    &undec_clashes,
                ) {
                    unfixable_clash =
                        is_unfixable_target_hard_clash(&clash, &source_text, self.address);
                    let msg = match clash {
                        ExternClash::HardClash { message, .. }
                        | ExternClash::Reconcilable { message, .. } => message,
                    };
                    extern_clash_feedback = Some(msg.clone());
                    compiled_obj = Some(retained);
                    judge::FunctionCheck {
                        verdict: "extern-signature-clash".to_string(),
                        text: Some(msg),
                        ..judge::FunctionCheck::default()
                    }
                } else {
                    let candidate = verifier.check_object(
                        &retained.coff,
                        self.unit,
                        Some(&[self.address]),
                        judge::RUNS,
                        None,
                    )?;
                    let initial = candidate.get(&self.address).cloned().ok_or_else(|| {
                        crate::Error::Service(format!(
                            "the judge returned no verdict for {:#x} in {}",
                            self.address, self.unit.name
                        ))
                    })?;
                    let mut res = maybe_retry_timed_out_candidate(
                        &retained.coff,
                        self.unit,
                        self.address,
                        input.pool,
                        self.options,
                        initial,
                    )?;
                    if res.verdict == "equivalent"
                        && !res.timed_out()
                        && self.options.ladder.checks.nmrewrite
                        && let Some(promoted) = try_nmrewrite_to_identical(
                            self.unit,
                            self.address,
                            self.size,
                            self.base_source,
                            &code,
                            &retained.coff,
                            input.trial,
                            input.attempt_number,
                            self.image,
                            &self.options.ladder.checks,
                        )?
                    {
                        code = promoted.code;
                        last_draft = code.clone();
                        res = judge::FunctionCheck {
                            verdict: "identical".to_string(),
                            same: Some(promoted.compared.same),
                            bytes: Some(promoted.compared.bytes),
                            notes: promoted.compared.notes,
                            ..judge::FunctionCheck::default()
                        };
                        compiled_obj = Some(promoted.retained);
                    } else {
                        compiled_obj = Some(retained);
                    }
                    res
                }
            }
        };
        let outcome = result.verdict.clone();
        let (feedback, accepted_code, accepted_header) = if let Some(msg) = extern_clash_feedback {
            (msg, None, None)
        } else if matches!(outcome.as_str(), "identical" | "equivalent" | "not-covered") {
            (String::new(), Some(code), active_header_buf)
        } else {
            let mut fb = feedback_for_with_options(
                &result,
                self.size,
                self.base_source,
                compiled_obj.as_ref().map(|o| &o.coff),
                self.address,
                include_checkpoints,
            );
            maybe_append_kuna_obj_diff(
                &mut fb,
                &outcome,
                compiled_obj.as_ref().map(|o| o.path.as_path()),
                self.address,
                input.orig_kuna_c,
                &self.options.ladder.context,
            );
            (fb, None, None)
        };
        Ok(AttemptEvalOutput {
            check: CandidateCheck {
                outcome,
                result,
                feedback,
                last_draft,
                unfixable_clash,
            },
            accepted_code,
            accepted_header,
        })
    }
}

/// Runs the model loop and candidate-only unit check for one function against
/// an immutable `(base_header, base_source)` snapshot without touching shared unit files.
pub(super) fn work_function_parallel(
    unit: &recipe::UnitFile,
    base_header: &str,
    base_source: &str,
    address: u64,
    size: u64,
    options: &JobOptions,
) -> Result<ParallelCandidate, crate::Error> {
    let work = work_dir()?;
    let folder = rebyte_core::workspace::unit_trials_in(&work, &unit.area, &unit.stem)
        .join(format!("{address:x}"));
    let relative = format!("src/{}/{}.cpp", unit.area, unit.stem);
    let image = orig_image()?;
    let (listing, references) = function_listing(&image, address, size)?;
    let settled: Vec<u64> = unit
        .rows
        .iter()
        .filter(|row| row.source == relative)
        .map(|row| row.address)
        .collect();

    let esc_ctx = EscalationContext {
        address,
        size,
        folder: &folder,
        raw_header: base_header,
        raw_source: base_source,
        image: &image,
        listing: &listing,
        references: &references,
        options,
    };
    let mut evaluator = ParallelEvaluator {
        unit,
        address,
        size,
        base_source,
        settled: &settled,
        options,
        image: &image,
    };
    let done = run_escalation_loop(&mut evaluator, &esc_ctx, None)?;
    Ok(ParallelCandidate {
        address,
        size,
        outcome: done.outcome,
        timed_out: done.timed_out,
        code: done.accepted_code,
        new_header: done.accepted_header,
        last_step_draft: done.last_step_draft,
        last_step_feedback: done.last_step_feedback,
        warm_carry: done.warm_carry,
    })
}
