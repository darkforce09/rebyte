//! Exemplar ranking and candidate lookup for exact and constant-varying clones.

use std::collections::HashSet;

use super::super::GeneratedFn;
use super::super::decoded_insn::DecodedInsn;
use super::super::runner::header_patch::can_patch_or_use_member_header;
use super::index::{CloneExemplar, global_index};
use super::instantiate::{
    instantiate_clone, instantiate_t2_clone, instantiate_t3_clone, instantiate_t23_clone,
};
use super::skeleton::compute_skeleton_from_insns;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::ghidra_data;
use rebyte_core::units as recipe;

/// Maximum candidate exemplars tried per target function before falling through.
const MAX_EXEMPLAR_CANDIDATES: usize = 4;

fn common_prefix_len(a: &str, b: &str) -> usize {
    a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count()
}

fn rank_exemplars(matches: &mut Vec<&CloneExemplar>, unit: &recipe::UnitFile) {
    matches.sort_by_key(|ex| {
        let same_unit = usize::from(ex.unit_name != unit.name);
        let same_area = usize::from(ex.area != unit.area);
        let prefix_score = usize::MAX - common_prefix_len(&ex.unit_name, &unit.name);
        let is_member = usize::from(ex.class_ident.is_some());
        (
            same_unit,
            same_area,
            prefix_score,
            is_member,
            ex.cpp_code.len(),
            ex.address,
        )
    });
}

/// Finds up to [`MAX_EXEMPLAR_CANDIDATES`] mechanically instantiated clone candidates
/// (exact clones first, then constant-varying clones) for `(unit, address, size)` using
/// pre-decoded instructions and optional already-loaded unit header text.
pub(in super::super) fn match_clones_decoded(
    image: &OrigImage,
    unit: &recipe::UnitFile,
    address: u64,
    size: usize,
    insns: &[DecodedInsn],
    existing_header: Option<&str>,
) -> Vec<GeneratedFn> {
    if !rebyte_core::job_context::stage_switches().pattern.clones {
        return Vec::new();
    }
    let Some(target_skel) = compute_skeleton_from_insns(image, address, size, insns) else {
        return Vec::new();
    };
    let lock = global_index(image);
    let Ok(guard) = lock.read() else {
        return Vec::new();
    };
    let target_class = (!unit.free())
        .then(|| ghidra_data::identifier(&unit.name))
        .filter(|s| !s.is_empty());
    let header_allows_member = target_class
        .as_deref()
        .is_some_and(|cls| match existing_header {
            Some(hdr) => can_patch_or_use_member_header(hdr, cls, address),
            None => true,
        });

    let mut out = Vec::new();
    let mut seen_bodies = HashSet::new();

    // Exact clones (T1): identical immediates & constants, remapping FUN_/DAT_/PTR_ slots.
    let mut t1_matches = guard.lookup(&target_skel);
    rank_exemplars(&mut t1_matches, unit);
    for ex in t1_matches {
        if ex.class_ident.is_some() && !header_allows_member {
            continue;
        }
        if let Some(cand) = instantiate_clone(unit, address, &target_skel, ex)
            && seen_bodies.insert(cand.body.clone())
        {
            out.push(cand);
            if out.len() >= MAX_EXEMPLAR_CANDIDATES {
                return out;
            }
        }
    }

    // Constant-varying clones (T2): parameterized distinctive immediates and `.rdata` scalar floats.
    let mut t2_matches = guard.lookup_t2(&target_skel);
    rank_exemplars(&mut t2_matches, unit);
    for ex in t2_matches {
        if ex.class_ident.is_some() && !header_allows_member {
            continue;
        }
        if let Some(cand) = instantiate_t2_clone(unit, address, &target_skel, ex)
            && seen_bodies.insert(cand.body.clone())
        {
            out.push(cand);
            if out.len() >= MAX_EXEMPLAR_CANDIDATES {
                return out;
            }
        }
    }

    // Offset-shifted clones (T3): identical CFG/immediates with shifted non-stack displacements.
    let mut t3_matches = guard.lookup_t3(&target_skel);
    rank_exemplars(&mut t3_matches, unit);
    for ex in t3_matches {
        if ex.class_ident.is_some() && !header_allows_member {
            continue;
        }
        if let Some(cand) = instantiate_t3_clone(unit, address, &target_skel, ex)
            && seen_bodies.insert(cand.body.clone())
        {
            out.push(cand);
            if out.len() >= MAX_EXEMPLAR_CANDIDATES {
                return out;
            }
        }
    }

    // Combined constant- and offset-varying clones (T2+T3).
    let mut t23_matches = guard.lookup_t23(&target_skel);
    rank_exemplars(&mut t23_matches, unit);
    for ex in t23_matches {
        if ex.class_ident.is_some() && !header_allows_member {
            continue;
        }
        if let Some(cand) = instantiate_t23_clone(unit, address, &target_skel, ex)
            && seen_bodies.insert(cand.body.clone())
        {
            out.push(cand);
            if out.len() >= MAX_EXEMPLAR_CANDIDATES {
                break;
            }
        }
    }
    out
}
