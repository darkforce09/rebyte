//! Exact-clone and constant-varying-clone C++ instantiation from matched exemplars.

use std::collections::{HashMap, HashSet};

use super::super::GeneratedFn;
use super::index::CloneExemplar;
use super::literal_rewrite::replace_t2_literals_checked;
use super::rewrite::{
    collect_local_helper_defs, orig_symbol_tokens, replace_words_simultaneously,
    split_leading_decls,
};
use super::skeleton::FunctionSkeleton;
use crate::engines::ghidra_data;
use crate::engines::llm::model_reply;
use rebyte_core::units as recipe;

/// Attempts to instantiate one target function from a skeleton-matched [`CloneExemplar`].
pub(super) fn instantiate_clone(
    unit: &recipe::UnitFile,
    target_addr: u64,
    target_skel: &FunctionSkeleton,
    exemplar: &CloneExemplar,
) -> Option<GeneratedFn> {
    if exemplar.address == target_addr
        || exemplar.skeleton.fn_slots.len() != target_skel.fn_slots.len()
        || exemplar.skeleton.dat_slots.len() != target_skel.dat_slots.len()
    {
        return None;
    }

    // Build replacement map and verify slot bijection (no conflicting mapping for the
    // same exemplar address token).
    let mut replacements: HashMap<String, String> = HashMap::new();
    let mut insert_checked = |old: String, new: String| -> bool {
        if let Some(prev) = replacements.get(&old) {
            return prev == &new;
        }
        replacements.insert(old, new);
        true
    };

    let old_fn = format!("FUN_{:x}", exemplar.address);
    let new_fn = format!("FUN_{target_addr:x}");
    if !insert_checked(old_fn, new_fn) {
        return None;
    }
    // Also remap any L0 helper struct/namespace tags (`L0_<old>`, `L0Dst_<old>`, etc.).
    let old_hex = format!("{:x}", exemplar.address);
    let new_hex = format!("{target_addr:x}");
    for prefix in ["L0_", "L0Dst_", "L0Src_", "L0Fn_", "l0_"] {
        let old_tag = format!("{prefix}{old_hex}");
        if exemplar.cpp_code.contains(&old_tag)
            && !insert_checked(old_tag, format!("{prefix}{new_hex}"))
        {
            return None;
        }
    }

    for (&ex_va, &tgt_va) in exemplar
        .skeleton
        .fn_slots
        .iter()
        .zip(target_skel.fn_slots.iter())
    {
        if !insert_checked(format!("FUN_{ex_va:x}"), format!("FUN_{tgt_va:x}")) {
            return None;
        }
    }
    for (&ex_va, &tgt_va) in exemplar
        .skeleton
        .dat_slots
        .iter()
        .zip(target_skel.dat_slots.iter())
    {
        if !insert_checked(format!("DAT_{ex_va:x}"), format!("DAT_{tgt_va:x}"))
            || !insert_checked(format!("PTR_{ex_va:x}"), format!("PTR_{tgt_va:x}"))
            || !insert_checked(format!("FUN_{ex_va:x}"), format!("FUN_{tgt_va:x}"))
        {
            return None;
        }
    }

    // Reject if the exemplar C++ references an unmapped orig symbol (e.g. from a constant
    // or helper outside its own disassembly) that could silently dangle or mismatch.
    let ex_tokens = orig_symbol_tokens(&exemplar.cpp_code);
    for tok in &ex_tokens {
        if !replacements.contains_key(tok) {
            return None;
        }
    }

    // Class-member vs free-function compatibility.
    let mut helper_excludes: HashSet<&str> = HashSet::new();
    if let Some(ref ex_class) = exemplar.class_ident {
        if unit.free() {
            return None;
        }
        let tgt_class = ghidra_data::identifier(&unit.name);
        if tgt_class.is_empty() {
            return None;
        }
        helper_excludes.insert(ex_class.as_str());
        if ex_class != &tgt_class {
            replacements.insert(ex_class.clone(), tgt_class);
        }
    }

    // Deduplicate local file-scope helper structs/classes/enums and `static` helper functions
    // defined inside `exemplar.cpp_code` so same-TU clones never hit C2011/C2084 redefinitions.
    for helper in collect_local_helper_defs(&exemplar.cpp_code, &helper_excludes) {
        if !replacements.contains_key(&helper) {
            replacements.insert(helper.clone(), format!("{helper}_c{new_hex}"));
        }
    }

    let instantiated = replace_words_simultaneously(&exemplar.cpp_code, &replacements);
    // Law 6 gate: never emit raw `this + offset` casts in class units.
    if !model_reply::raw_offsets(unit, &instantiated).is_empty() {
        return None;
    }

    let (decls, body) = split_leading_decls(&instantiated);
    if body.is_empty() {
        return None;
    }
    Some(GeneratedFn {
        pattern: "clone-t1",
        decls,
        types: String::new(),
        body,
    })
}

struct T2Diffs {
    imm_diffs: HashMap<i64, i64>,
    unchanged_imms: HashSet<i64>,
    f32_diffs: HashMap<u32, f32>,
    f64_diffs: HashMap<u64, f64>,
}

fn collect_t2_diffs(exemplar: &CloneExemplar, target_skel: &FunctionSkeleton) -> Option<T2Diffs> {
    if exemplar.skeleton.imm_slots.len() != target_skel.imm_slots.len()
        || exemplar.skeleton.const_slots.len() != target_skel.const_slots.len()
        || target_skel.imm_slots.len() > 16
        || target_skel.const_slots.len() > 8
    {
        return None;
    }

    let mut imm_diffs: HashMap<i64, i64> = HashMap::new();
    let mut unchanged_imms: HashSet<i64> = HashSet::new();
    for (&ex_imm, &tgt_imm) in exemplar
        .skeleton
        .imm_slots
        .iter()
        .zip(target_skel.imm_slots.iter())
    {
        if ex_imm == tgt_imm {
            unchanged_imms.insert(ex_imm);
            continue;
        }
        if let Some(&prev) = imm_diffs.get(&ex_imm) {
            if prev != tgt_imm {
                return None;
            }
        } else {
            imm_diffs.insert(ex_imm, tgt_imm);
        }
    }
    if imm_diffs.keys().any(|k| unchanged_imms.contains(k)) {
        return None;
    }

    let mut f32_diffs: HashMap<u32, f32> = HashMap::new();
    let mut f64_diffs: HashMap<u64, f64> = HashMap::new();
    let mut unchanged_f32: HashSet<u32> = HashSet::new();
    let mut unchanged_f64: HashSet<u64> = HashSet::new();
    for (ex_raw, tgt_raw) in exemplar
        .skeleton
        .const_slots
        .iter()
        .zip(target_skel.const_slots.iter())
    {
        if ex_raw.len() != tgt_raw.len() {
            return None;
        }
        match ex_raw.len() {
            4 => {
                let ex_bits = u32::from_le_bytes(ex_raw.as_slice().try_into().ok()?);
                let tgt_val = f32::from_le_bytes(tgt_raw.as_slice().try_into().ok()?);
                if ex_bits == tgt_val.to_bits() {
                    unchanged_f32.insert(ex_bits);
                } else if let Some(&prev) = f32_diffs.get(&ex_bits) {
                    if prev.to_bits() != tgt_val.to_bits() {
                        return None;
                    }
                } else {
                    f32_diffs.insert(ex_bits, tgt_val);
                }
            }
            8 => {
                let ex_bits = u64::from_le_bytes(ex_raw.as_slice().try_into().ok()?);
                let tgt_val = f64::from_le_bytes(tgt_raw.as_slice().try_into().ok()?);
                if ex_bits == tgt_val.to_bits() {
                    unchanged_f64.insert(ex_bits);
                } else if let Some(&prev) = f64_diffs.get(&ex_bits) {
                    if prev.to_bits() != tgt_val.to_bits() {
                        return None;
                    }
                } else {
                    f64_diffs.insert(ex_bits, tgt_val);
                }
            }
            _ => return None,
        }
    }
    if f32_diffs.keys().any(|k| unchanged_f32.contains(k))
        || f64_diffs.keys().any(|k| unchanged_f64.contains(k))
        || (imm_diffs.is_empty() && f32_diffs.is_empty() && f64_diffs.is_empty())
    {
        return None;
    }
    Some(T2Diffs {
        imm_diffs,
        unchanged_imms,
        f32_diffs,
        f64_diffs,
    })
}

fn collect_disp_diffs(
    exemplar: &CloneExemplar,
    target_skel: &FunctionSkeleton,
) -> Option<(HashMap<i64, i64>, HashSet<i64>)> {
    if exemplar.skeleton.disp_slots.len() != target_skel.disp_slots.len()
        || target_skel.disp_slots.is_empty()
    {
        return None;
    }
    let mut disp_diffs: HashMap<i64, i64> = HashMap::new();
    let mut unchanged_disps: HashSet<i64> = HashSet::new();
    for (&ex_d, &tgt_d) in exemplar
        .skeleton
        .disp_slots
        .iter()
        .zip(target_skel.disp_slots.iter())
    {
        if ex_d < 4 || tgt_d < 4 {
            return None;
        }
        if ex_d == tgt_d {
            unchanged_disps.insert(ex_d);
            continue;
        }
        if let Some(&prev) = disp_diffs.get(&ex_d) {
            if prev != tgt_d {
                return None;
            }
        } else {
            disp_diffs.insert(ex_d, tgt_d);
        }
    }
    if disp_diffs.is_empty()
        || disp_diffs.len() > 8
        || disp_diffs.keys().any(|k| unchanged_disps.contains(k))
    {
        return None;
    }
    Some((disp_diffs, unchanged_disps))
}

/// Attempts to instantiate one target function from a constant-varying skeleton-matched
/// [`CloneExemplar`] whose assembly differs only in `FUN_`/`DAT_`/`PTR_` slots plus
/// distinctive integer immediates or `.rdata` scalar floats.
pub(super) fn instantiate_t2_clone(
    unit: &recipe::UnitFile,
    target_addr: u64,
    target_skel: &FunctionSkeleton,
    exemplar: &CloneExemplar,
) -> Option<GeneratedFn> {
    if exemplar.address == target_addr
        || exemplar.skeleton.fn_slots.len() != target_skel.fn_slots.len()
        || exemplar.skeleton.dat_slots.len() != target_skel.dat_slots.len()
    {
        return None;
    }
    let diffs = collect_t2_diffs(exemplar, target_skel)?;
    // Reuse exact-clone symbol & class substitution first, then substitute differing literals.
    let mut base = instantiate_clone(unit, target_addr, target_skel, exemplar)?;
    let body = replace_t2_literals_checked(
        &base.body,
        &diffs.imm_diffs,
        &diffs.f32_diffs,
        &diffs.f64_diffs,
    )?;
    if !model_reply::raw_offsets(unit, &body).is_empty() {
        return None;
    }
    base.pattern = "clone-t2";
    base.body = body;
    Some(base)
}

/// Attempts to instantiate one target function from a T3 offset-shifted [`CloneExemplar`]
/// whose assembly differs only in `FUN_`/`DAT_`/`PTR_` slots plus non-stack memory displacements
/// (works for both free helpers and class units, gated by Law 6 `raw_offsets`).
pub(super) fn instantiate_t3_clone(
    unit: &recipe::UnitFile,
    target_addr: u64,
    target_skel: &FunctionSkeleton,
    exemplar: &CloneExemplar,
) -> Option<GeneratedFn> {
    if exemplar.address == target_addr
        || exemplar.skeleton.fn_slots.len() != target_skel.fn_slots.len()
        || exemplar.skeleton.dat_slots.len() != target_skel.dat_slots.len()
    {
        return None;
    }
    let (disp_diffs, _) = collect_disp_diffs(exemplar, target_skel)?;
    let mut base = instantiate_clone(unit, target_addr, target_skel, exemplar)?;
    let empty_f32 = HashMap::new();
    let empty_f64 = HashMap::new();
    let body = replace_t2_literals_checked(&base.body, &disp_diffs, &empty_f32, &empty_f64)?;
    if !model_reply::raw_offsets(unit, &body).is_empty() {
        return None;
    }
    base.pattern = "clone-t3";
    base.body = body;
    Some(base)
}

/// Attempts to instantiate one target function from a combined T2+T3 [`CloneExemplar`] differing
/// in BOTH constants (`imm`/`float`) AND non-stack memory displacements with strict bijection
/// checks (no key overlap or collision with unchanged constants/displacements) and Law 6 gating.
pub(super) fn instantiate_t23_clone(
    unit: &recipe::UnitFile,
    target_addr: u64,
    target_skel: &FunctionSkeleton,
    exemplar: &CloneExemplar,
) -> Option<GeneratedFn> {
    if exemplar.address == target_addr
        || exemplar.skeleton.fn_slots.len() != target_skel.fn_slots.len()
        || exemplar.skeleton.dat_slots.len() != target_skel.dat_slots.len()
    {
        return None;
    }
    let t2 = collect_t2_diffs(exemplar, target_skel)?;
    let (disp_diffs, unchanged_disps) = collect_disp_diffs(exemplar, target_skel)?;
    let mut combined_ints = t2.imm_diffs;
    for (k, v) in disp_diffs {
        if t2.unchanged_imms.contains(&k) {
            return None;
        }
        if let Some(&prev) = combined_ints.get(&k) {
            if prev != v {
                return None;
            }
        } else {
            combined_ints.insert(k, v);
        }
    }
    if combined_ints.len() > 16 || combined_ints.keys().any(|k| unchanged_disps.contains(k)) {
        return None;
    }
    let mut base = instantiate_clone(unit, target_addr, target_skel, exemplar)?;
    let body =
        replace_t2_literals_checked(&base.body, &combined_ints, &t2.f32_diffs, &t2.f64_diffs)?;
    if !model_reply::raw_offsets(unit, &body).is_empty() {
        return None;
    }
    base.pattern = "clone-t23";
    base.body = body;
    Some(base)
}
