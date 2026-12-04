//! Binary-splitting compile isolation so one failing candidate never poisons its unit batch.

use super::super::GeneratedFn;
use super::header_patch::{build_patched_header_for_blocks, stage_trial_header};
use super::render_block::render_block;
use crate::systems::verify::unit_check as judge;
use rebyte_core::units as recipe;

/// Compiles a subset of staged blocks for `unit` into a temporary `.cpp` probe file,
/// automatically staging a trial patched header when member clones require stub patching.
pub(super) fn compile_subset(
    unit: &recipe::UnitFile,
    existing_source: &str,
    existing_header: &str,
    blocks: &[(u64, u64, GeneratedFn)],
    batch_dir: &std::path::Path,
    tag: &str,
) -> Option<crate::engines::binary::object_file::ObjectFile> {
    let patched_header = build_patched_header_for_blocks(unit, existing_header, blocks);
    let effective_header = patched_header.as_deref().unwrap_or(existing_header);
    let extra_includes = if let Some(ref hdr) = patched_header {
        let inc_root = batch_dir.join(format!("iso_{}_{}_{tag}", unit.area, unit.stem));
        stage_trial_header(unit, &inc_root, hdr).ok()?
    } else {
        Vec::new()
    };
    let mut combined = existing_source.trim_end().to_string();
    for (addr, _, generated) in blocks {
        let block = render_block(*addr, generated, &combined, effective_header);
        combined.push_str("\n\n");
        combined.push_str(&block);
    }
    combined.push('\n');
    let probe_cpp = batch_dir.join(format!("{}__{}__{tag}.cpp", unit.area, unit.stem));
    std::fs::write(&probe_cpp, &combined).ok()?;
    let obj_name = format!("l0iso__{}__{}__{tag}", unit.area, unit.stem);
    judge::compile_object(unit, &probe_cpp, &extra_includes, Some(&obj_name))
        .ok()
        .and_then(Result::ok)
}

/// Recursively isolates compiling blocks via binary splitting when a combined multi-block
/// probe fails `cl.exe`, so one bad clone or pattern never poisons the rest of its unit.
pub(super) fn isolate_compiling_blocks(
    unit: &recipe::UnitFile,
    existing_source: &str,
    existing_header: &str,
    blocks: Vec<(u64, u64, GeneratedFn)>,
    batch_dir: &std::path::Path,
    seq: &mut usize,
) -> Vec<(u64, u64, GeneratedFn)> {
    if blocks.is_empty() {
        return Vec::new();
    }
    *seq += 1;
    let tag = format!("s{seq}");
    if compile_subset(
        unit,
        existing_source,
        existing_header,
        &blocks,
        batch_dir,
        &tag,
    )
    .is_some()
    {
        return blocks;
    }
    if blocks.len() == 1 {
        return Vec::new();
    }
    let mid = blocks.len() / 2;
    let mut right = blocks;
    let left = right.split_off(mid);
    let mut kept = isolate_compiling_blocks(
        unit,
        existing_source,
        existing_header,
        right,
        batch_dir,
        seq,
    );
    kept.extend(isolate_compiling_blocks(
        unit,
        existing_source,
        existing_header,
        left,
        batch_dir,
        seq,
    ));
    kept
}
