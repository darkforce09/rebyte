//! Single-function pattern and clone generation attempt invoked before model escalation.

use std::collections::HashMap;

use super::super::clones::match_clones_decoded;
use super::super::{
    GeneratedFn, MAX_CLONE_BYTES, MAX_RECOGNIZE_BYTES, clones_on, pattern_stage_on,
    recognize_decoded,
};
use super::decoded_insn;
use super::header_patch::{
    maybe_patch_member_header, stage_trial_header, verify_header_dependents,
};
use super::render_block::render_block;
use super::unit_files::{commit_accepted_with_clone, has_defined_section};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::llm::work_files::AcceptedCommit;
use crate::systems::verify::unit_check as judge;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

/// Attempts pattern recognition and clone propagation for a single open function before model
/// escalation. Returns `Ok(Some("generated"))` when a candidate compiles and passes verification
/// (saved to `src/` and `unit`), or `Ok(None)` so the caller proceeds to model steps.
pub fn try_generate_for_ladder(
    unit: &mut recipe::UnitFile,
    address: u64,
    size: u64,
    baseline_identities: &mut HashMap<u64, String>,
) -> Result<Option<String>, crate::Error> {
    if !pattern_stage_on() || size == 0 || size > MAX_CLONE_BYTES {
        return Ok(None);
    }
    let image = OrigImage::load_cached(&paths::executable()?)?;
    let Some(insns) = decoded_insn::decode(&image, address, size as usize) else {
        return Ok(None);
    };
    let ctx = rebyte_core::CoreContext::discover()?;
    let header_path = unit.header_path(ctx.root());
    let mut existing_header: Option<String> = None;

    let mut candidates: Vec<GeneratedFn> = Vec::new();
    if size <= MAX_RECOGNIZE_BYTES
        && let Some(candidate) = recognize_decoded(&image, address, &insns)
    {
        candidates.push(candidate);
    }
    if candidates.is_empty() {
        existing_header = std::fs::read_to_string(&header_path).ok();
        candidates.extend(match_clones_decoded(
            &image,
            unit,
            address,
            size as usize,
            &insns,
            existing_header.as_deref(),
        ));
    }
    if candidates.is_empty() {
        return Ok(None);
    }
    let source_path = unit.source_path(ctx.root());
    let existing_source = std::fs::read_to_string(&source_path).unwrap_or_default();
    let existing_header = existing_header
        .unwrap_or_else(|| std::fs::read_to_string(&header_path).unwrap_or_default());
    if has_defined_section(&existing_source, address) {
        return Ok(None);
    }

    let relative = format!("src/{}/{}.cpp", unit.area, unit.stem);
    let settled: Vec<u64> = unit
        .rows
        .iter()
        .filter(|row| row.source == relative && row.address != address)
        .map(|row| row.address)
        .collect();
    let work = crate::engines::llm::work_files::work_dir()?;
    let l0_dir = rebyte_core::workspace::unit_trials_in(&work, &unit.area, &unit.stem)
        .join(format!("{address:x}"))
        .join("l0");
    std::fs::create_dir_all(&l0_dir).map_err(|source| crate::Error::Io {
        op: "creating",
        path: l0_dir.clone(),
        source,
    })?;

    for (cand_idx, generated) in candidates.into_iter().enumerate() {
        let patched_header =
            maybe_patch_member_header(unit, &existing_header, address, &generated.body);
        let effective_header = patched_header.as_deref().unwrap_or(&existing_header);
        let extra_includes = if let Some(ref hdr) = patched_header {
            let inc_root = l0_dir.join(format!("inc_c{cand_idx}"));
            stage_trial_header(unit, &inc_root, hdr)?
        } else {
            Vec::new()
        };
        let block = render_block(address, &generated, &existing_source, effective_header);
        let candidate_source = format!("{}\n\n{block}\n", existing_source.trim_end());
        let probe_cpp = l0_dir.join(format!("{}_c{cand_idx}.cpp", unit.stem));
        std::fs::write(&probe_cpp, &candidate_source).map_err(|source| crate::Error::Io {
            op: "writing",
            path: probe_cpp.clone(),
            source,
        })?;
        let obj_name = format!("l0__{}__{}__{address:x}_c{cand_idx}", unit.area, unit.stem);
        let Ok(Ok(coff)) =
            judge::compile_object(unit, &probe_cpp, &extra_includes, Some(&obj_name))
        else {
            continue;
        };
        let judged = judge::judge_coff(&coff, unit, Some(&[address]), judge::RUNS)?;
        let Some(res) = judged.get(&address) else {
            continue;
        };
        let accepted =
            matches!(res.verdict.as_str(), "identical" | "equivalent") && !res.timed_out();
        if !accepted {
            continue;
        }

        // Verify no settled sibling in the same unit regressed (initializing baseline if needed).
        let sib = judge::check_settled_siblings(
            &coff,
            unit,
            &source_path,
            &settled,
            baseline_identities,
        )?;
        if !sib.broken.is_empty() {
            continue;
        }
        // When patching a member header stub, verify external units that `#include` this header.
        if patched_header.is_some()
            && !verify_header_dependents(
                ctx.root(),
                &unit.area,
                &unit.stem,
                &extra_includes,
                &format!("{address:x}_c{cand_idx}"),
            )?
        {
            continue;
        }
        let own_identity = judge::function_identities(&coff, unit, &[address])
            .ok()
            .and_then(|mut ids| ids.remove(&address));

        // Commit to `src/`, optional patched `include/`, and `units/` as `generated`.
        let clean_code = rebyte_core::source_sections::strip_leading_section_headers(&block);
        commit_accepted_with_clone(
            unit,
            AcceptedCommit {
                ctx: &ctx,
                address,
                size,
                new_state: recipe::FunctionState::Generated,
                relative_source: &relative,
                source_text: &candidate_source,
                header_text: patched_header.as_deref(),
                code: clean_code,
                trial_settled_ids: sib.trial_settled_ids,
                own_identity,
                record_embedding: true,
            },
            baseline_identities,
            Some(&image),
        )?;
        let tier = if generated.pattern.starts_with("clone-") {
            "clone"
        } else {
            "pattern"
        };
        rebyte_core::job_context::emit_stdout(format!(
            "  {} {:#x} ({} B): {tier} {} -> generated ({}, 0 tokens)",
            unit.name, address, size, generated.pattern, res.verdict
        ));
        return Ok(Some("generated".to_string()));
    }
    Ok(None)
}

/// Immediately cascades clone propagation across any remaining open twins in the same `unit`
/// right after a function in `unit` is accepted, unlocking sibling clones at 0 LLM tokens.
pub fn cascade_in_unit_clones(
    unit: &mut recipe::UnitFile,
    accepted_address: u64,
    baseline_identities: &mut HashMap<u64, String>,
) -> Result<usize, crate::Error> {
    if !clones_on() {
        return Ok(0);
    }
    let open_peers: Vec<(u64, u64)> = unit
        .rows
        .iter()
        .filter(|r| {
            r.state == recipe::FunctionState::Open
                && r.address != accepted_address
                && r.bytes >= 16
                && r.bytes <= MAX_CLONE_BYTES
        })
        .map(|r| (r.address, r.bytes))
        .collect();
    if open_peers.is_empty() {
        return Ok(0);
    }
    let image = OrigImage::load_cached(&paths::executable()?)?;
    let root = paths::root()?;
    let mut header_text = std::fs::read_to_string(unit.header_path(&root)).ok();
    let mut cascaded = 0usize;
    for (addr, bytes) in open_peers {
        if rebyte_core::job_context::is_stop_requested() {
            break;
        }
        let Some(insns) = decoded_insn::decode(&image, addr, bytes as usize) else {
            continue;
        };
        if match_clones_decoded(
            &image,
            unit,
            addr,
            bytes as usize,
            &insns,
            header_text.as_deref(),
        )
        .is_empty()
        {
            continue;
        }
        if try_generate_for_ladder(unit, addr, bytes, baseline_identities)?.is_some() {
            cascaded += 1;
            header_text = std::fs::read_to_string(unit.header_path(&root)).ok();
        }
    }
    Ok(cascaded)
}
