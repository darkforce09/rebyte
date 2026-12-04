//! Per-unit probe staging, compile isolation, sibling verification, and commits for bulk generation.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::super::clones::record_accepted_clone;
use super::super::{GenSummary, GeneratedFn};
use super::compile_isolation::{compile_subset, isolate_compiling_blocks};
use super::dependents::{dependents, stale_callers, targets_first, without_sections};
use super::header_patch::{
    build_patched_header_for_blocks, stage_trial_header, verify_header_dependents,
};
use super::render_block::render_block;
use super::unit_files::{ensure_header_no_llm, has_defined_section};
use crate::engines::binary::orig_image::OrigImage;
use crate::systems::verify::unit_check as judge;
use rebyte_core::units as recipe;

/// Recognised functions the run leaves open, each with the reason.
pub(super) type LeftOpen = HashMap<u64, String>;

/// The unit has no header and none can be made without a model.
const NO_HEADER: &str = "its unit has no header";
/// The function's block is already in the unit's source.
const ALREADY_IN_SOURCE: &str = "already in the source";
const NO_BUILD: &str = "does not build";
const BREAKS_SIBLING: &str = "breaks an accepted function of its unit";

/// Records `reason` for each of `addrs`.
fn leave_open(left_open: &mut LeftOpen, addrs: impl IntoIterator<Item = u64>, reason: &str) {
    for addr in addrs {
        left_open.insert(addr, reason.to_string());
    }
}

/// Names why a judged candidate was not accepted.
pub(in crate::systems::pattern_generator) fn verdict_reason(
    result: Option<&judge::FunctionCheck>,
) -> String {
    match result {
        None => "not judged".to_string(),
        Some(res) if res.timed_out() => "out of time".to_string(),
        Some(res) if res.notes.iter().any(|note| note.contains("overload clash")) => {
            "overload clash".to_string()
        }
        Some(res) => res.verdict.clone(),
    }
}

/// One unit's staged candidate `.cpp` probe file and rendered blocks awaiting compilation and judging.
pub(super) struct StagedUnit {
    pub(super) uidx: usize,
    pub(super) probe_cpp: PathBuf,
    /// The unit's source without the sections of `rewritten`.
    pub(super) existing_source: String,
    /// The unit's unpatched header on disk prior to staging.
    pub(super) original_header: String,
    /// Effective staged header (patched when member clones needed stub patching).
    pub(super) existing_header: String,
    /// Non-empty when a trial patched header was staged for this unit.
    pub(super) trial_includes: Vec<PathBuf>,
    /// `(address, bytes, generated_fn)`
    pub(super) blocks: Vec<(u64, u64, GeneratedFn)>,
    /// Accepted functions among `blocks` that are written again: they declare a new function,
    /// or one the source already defines.
    pub(super) rewritten: HashSet<u64>,
    /// Whether one of `rewritten` declares a function the source already defines.
    pub(super) repairs: bool,
}

/// Shared inputs for staging the units of one pass.
pub(super) struct StageContext<'a> {
    pub(super) root: &'a Path,
    pub(super) image: &'a OrigImage,
    pub(super) batch_dir: &'a Path,
    pub(super) pass: usize,
    /// Whether the running owner may write a function of `(area, bytes)`.
    pub(super) mine: &'a (dyn Fn(&str, u64) -> bool + Sync),
}

/// Shared immutable context for judging and committing one staged unit in a bulk pass.
pub(super) struct JudgeUnitContext<'a> {
    pub(super) ctx: &'a rebyte_core::CoreContext,
    pub(super) image: &'a OrigImage,
    pub(super) batch_dir: &'a Path,
    pub(super) pass: usize,
    pub(super) use_clones: bool,
}

/// Ensures the unit has a header without calling an LLM, renders candidate blocks into a
/// combined probe `.cpp` file inside `batch_dir`, and returns `Ok(Some(StagedUnit))` when at
/// least one open block is ready to compile. Hits that are not staged go to `left_open`.
///
/// A hit is rendered after the hits it declares. An accepted generated function is rendered
/// again, after its target, when it declares a hit or a function the source already defines,
/// so each calls its target through the target's own declaration.
pub(super) fn stage_unit(
    sctx: &StageContext<'_>,
    uidx: usize,
    unit: &recipe::UnitFile,
    hits: Vec<(u64, u64, GeneratedFn)>,
    unbuildable_units: &mut HashSet<usize>,
    left_open: &mut LeftOpen,
) -> Result<Option<StagedUnit>, crate::Error> {
    if !ensure_header_no_llm(unit)? {
        unbuildable_units.insert(uidx);
        leave_open(left_open, hits.iter().map(|(addr, _, _)| *addr), NO_HEADER);
        return Ok(None);
    }
    let header_name = format!("{}/{}.h", unit.area, unit.stem);
    let (root, image, batch_dir, pass) = (sctx.root, sctx.image, sctx.batch_dir, sctx.pass);
    let source_path = unit.source_path(root);
    let existing_source = if source_path.is_file() {
        std::fs::read_to_string(&source_path).unwrap_or_default()
    } else {
        format!("#include \"{header_name}\"\n")
    };
    let original_header = std::fs::read_to_string(unit.header_path(root)).unwrap_or_default();
    let (present, hits): (Vec<_>, Vec<_>) = hits
        .into_iter()
        .partition(|(addr, _, _)| has_defined_section(&existing_source, *addr));
    leave_open(
        left_open,
        present.iter().map(|(addr, _, _)| *addr),
        ALREADY_IN_SOURCE,
    );
    let hits = targets_first(hits);
    let mine = |bytes: u64| (sctx.mine)(&unit.area, bytes);
    let mut rewrites = stale_callers(image, unit, &existing_source, &mine);
    let repairs = !rewrites.is_empty();
    for dependent in dependents(image, unit, &existing_source, &hits, &mine) {
        if !rewrites.iter().any(|(addr, _, _)| *addr == dependent.0) {
            rewrites.push(dependent);
        }
    }
    if hits.is_empty() && rewrites.is_empty() {
        return Ok(None);
    }
    let rewritten: HashSet<u64> = rewrites.iter().map(|(addr, _, _)| *addr).collect();
    let existing_source = if rewritten.is_empty() {
        existing_source
    } else {
        without_sections(&existing_source, &rewritten)
    };
    let blocks: Vec<(u64, u64, GeneratedFn)> = hits.into_iter().chain(rewrites).collect();
    let patched_header = build_patched_header_for_blocks(unit, &original_header, &blocks);
    let (existing_header, trial_includes) = if let Some(hdr) = patched_header {
        let inc_root = batch_dir.join(format!("inc_{}_{}_p{pass}", unit.area, unit.stem));
        let includes = stage_trial_header(unit, &inc_root, &hdr)?;
        (hdr, includes)
    } else {
        (original_header.clone(), Vec::new())
    };
    let mut combined = existing_source.trim_end().to_string();
    for (addr, _, generated) in &blocks {
        let block = render_block(*addr, generated, &combined, &existing_header);
        combined.push_str("\n\n");
        combined.push_str(&block);
    }
    combined.push('\n');
    let probe_cpp = batch_dir.join(format!("{}__{}_p{pass}.cpp", unit.area, unit.stem));
    std::fs::write(&probe_cpp, &combined).map_err(|source| crate::Error::Io {
        op: "writing",
        path: probe_cpp.clone(),
        source,
    })?;
    Ok(Some(StagedUnit {
        uidx,
        probe_cpp,
        existing_source,
        original_header,
        existing_header,
        trial_includes,
        blocks,
        rewritten,
        repairs,
    }))
}

/// Compiles (with binary-split isolation on multi-block failures), judges, checks settled
/// siblings, re-verifies when any block was dropped, and commits all verified functions for
/// one staged unit. Records any failing addresses in `left_open`, each with the reason, so
/// later passes skip them.
pub(super) fn judge_and_commit_unit(
    jctx: &JudgeUnitContext<'_>,
    unit: &mut recipe::UnitFile,
    item: StagedUnit,
    baseline_ids: &mut HashMap<u64, String>,
    left_open: &mut LeftOpen,
    summary: &mut GenSummary,
) -> Result<usize, crate::Error> {
    let root = jctx.ctx.root();
    let pass = jctx.pass;
    let relative = format!("src/{}/{}.cpp", unit.area, unit.stem);
    let settled: Vec<u64> = unit
        .rows
        .iter()
        .filter(|r| r.source == relative)
        .map(|r| r.address)
        .collect();
    let unit_source = unit.source_path(root);
    let rewritten = item.rewritten;
    let is_new = |addr: &u64| !rewritten.contains(addr);
    let new_addrs = |blocks: &[(u64, u64, GeneratedFn)]| -> Vec<u64> {
        blocks.iter().map(|(a, _, _)| *a).filter(is_new).collect()
    };
    let all_staged_addrs = new_addrs(&item.blocks);
    let obj_name = format!("l0batch__{}__{}_p{pass}", unit.area, unit.stem);
    let (active_blocks, coff) =
        match judge::compile_object(unit, &item.probe_cpp, &item.trial_includes, Some(&obj_name)) {
            Ok(Ok(coff)) => (item.blocks, coff),
            _ if item.blocks.len() > 1 => {
                let mut seq = 0usize;
                let kept = isolate_compiling_blocks(
                    unit,
                    &item.existing_source,
                    &item.original_header,
                    item.blocks,
                    jctx.batch_dir,
                    &mut seq,
                );
                if kept.is_empty() {
                    leave_open(left_open, all_staged_addrs, NO_BUILD);
                    return Ok(0);
                }
                let Some(coff) = compile_subset(
                    unit,
                    &item.existing_source,
                    &item.original_header,
                    &kept,
                    jctx.batch_dir,
                    &format!("kept_p{pass}"),
                ) else {
                    leave_open(left_open, all_staged_addrs, NO_BUILD);
                    return Ok(0);
                };
                (kept, coff)
            }
            _ => {
                leave_open(left_open, all_staged_addrs, NO_BUILD);
                return Ok(0);
            }
        };

    let active_set: HashSet<u64> = active_blocks.iter().map(|(a, _, _)| *a).collect();
    // An accepted function that does not build when written again would vanish from the
    // source: keep the unit as it is.
    if rewritten.iter().any(|addr| !active_set.contains(addr)) {
        leave_open(left_open, all_staged_addrs, NO_BUILD);
        return Ok(0);
    }
    leave_open(
        left_open,
        all_staged_addrs
            .into_iter()
            .filter(|addr| !active_set.contains(addr)),
        NO_BUILD,
    );

    let total_staged = active_blocks.len();
    let active_addrs: Vec<u64> = active_blocks.iter().map(|(a, _, _)| *a).collect();
    let judged = judge::judge_coff(&coff, unit, Some(&active_addrs), judge::RUNS)?;

    let mut passed: Vec<(u64, u64, GeneratedFn)> = Vec::with_capacity(active_blocks.len());
    let mut rewrite_fails: Option<u64> = None;
    for (addr, bytes, generated) in active_blocks {
        let result = judged.get(&addr);
        let ok = result.is_some_and(|res| {
            matches!(res.verdict.as_str(), "identical" | "equivalent") && !res.timed_out()
        });
        if ok {
            passed.push((addr, bytes, generated));
        } else if is_new(&addr) {
            leave_open(left_open, [addr], &verdict_reason(result));
        } else {
            rewrite_fails = Some(addr);
        }
    }
    // An accepted function that no longer holds when written again: keep the unit as it is.
    if let Some(addr) = rewrite_fails {
        rebyte_core::job_context::emit_debug(format!(
            "generate: {}/{} left open, {addr:#x} does not hold when written again",
            unit.area, unit.stem
        ));
        leave_open(left_open, new_addrs(&passed), BREAKS_SIBLING);
        return Ok(0);
    }
    if new_addrs(&passed).is_empty() && !item.repairs {
        return Ok(0);
    }

    let sib = judge::check_settled_siblings(&coff, unit, &unit_source, &settled, baseline_ids)?;
    if !sib.broken.is_empty() {
        rebyte_core::job_context::emit_debug(format!(
            "generate: {}/{} left open, an accepted function no longer holds: {}",
            unit.area,
            unit.stem,
            sib.broken.join("; ")
        ));
        leave_open(left_open, new_addrs(&passed), BREAKS_SIBLING);
        return Ok(0);
    }

    // Rebuild final unit source (and patched header, if any) containing ONLY verified passing blocks.
    let final_patched_header =
        build_patched_header_for_blocks(unit, &item.original_header, &passed);
    let final_header_ref = final_patched_header
        .as_deref()
        .unwrap_or(&item.original_header);
    let mut final_source = item.existing_source.trim_end().to_string();
    let mut rendered_blocks: Vec<(u64, u64, String)> = Vec::with_capacity(passed.len());
    for (addr, bytes, generated) in &passed {
        let block = render_block(*addr, generated, &final_source, final_header_ref);
        final_source.push_str("\n\n");
        final_source.push_str(&block);
        rendered_blocks.push((*addr, *bytes, block));
    }
    final_source.push('\n');

    let mut final_settled_ids = sib.trial_settled_ids;
    let mut final_coff = coff;
    let mut final_includes = item.trial_includes;
    let header_drifted = final_header_ref != item.existing_header.as_str();

    // Re-compile and re-judge `final_source` whenever any staged block was dropped so
    // removing an unaccepted block cannot silently break declarations/siblings or leak header edits.
    if passed.len() < total_staged || header_drifted {
        final_includes = if let Some(ref hdr) = final_patched_header {
            let inc_root = jctx
                .batch_dir
                .join(format!("final_inc_{}_{}_p{pass}", unit.area, unit.stem));
            stage_trial_header(unit, &inc_root, hdr)?
        } else {
            Vec::new()
        };
        let reverify_cpp = jctx
            .batch_dir
            .join(format!("{}__{}__final_p{pass}.cpp", unit.area, unit.stem));
        std::fs::write(&reverify_cpp, &final_source).map_err(|source| crate::Error::Io {
            op: "writing",
            path: reverify_cpp.clone(),
            source,
        })?;
        let reverify_name = format!("l0final__{}__{}_p{pass}", unit.area, unit.stem);
        let Ok(Ok(reverify_coff)) =
            judge::compile_object(unit, &reverify_cpp, &final_includes, Some(&reverify_name))
        else {
            leave_open(left_open, new_addrs(&passed), NO_BUILD);
            return Ok(0);
        };
        let passed_addrs: Vec<u64> = passed.iter().map(|(a, _, _)| *a).collect();
        let rejudged = judge::judge_coff(&reverify_coff, unit, Some(&passed_addrs), judge::RUNS)?;
        let not_held = passed_addrs.iter().find(|addr| {
            !rejudged.get(addr).is_some_and(|res| {
                matches!(res.verdict.as_str(), "identical" | "equivalent") && !res.timed_out()
            })
        });
        if let Some(addr) = not_held {
            let reason = verdict_reason(rejudged.get(addr));
            leave_open(left_open, new_addrs(&passed), &reason);
            return Ok(0);
        }
        let final_sib = judge::check_settled_siblings(
            &reverify_coff,
            unit,
            &unit_source,
            &settled,
            baseline_ids,
        )?;
        if !final_sib.broken.is_empty() {
            rebyte_core::job_context::emit_debug(format!(
                "generate: {}/{} left open, an accepted function no longer holds: {}",
                unit.area,
                unit.stem,
                final_sib.broken.join("; ")
            ));
            leave_open(left_open, new_addrs(&passed), BREAKS_SIBLING);
            return Ok(0);
        }
        final_settled_ids = final_sib.trial_settled_ids;
        final_coff = reverify_coff;
    }

    if let Some(ref patched_hdr) = final_patched_header {
        if !verify_header_dependents(
            root,
            &unit.area,
            &unit.stem,
            &final_includes,
            &format!("p{pass}"),
        )? {
            leave_open(left_open, new_addrs(&passed), BREAKS_SIBLING);
            return Ok(0);
        }
        let header_path = unit.header_path(root);
        std::fs::write(&header_path, patched_hdr).map_err(|source| crate::Error::Io {
            op: "writing",
            path: header_path,
            source,
        })?;
    }

    if let Some(parent) = unit_source.parent() {
        std::fs::create_dir_all(parent).map_err(|source| crate::Error::Io {
            op: "creating",
            path: parent.to_path_buf(),
            source,
        })?;
    }
    std::fs::write(&unit_source, &final_source).map_err(|source| crate::Error::Io {
        op: "writing",
        path: unit_source.clone(),
        source,
    })?;

    baseline_ids.extend(final_settled_ids);
    let passed_addrs: Vec<u64> = passed.iter().map(|(a, _, _)| *a).collect();
    if let Ok(new_ids) = judge::function_identities(&final_coff, unit, &passed_addrs) {
        baseline_ids.extend(new_ids);
    }

    let mut accepted_here = 0usize;
    for ((addr, bytes, generated), (_, _, block)) in passed.iter().zip(rendered_blocks) {
        // A function written again keeps the state it was accepted with.
        if !is_new(addr) {
            summary.rewritten += 1;
            continue;
        }
        if let Some(row) = unit.rows.iter_mut().find(|r| r.address == *addr) {
            row.state = recipe::FunctionState::Generated;
            row.source = relative.clone();
            summary.accepted += 1;
            summary.accepted_bytes += *bytes;
            accepted_here += 1;
            if generated.pattern.starts_with("clone-") {
                summary.clone_accepted += 1;
            } else {
                summary.pattern_accepted += 1;
            }
            if jctx.use_clones {
                record_accepted_clone(jctx.image, *addr, &unit.area, &unit.name, *bytes, &block);
            }
        }
    }
    rebyte_core::units::save_unit(unit, jctx.ctx)?;
    Ok(accepted_here)
}
