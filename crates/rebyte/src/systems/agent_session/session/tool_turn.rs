//! Executes all parsed tool calls of one agent turn and collects their outputs and verdicts.

use std::collections::HashMap;

use super::super::tools::{
    ToolCall, execute_check, execute_finish_review, tool_audit, tool_data, tool_disasm,
    tool_pseudo, tool_read_file,
};
use super::page::SessionContext;
use super::session_state::SessionState;
use crate::engines::llm::work_files;
use crate::systems::c2_tools::why as c2_why;
use crate::systems::verify::{emulation_check, unit_check as judge};
use rebyte_core::units as recipe;

/// Aggregated tool outputs, summary labels, and verdict from executing one turn's tool calls.
pub(super) struct ToolTurnResult {
    pub(super) outputs: Vec<String>,
    pub(super) turn_labels: Vec<String>,
    pub(super) turn_result: judge::FunctionCheck,
    pub(super) turn_outcome: String,
    pub(super) accepted: Option<String>,
}

fn is_readonly_inspect(call: &ToolCall) -> bool {
    matches!(
        call,
        ToolCall::Disasm { .. }
            | ToolCall::Pseudo { .. }
            | ToolCall::Data { .. }
            | ToolCall::ReadFile { .. }
    )
}

fn run_readonly_inspect(ctx: &SessionContext, call: &ToolCall) -> (String, String) {
    match call {
        ToolCall::Disasm {
            address: addr,
            offset,
            bytes,
        } => (
            "disasm".to_string(),
            tool_disasm(&ctx.image, ctx.address, *addr, *offset, *bytes),
        ),
        ToolCall::Pseudo { address: addr } => (format!("pseudo({addr:#x})"), tool_pseudo(*addr)),
        ToolCall::Data {
            address: addr,
            bytes,
        } => (
            format!("data({addr:#x})"),
            tool_data(&ctx.image, *addr, *bytes),
        ),
        ToolCall::ReadFile {
            path,
            start_line,
            end_line,
        } => (
            format!("read_file({path})"),
            tool_read_file(ctx.core.root(), path, *start_line, *end_line),
        ),
        _ => unreachable!("only called on read-only inspect tools"),
    }
}

/// Runs each tool call in `calls` against the image, Ghidra data, workspace files, or checker.
/// Batches consecutive pure read-only inspection calls in parallel via `std::thread::scope`.
pub(super) fn execute_tool_calls(
    ctx: &SessionContext,
    unit: &mut recipe::UnitFile,
    calls: Vec<ToolCall>,
    loop_warning: Option<String>,
    state: &mut SessionState,
    baseline_identities: &mut HashMap<u64, String>,
    early_exit: &mut Option<(&'static str, String)>,
) -> Result<ToolTurnResult, crate::Error> {
    let address = ctx.address;
    let size = ctx.size;
    let budget = ctx.budget;

    let mut outputs: Vec<String> = Vec::new();
    let mut turn_labels: Vec<String> = Vec::new();
    let mut turn_result = judge::FunctionCheck::default();
    let mut turn_outcome = "tool".to_string();
    let mut accepted: Option<String> = None;

    let mut idx = 0usize;
    while idx < calls.len() {
        if is_readonly_inspect(&calls[idx]) {
            let run_start = idx;
            while idx < calls.len() && is_readonly_inspect(&calls[idx]) {
                idx += 1;
            }
            let slice = &calls[run_start..idx];
            if slice.len() == 1 {
                let (lbl, out) = run_readonly_inspect(ctx, &slice[0]);
                turn_labels.push(lbl);
                outputs.push(out);
            } else {
                let parent_ctx = rebyte_core::job_context::capture();
                let batch_out: Vec<(String, String)> = std::thread::scope(|scope| {
                    let handles: Vec<_> = slice
                        .iter()
                        .map(|c| {
                            let pctx = parent_ctx.clone();
                            scope.spawn(move || {
                                rebyte_core::job_context::with_context(pctx, || {
                                    run_readonly_inspect(ctx, c)
                                })
                            })
                        })
                        .collect();
                    handles
                        .into_iter()
                        .map(|h| {
                            h.join().unwrap_or_else(|_| {
                                ("inspect".to_string(), "tool panicked".to_string())
                            })
                        })
                        .collect()
                });
                for (lbl, out) in batch_out {
                    turn_labels.push(lbl);
                    outputs.push(out);
                }
            }
            continue;
        }
        let call = calls[idx].clone();
        idx += 1;
        match call {
            ToolCall::Disasm { .. }
            | ToolCall::Pseudo { .. }
            | ToolCall::Data { .. }
            | ToolCall::ReadFile { .. } => unreachable!("handled above"),
            ToolCall::DiagnoseSeed { seed } => {
                if state.checks_used >= budget {
                    outputs.push(format!(
                        "`diagnose_seed` skipped: checker budget exhausted ({budget}/{budget})."
                    ));
                    continue;
                }
                state.checks_used += 1;
                turn_labels.push(format!("diagnose_seed({seed})"));
                match state.last_coff.as_ref() {
                    None => outputs.push(
                        "`diagnose_seed`: no compiled candidate yet — run `check` first."
                            .to_string(),
                    ),
                    Some(coff) => match judge::diagnose_coff_seed(coff, unit, address, seed) {
                        Ok((agreed, div)) => {
                            let status = if agreed { "AGREED" } else { "DIFFERS" };
                            outputs.push(format!(
                                "Seed {seed} replay ({status}):\n\n{}",
                                emulation_check::format_divergence(&div)
                            ));
                            turn_outcome = format!("diagnose-{status}");
                        }
                        Err(err) => {
                            outputs.push(format!("`diagnose_seed` failed for seed {seed}: {err}"));
                        }
                    },
                }
            }
            ToolCall::C2Why => {
                if state.checks_used >= budget {
                    outputs.push(format!(
                        "`c2_why` skipped: checker budget exhausted ({budget}/{budget})."
                    ));
                    continue;
                }
                state.checks_used += 1;
                turn_labels.push("c2_why".to_string());
                match state.last_trial.as_ref() {
                    None => outputs.push(
                        "`c2_why`: no compiled candidate yet — run `check` first.".to_string(),
                    ),
                    Some((source, include)) => {
                        let root = ctx.core.root();
                        let traced = c2_why::candidate_target(
                            root,
                            address,
                            source,
                            std::slice::from_ref(include),
                        )
                        .and_then(|target| c2_why::findings_for(root, &target));
                        outputs.push(match traced {
                            Ok((_, findings)) => {
                                c2_why::hint_text(&findings, address, c2_why::MAX_HINT_CHARS)
                            }
                            Err(err) => format!("`c2_why` failed: {err}"),
                        });
                    }
                }
            }
            ToolCall::DataflowSlice { seed } => {
                if state.checks_used >= budget {
                    outputs.push(format!(
                        "`dataflow_slice` skipped: checker budget exhausted ({budget}/{budget})."
                    ));
                    continue;
                }
                state.checks_used += 1;
                turn_labels.push(format!("dataflow_slice({seed})"));
                match state.last_coff.as_ref() {
                    None => outputs.push(
                        "`dataflow_slice`: no compiled candidate yet — run `check` first."
                            .to_string(),
                    ),
                    Some(coff) => match judge::diagnose_coff_seed(coff, unit, address, seed) {
                        Ok((_, div)) => {
                            let mut parts = vec![format!(
                                "Seed {seed} backward dataflow slice (first difference: {}):",
                                div.first_difference
                            )];
                            if !div.orig_slice.is_empty() {
                                parts.push(format!(
                                    "Game slice:\n  {}",
                                    div.orig_slice.join("\n  ")
                                ));
                            }
                            if !div.recomp_slice.is_empty() {
                                parts.push(format!(
                                    "Our slice:\n  {}",
                                    div.recomp_slice.join("\n  ")
                                ));
                            }
                            if div.orig_slice.is_empty() && div.recomp_slice.is_empty() {
                                parts.push("(no dataflow slice captured on this seed)".to_string());
                            }
                            outputs.push(parts.join("\n\n"));
                            turn_outcome = "dataflow-slice".to_string();
                        }
                        Err(err) => {
                            outputs.push(format!("`dataflow_slice` failed for seed {seed}: {err}"));
                        }
                    },
                }
            }
            ToolCall::Audit { part, region } => {
                turn_labels.push(format!("audit({part})"));
                outputs.push(tool_audit(
                    &ctx.image,
                    unit,
                    address,
                    size,
                    state.last_coff.as_ref(),
                    state.last_obj.as_ref(),
                    &part,
                    region,
                ));
            }
            ToolCall::FinishReview => {
                turn_labels.push("finish_review".to_string());
                let (msg, done) =
                    execute_finish_review(&ctx.core, unit, address, state, baseline_identities)?;
                outputs.push(msg);
                if let Some(done_outcome) = done {
                    turn_outcome.clone_from(&done_outcome);
                    accepted = Some(done_outcome);
                    break;
                }
            }
            ToolCall::GiveUp { reason } => {
                turn_labels.push("give_up".to_string());
                work_files::write_text(&ctx.l3_dir.join("give_up.txt"), &format!("{reason}\n"))?;
                turn_outcome = "gave-up".to_string();
                state.last_outcome = "gave-up".to_string();
                outputs.push(format!("Session ended via `give_up`: {reason}"));
                *early_exit = Some(("gave-up", reason));
                break;
            }
            ToolCall::Check { runs, header, code } => {
                if state.checks_used >= budget {
                    outputs.push(format!(
                        "`check` skipped: checker budget exhausted ({budget}/{budget})."
                    ));
                    continue;
                }
                state.checks_used += 1;
                turn_labels.push(format!("check(runs={runs})"));
                let (msg, done, res, out_label) = execute_check(
                    &ctx.core,
                    &ctx.image,
                    unit,
                    address,
                    size,
                    runs,
                    header,
                    code,
                    state,
                    baseline_identities,
                    true,
                )?;
                turn_result = res;
                turn_outcome = out_label;
                outputs.push(msg);
                if let Some(done_outcome) = done {
                    accepted = Some(done_outcome);
                    break;
                }
            }
            ToolCall::Invalid(err) => {
                turn_labels.push("invalid-tool".to_string());
                outputs.push(format!("Tool error: {err}"));
            }
        }
    }

    if let Some(warn) = loop_warning {
        outputs.push(warn);
    }

    Ok(ToolTurnResult {
        outputs,
        turn_labels,
        turn_result,
        turn_outcome,
        accepted,
    })
}
