//! Dependency layering, three-way header merging, and rebase commits for parallel per-function runs.

use std::collections::{BTreeSet, HashMap};

use super::super::fixers::{contains_hole_placeholder, sanitize_unit_code};
use super::super::on_accepted::commit_model_loop_accept;
use super::super::state::{
    LoopEvent, global_header_coordinator, publish_event, verify_header_dependents,
};
use crate::engines::ghidra_data::orig_image;
use crate::engines::llm::work_files::{AcceptedCommit, fresh_trial, work_dir, write_text};
use crate::engines::msvc;
use crate::systems::verify::service as verify_service;
use crate::systems::verify::unit_check as judge;
use rebyte_core::units as recipe;

/// Partitions `takes` into callee-first dependency layers inside a unit: every
/// function in a layer has no remaining in-unit callee pending in the same or a
/// later layer, so functions within one layer can run in parallel (`--unit-jobs M`).
/// Cycles are broken deterministically in `takes` order.
pub fn dependency_layers(
    takes: &[(u64, u64)],
    callees: &HashMap<u64, BTreeSet<u64>>,
) -> Vec<Vec<(u64, u64)>> {
    let mut remaining: Vec<(u64, u64)> = takes.to_vec();
    let mut pending_addrs: BTreeSet<u64> = remaining.iter().map(|(a, _)| *a).collect();
    let mut layers = Vec::new();
    while !remaining.is_empty() {
        let mut ready = Vec::new();
        let mut next = Vec::new();
        for &(addr, size) in &remaining {
            let blocked = callees.get(&addr).is_some_and(|targets| {
                targets
                    .iter()
                    .any(|callee| *callee != addr && pending_addrs.contains(callee))
            });
            if blocked {
                next.push((addr, size));
            } else {
                ready.push((addr, size));
            }
        }
        if ready.is_empty() {
            // Break a mutual-recursion cycle deterministically using the first item in `takes`.
            ready.push(next.remove(0));
        }
        for &(addr, _) in &ready {
            pending_addrs.remove(&addr);
        }
        layers.push(ready);
        remaining = next;
    }
    layers
}

pub(super) struct ParallelCandidate {
    pub(super) address: u64,
    pub(super) size: u64,
    pub(super) outcome: String,
    pub(super) timed_out: bool,
    pub(super) code: Option<String>,
    pub(super) new_header: Option<String>,
    pub(super) last_step_draft: Option<String>,
    pub(super) last_step_feedback: Option<String>,
    pub(super) warm_carry: Option<crate::systems::session::WarmCarry>,
}

struct HeaderHunk<'a> {
    start: usize,
    end: usize,
    replacement: Vec<&'a str>,
}

fn split_header_lines(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    text.strip_suffix('\n')
        .unwrap_or(text)
        .split('\n')
        .collect()
}

/// Computes minimal line-level edit hunks transforming `base` into `edited`.
/// Returns `None` if the changed middle span is too large for the quadratic LCS table.
fn diff_line_hunks<'a>(base: &[&'a str], edited: &[&'a str]) -> Option<Vec<HeaderHunk<'a>>> {
    let mut prefix = 0usize;
    while prefix < base.len() && prefix < edited.len() && base[prefix] == edited[prefix] {
        prefix += 1;
    }
    let mut suffix = 0usize;
    while suffix + prefix < base.len()
        && suffix + prefix < edited.len()
        && base[base.len() - 1 - suffix] == edited[edited.len() - 1 - suffix]
    {
        suffix += 1;
    }
    let b = &base[prefix..base.len() - suffix];
    let e = &edited[prefix..edited.len() - suffix];
    if b.is_empty() && e.is_empty() {
        return Some(Vec::new());
    }
    if b.is_empty() || e.is_empty() {
        return Some(vec![HeaderHunk {
            start: prefix,
            end: prefix + b.len(),
            replacement: e.to_vec(),
        }]);
    }
    let rows = b.len() + 1;
    let cols = e.len() + 1;
    if rows.saturating_mul(cols) > 4_000_000 {
        return None;
    }
    let mut dp = vec![0u32; rows * cols];
    for i in (0..b.len()).rev() {
        for j in (0..e.len()).rev() {
            dp[i * cols + j] = if b[i] == e[j] {
                dp[(i + 1) * cols + (j + 1)] + 1
            } else {
                dp[(i + 1) * cols + j].max(dp[i * cols + (j + 1)])
            };
        }
    }
    let mut hunks = Vec::new();
    let (mut i, mut j) = (0usize, 0usize);
    while i < b.len() || j < e.len() {
        if i < b.len() && j < e.len() && b[i] == e[j] {
            i += 1;
            j += 1;
            continue;
        }
        let b_lo = i;
        let e_lo = j;
        while i < b.len() || j < e.len() {
            if i < b.len() && j < e.len() && b[i] == e[j] {
                break;
            }
            if i < b.len() && (j == e.len() || dp[(i + 1) * cols + j] >= dp[i * cols + (j + 1)]) {
                i += 1;
            } else {
                j += 1;
            }
        }
        hunks.push(HeaderHunk {
            start: prefix + b_lo,
            end: prefix + i,
            replacement: e[e_lo..j].to_vec(),
        });
    }
    Some(hunks)
}

/// Three-way line merge of concurrent parallel header edits (`base` -> `current` and
/// `base` -> `incoming`). Disjoint edits (including adjacent single-line method signature
/// updates) and identical edits merge cleanly; overlapping edits or insertions at the same
/// anchor return `None` so the caller falls back to a serial attempt.
pub(in crate::systems::model_loop) fn merge_headers_three_way(
    base: &str,
    current: &str,
    incoming: &str,
) -> Option<String> {
    let base_n = base.replace("\r\n", "\n");
    let curr_n = current.replace("\r\n", "\n");
    let inc_n = incoming.replace("\r\n", "\n");
    if inc_n == base_n {
        return Some(curr_n);
    }
    if curr_n == base_n {
        return Some(inc_n);
    }
    if inc_n == curr_n {
        return Some(curr_n);
    }
    let base_lines = split_header_lines(&base_n);
    let curr_lines = split_header_lines(&curr_n);
    let inc_lines = split_header_lines(&inc_n);
    let current_hunks = diff_line_hunks(&base_lines, &curr_lines)?;
    let incoming_hunks = diff_line_hunks(&base_lines, &inc_lines)?;

    let strictly_before = |a: &HeaderHunk<'_>, b: &HeaderHunk<'_>| -> bool {
        a.end < b.start || (a.end == b.start && a.start < a.end && b.start < b.end)
    };
    let mut out: Vec<&str> = Vec::with_capacity(base_lines.len() + 16);
    let (mut ci, mut ii, mut pos) = (0usize, 0usize, 0usize);
    while ci < current_hunks.len() && ii < incoming_hunks.len() {
        let c = &current_hunks[ci];
        let inc = &incoming_hunks[ii];
        if c.start == inc.start && c.end == inc.end && c.replacement == inc.replacement {
            out.extend_from_slice(&base_lines[pos..c.start]);
            out.extend_from_slice(&c.replacement);
            pos = c.end;
            ci += 1;
            ii += 1;
        } else if strictly_before(c, inc) {
            out.extend_from_slice(&base_lines[pos..c.start]);
            out.extend_from_slice(&c.replacement);
            pos = c.end;
            ci += 1;
        } else if strictly_before(inc, c) {
            out.extend_from_slice(&base_lines[pos..inc.start]);
            out.extend_from_slice(&inc.replacement);
            pos = inc.end;
            ii += 1;
        } else {
            return None;
        }
    }
    while ci < current_hunks.len() {
        let c = &current_hunks[ci];
        out.extend_from_slice(&base_lines[pos..c.start]);
        out.extend_from_slice(&c.replacement);
        pos = c.end;
        ci += 1;
    }
    while ii < incoming_hunks.len() {
        let inc = &incoming_hunks[ii];
        out.extend_from_slice(&base_lines[pos..inc.start]);
        out.extend_from_slice(&inc.replacement);
        pos = inc.end;
        ii += 1;
    }
    out.extend_from_slice(&base_lines[pos..]);
    let mut merged = out.join("\n");
    if !merged.is_empty() && !merged.ends_with('\n') {
        merged.push('\n');
    }
    Some(merged)
}

/// Rebases a passing parallel candidate onto the unit's live in-memory header and source,
/// re-verifying `[address]` plus any changed accepted siblings before committing.
/// Updates `current_source` and `current_header` on commit, returning `Ok(Some(final_outcome))`,
/// or `Ok(None)` when rebase failed and the caller should fall back to a clean serial attempt.
pub(super) fn commit_parallel_candidate(
    unit: &mut recipe::UnitFile,
    cand: &ParallelCandidate,
    current_source: &mut String,
    current_header: &mut String,
    baseline_identities: &mut HashMap<u64, String>,
    record_embeddings: bool,
) -> Result<Option<String>, crate::Error> {
    let Some(raw_code) = cand.code.as_deref() else {
        return Ok(None);
    };
    let address = cand.address;
    let relative = format!("src/{}/{}.cpp", unit.area, unit.stem);
    let ctx = rebyte_core::CoreContext::discover()?;
    let source_path = unit.source_path(ctx.root());
    let settled: Vec<u64> = unit
        .rows
        .iter()
        .filter(|row| row.source == relative)
        .map(|row| row.address)
        .collect();
    let code = sanitize_unit_code(raw_code, address, &settled);
    if contains_hole_placeholder(&code) {
        return Ok(None);
    }
    let work = work_dir()?;
    let folder = rebyte_core::workspace::unit_trials_in(&work, &unit.area, &unit.stem)
        .join(format!("{address:x}"));
    let trial = fresh_trial(&folder, 99, &unit.area)?;
    if let Some(ref hdr) = cand.new_header {
        let trial_header = trial
            .join("include")
            .join(&unit.area)
            .join(format!("{}.h", unit.stem));
        write_text(&trial_header, hdr)?;
    }
    let source_text =
        rebyte_core::source_sections::upsert_cpp_section(current_source, address, &code);
    let trial_source = trial.join(source_path.file_name().unwrap_or_default());
    write_text(&trial_source, &source_text)?;
    let verifier = verify_service::default_verifier();
    let Ok(retained) = verifier.compile_only(
        unit,
        &trial_source,
        &[trial.join("include")],
        msvc::toolset::FLAGS,
        Some(&format!("{}__{address:x}_rebase", unit.stem)),
    )?
    else {
        return Ok(None);
    };
    let coff = &retained.coff;
    if !coff.conflicting_fun_overloads().is_empty() {
        return Ok(None);
    }
    let candidate_results =
        verifier.check_object(coff, unit, Some(&[address]), judge::RUNS, None)?;
    let Some(result) = candidate_results.get(&address) else {
        return Ok(None);
    };
    let verdict = result.verdict.as_str();
    if !matches!(verdict, "identical" | "equivalent" | "not-covered") {
        return Ok(None);
    }
    let sib = verifier.check_siblings(
        coff,
        unit,
        &source_path,
        &settled,
        baseline_identities,
        Some((address, &source_text)),
    )?;
    if !sib.broken.is_empty() {
        return Ok(None);
    }
    if cand.new_header.is_some()
        && verify_header_dependents(
            ctx.root(),
            &unit.area,
            &unit.stem,
            &trial.join("include"),
            &format!("{address:x}_rebase"),
        )?
        .is_err()
    {
        return Ok(None);
    }
    let _header_guard = cand
        .new_header
        .is_some()
        .then(|| global_header_coordinator().mutex_for(&unit.area, &unit.stem));
    let _header_lock = _header_guard
        .as_ref()
        .map(|m| m.lock().unwrap_or_else(|e| e.into_inner()));
    let timed_out = result.timed_out() || cand.timed_out;
    let new_state = match judge::state_for(verdict, timed_out) {
        Some(state) => recipe::FunctionState::parse(state)?,
        None => unit
            .row(address)
            .map(|r| r.state)
            .unwrap_or(recipe::FunctionState::Open),
    };
    let own_identity = judge::function_identities(coff, unit, &[address])
        .ok()
        .and_then(|mut ids| ids.remove(&address));
    let fully_accepted = matches!(verdict, "identical" | "equivalent") && !timed_out;
    let header_changed = cand.new_header.is_some();
    let image = orig_image()?;
    commit_model_loop_accept(
        unit,
        AcceptedCommit {
            ctx: &ctx,
            address,
            size: cand.size,
            new_state,
            relative_source: &relative,
            source_text: &source_text,
            header_text: cand.new_header.as_deref(),
            code: &code,
            trial_settled_ids: sib.trial_settled_ids,
            own_identity,
            record_embedding: record_embeddings && fully_accepted,
        },
        baseline_identities,
        fully_accepted.then_some(image.as_ref()),
    )?;
    *current_source = source_text;
    if let Some(ref hdr) = cand.new_header {
        current_header.clone_from(hdr);
        publish_event(LoopEvent::HeaderUpdated {
            area: unit.area.clone(),
            stem: unit.stem.clone(),
            path: unit.header_path(ctx.root()),
            changed_by: address,
        });
    }
    let final_outcome = if verdict == "equivalent" && timed_out {
        "equivalent-out-of-time".to_string()
    } else {
        verdict.to_string()
    };
    publish_event(LoopEvent::FunctionAccepted {
        area: unit.area.clone(),
        stem: unit.stem.clone(),
        address,
        outcome: final_outcome.clone(),
        header_changed,
    });
    Ok(Some(final_outcome))
}
