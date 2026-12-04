//! Parses and validates per-subobject vtable slot tables for class header synthesis.

use std::collections::BTreeMap;

/// Validated vtable layout for one polymorphic base sub-object at `this_offset`.
#[derive(Debug, Clone)]
pub struct VtableSpec {
    pub this_offset: u64,
    pub slots: BTreeMap<u64, (u64, String)>,
}

/// Raw `(vftable_rva, this_offset) -> [(slot, va, fn_name)]` group from Ghidra vtable metadata.
pub type RawVtableGroup = ((String, String), Vec<(u64, u64, String)>);

pub(super) fn parse_this_offset(text: &str) -> Option<u64> {
    let trimmed = text.trim();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        u64::from_str_radix(hex, 16).ok()
    } else {
        trimmed.parse::<u64>().ok()
    }
}

/// Parses raw Ghidra vtable groups into sorted, deduplicated [`VtableSpec`]s, returning `None` if invalid.
pub fn parse_vtable_specs(groups: &[RawVtableGroup]) -> Option<Vec<VtableSpec>> {
    let mut by_offset: BTreeMap<u64, BTreeMap<u64, (u64, String)>> = BTreeMap::new();
    for ((_, offset_str), entries) in groups {
        let off = parse_this_offset(offset_str)?;
        if off % 8 != 0 {
            return None;
        }
        let mut slots = BTreeMap::new();
        for (slot, va, name) in entries {
            slots.insert(*slot, (*va, name.clone()));
        }
        let replace = by_offset
            .get(&off)
            .is_none_or(|existing| slots.len() > existing.len());
        if replace {
            by_offset.insert(off, slots);
        }
    }
    let specs: Vec<VtableSpec> = by_offset
        .into_iter()
        .map(|(this_offset, slots)| VtableSpec { this_offset, slots })
        .collect();
    if let Some(first) = specs.first()
        && first.this_offset != 0
    {
        return None;
    }
    for pair in specs.windows(2) {
        if pair[1].this_offset < pair[0].this_offset + 8 {
            return None;
        }
    }
    Some(specs)
}
