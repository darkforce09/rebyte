//! Best-of-N parallel sampling on the first try of the first step, when the step lists `samples`.
//!
//! Dispatches one draft per sample model concurrently,
//! compiles all `N` in a single `msvc::compile_units_micro_batch` `/MP` call, evaluates them with
//! `FastVM`, and returns either the first passing candidate or the highest-scoring failed draft.
//! Every sample except the returned one is recorded as its own `calls` row here.

use std::path::{Path, PathBuf};

use super::super::fixers::{
    forbidden_symbol_macro, pre_compile_sanitize, raw_offsets, sanitize_unit_code,
};
use crate::engines::binary::object_file::ObjectFile;
use crate::engines::llm::call_log::{CallRecord, CallTexts, log_call, record};
use crate::engines::llm::catalog::ModelRef;
use crate::engines::llm::model_reply::{self, resolve_session_header_edit};
use crate::engines::llm::providers::{
    self as callers, CallRequest, CallSink, ModelReply, PromptMode,
};
use crate::engines::llm::work_files::write_text;
use crate::engines::msvc::{self, MicroCompileRequest};
use crate::systems::verify::unit_check as judge;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

/// Outcome of a Best-of-N parallel Step-1 sampling batch: the chosen reply and its sample index.
pub(super) struct BestOfNResult {
    pub(super) reply: ModelReply,
    pub(super) sample_index: u64,
}

/// Where a model-loop call sits in its run, for its `calls` row.
pub(super) struct SampleLog<'a> {
    pub(super) stage: &'a str,
    /// Try number within the step.
    pub(super) attempt: u64,
    /// Running attempt number of the function within the run.
    pub(super) run_seq: u64,
    pub(super) ladder: &'a str,
    /// 1-based ladder step.
    pub(super) step_index: u64,
}

impl SampleLog<'_> {
    /// The call record of `reply` at this position.
    pub(super) fn record(
        &self,
        unit_name: &str,
        address: u64,
        size: u64,
        model: &str,
        reply: &ModelReply,
    ) -> CallRecord {
        CallRecord {
            ladder: Some(self.ladder.to_string()),
            step_index: Some(self.step_index),
            run_seq: Some(self.run_seq),
            ..log_call(
                unit_name,
                address,
                size,
                self.stage,
                self.attempt,
                model,
                reply,
            )
        }
    }
}

/// Entry point from `attempt_loop`: runs Best-of-N on the first try of the first step when the
/// step lists `samples`.
#[allow(clippy::too_many_arguments)]
pub(super) fn try_step1_best_of_n(
    unit: &recipe::UnitFile,
    address: u64,
    size: u64,
    prompt: &str,
    raw_header: &str,
    raw_source: &str,
    folder: &Path,
    log: &SampleLog<'_>,
    samples: &[ModelRef],
) -> Option<(ModelReply, u64)> {
    if samples.len() < 2 {
        return None;
    }
    let trial =
        crate::engines::llm::work_files::fresh_trial(folder, log.run_seq, &unit.area).ok()?;
    let settled: Vec<u64> = unit
        .rows
        .iter()
        .filter(|r| r.source.ends_with(&format!("/{}.cpp", unit.stem)))
        .map(|r| r.address)
        .collect();
    run_best_of_n_sample(
        unit, address, size, prompt, raw_header, raw_source, &settled, folder, &trial, samples, log,
    )
    .ok()
    .flatten()
    .map(|res| (res.reply, res.sample_index))
}

/// One sample's reply and what became of it.
struct Sample {
    reply: ModelReply,
    /// Backend model string the sample was sent to.
    model: String,
    outcome: String,
    header: Option<String>,
    code: Option<String>,
}

/// Records every sample except `chosen` as its own `calls` row with the outcome it ended under.
fn record_samples(
    unit: &recipe::UnitFile,
    address: u64,
    size: u64,
    log: &SampleLog<'_>,
    samples: &[Sample],
    chosen: Option<usize>,
) {
    for (index, sample) in samples.iter().enumerate() {
        if Some(index) == chosen {
            continue;
        }
        let base = log.record(&unit.name, address, size, &sample.model, &sample.reply);
        let row = CallRecord {
            outcome: sample.outcome.clone(),
            sample_index: Some(index as u64),
            accepted: Some(false),
            texts: CallTexts {
                candidate_source: sample.code.clone(),
                candidate_header: sample.header.clone(),
                ..base.texts
            },
            ..base
        };
        if let Err(error) = record(&row) {
            rebyte_core::job_context::emit_stderr(format!(
                "  {} {address:#x} best-of-N sample {index}: recording failed: {error}",
                unit.name
            ));
        }
    }
}

struct DraftCandidate {
    /// Index of the sample the draft came from.
    sample: usize,
    header: Option<String>,
    source_path: PathBuf,
    stem_name: String,
}

/// Dispatches one draft per model of `samples` in parallel, compiles them in one `/MP` micro-batch, evaluates
/// them with `FastVM`, and picks either the first passing draft or the highest-scoring failure.
#[allow(clippy::too_many_arguments)]
pub(super) fn run_best_of_n_sample(
    unit: &recipe::UnitFile,
    address: u64,
    size: u64,
    page: &str,
    raw_header: &str,
    raw_source: &str,
    settled: &[u64],
    folder: &Path,
    trial: &Path,
    samples: &[ModelRef],
    log: &SampleLog<'_>,
) -> Result<Option<BestOfNResult>, crate::Error> {
    let parent_ctx = rebyte_core::job_context::capture();
    let replies: Vec<(String, ModelReply)> = std::thread::scope(|scope| {
        let handles: Vec<_> = samples
            .iter()
            .enumerate()
            .map(|(idx, &call_model)| {
                let out_path = folder.join(format!("reply-bon-{idx}.json"));
                let ctx = parent_ctx.clone();
                scope.spawn(move || {
                    rebyte_core::job_context::with_context(ctx, || {
                        let reply = callers::call(
                            &CallRequest::new(call_model, PromptMode::CodeBlocksOnly, page, None),
                            &CallSink { out: &out_path },
                        );
                        (call_model.backend_model(), reply)
                    })
                })
            })
            .collect();
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    });

    let mut samples: Vec<Sample> = replies
        .into_iter()
        .map(|(model, reply)| Sample {
            outcome: if reply.is_error || reply.result.is_empty() {
                "call-error".to_string()
            } else {
                "not-scored".to_string()
            },
            reply,
            model,
            header: None,
            code: None,
        })
        .collect();
    let mut drafts: Vec<DraftCandidate> = Vec::new();
    for (idx, sample) in samples.iter_mut().enumerate() {
        if sample.reply.is_error || sample.reply.result.is_empty() {
            continue;
        }
        let (hdr_edit, code_opt) = model_reply::blocks_of_with_patch(&sample.reply.result);
        sample.code.clone_from(&code_opt);
        let Some(raw_code) = code_opt else {
            sample.outcome = "no-block".to_string();
            continue;
        };
        if !raw_offsets(unit, &raw_code).is_empty() {
            sample.outcome = "refused-raw-offsets".to_string();
            continue;
        }
        let Ok(updated_header) = resolve_session_header_edit(raw_header, None, hdr_edit.as_ref())
        else {
            sample.outcome = "header-patch-failed".to_string();
            continue;
        };
        if updated_header
            .as_deref()
            .is_some_and(|hdr| !forbidden_symbol_macro(hdr).is_empty())
        {
            sample.outcome = "refused-raw-offsets".to_string();
            continue;
        }
        sample.header.clone_from(&updated_header);
        // Header-editing drafts cannot share a single include dir in one micro-batch; skip to normal path if any.
        if updated_header.is_some() {
            drafts.push(DraftCandidate {
                sample: idx,
                header: updated_header,
                source_path: trial.join(format!("{}_bon_{idx}.cpp", unit.stem)),
                stem_name: format!("{}__{address:x}_bon_{idx}", unit.stem),
            });
            continue;
        }
        let code = pre_compile_sanitize(&sanitize_unit_code(&raw_code, address, settled), address);
        let src_path = trial.join(format!("{}_bon_{idx}.cpp", unit.stem));
        let src_text = rebyte_core::source_sections::upsert_cpp_section(raw_source, address, &code);
        write_text(&src_path, &src_text)?;
        drafts.push(DraftCandidate {
            sample: idx,
            header: None,
            source_path: src_path,
            stem_name: format!("{}__{address:x}_bon_{idx}", unit.stem),
        });
    }
    if drafts.is_empty() {
        record_samples(unit, address, size, log, &samples, None);
        return Ok(None);
    }

    // Batch-compile all header-free drafts in a single `cl.exe /MP` call.
    let batch_indices: Vec<usize> = drafts
        .iter()
        .enumerate()
        .filter(|(_, d)| d.header.is_none())
        .map(|(i, _)| i)
        .collect();
    let mut compiled: Vec<Option<(Option<PathBuf>, String)>> = vec![None; drafts.len()];
    if !batch_indices.is_empty() {
        let root = paths::root()?;
        let engine_include = paths::engine_include_dir(&root);
        let mut search = Vec::new();
        let area_inc = engine_include.join(&unit.area);
        if area_inc.is_dir() {
            search.push(area_inc);
        }
        search.push(engine_include);
        let reqs: Vec<MicroCompileRequest> = batch_indices
            .iter()
            .map(|&i| MicroCompileRequest {
                source: drafts[i].source_path.clone(),
                stem_name: drafts[i].stem_name.clone(),
            })
            .collect();
        let batch_out = msvc::compile_units_micro_batch(&reqs, &search, msvc::toolset::FLAGS)?;
        for (i, res) in batch_indices.into_iter().zip(batch_out) {
            compiled[i] = Some(res);
        }
    }

    // Score each compiled candidate with FastVM; return first pass or highest-scoring failure.
    let mut best_idx: Option<usize> = None;
    let mut best_score: (u8, usize, i64, usize) = (0, 0, i64::MIN, 0);
    let mut passed: Option<usize> = None;

    for (idx, draft) in drafts.iter().enumerate() {
        let compiled_obj = compiled[idx].as_ref();
        if matches!(compiled_obj, Some((None, _))) {
            samples[draft.sample].outcome = "no-build".to_string();
        }
        let Some((Some(obj_path), _)) = compiled_obj else {
            continue;
        };
        let Ok(coff) = ObjectFile::load(obj_path) else {
            continue;
        };
        let Ok(judged) = judge::judge_coff(&coff, unit, Some(&[address]), judge::RUNS) else {
            continue;
        };
        let Some(res) = judged.get(&address) else {
            continue;
        };
        samples[draft.sample].outcome.clone_from(&res.verdict);
        if matches!(
            res.verdict.as_str(),
            "identical" | "equivalent" | "not-covered"
        ) && !res.timed_out()
        {
            passed = Some(idx);
            break;
        }
        let runs = res.report.as_ref().map(|r| r.runs).unwrap_or(0);
        let cov_bp = res
            .report
            .as_ref()
            .map(|r| (r.coverage * 10_000.0) as i64)
            .unwrap_or(0);
        let neg_diff = usize::MAX - res.diff.len();
        let score = (1u8, runs, cov_bp, neg_diff);
        if score > best_score || best_idx.is_none() {
            best_score = score;
            best_idx = Some(idx);
        }
    }

    let chosen = drafts[passed.or(best_idx).unwrap_or(0)].sample;
    record_samples(unit, address, size, log, &samples, Some(chosen));
    Ok(Some(BestOfNResult {
        reply: samples.swap_remove(chosen).reply,
        sample_index: chosen as u64,
    }))
}
