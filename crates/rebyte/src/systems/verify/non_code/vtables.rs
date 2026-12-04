//! Vftable layout, slot-target, and RTTI Complete Object Locator verification for compiled COFFs.

use std::collections::HashMap;
use std::path::Path;

use super::{CategoryCounts, FindingSeverity, NonCodeCategory, NonCodeFinding};
use crate::engines::binary::object_file::{CODE, ObjectFile, address_of_name};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::ghidra_data::vtable_index::cached_ghidra_vtables_for_class;
use rebyte_storage::GhidraVtable;

/// `IMAGE_REL_AMD64_ADDR64`: 64-bit absolute virtual-address relocation used in x64 vftables.
const REL_AMD64_ADDR64: u16 = 1;
/// x64 MSVC `RTTICompleteObjectLocator.signature == COL_SIG_REV1`.
const X64_RTTI_COL_SIG: u32 = 1;

/// Parsed representation of one compiled `??_7...` vftable symbol inside a COFF object.
struct CompiledVftable<'a> {
    symbol_name: &'a str,
    class_name: String,
    is_primary_mangled: bool,
    slot_count: usize,
    /// Map of `slot_index -> (target_symbol_name, raw_addend_i64)`.
    relocated_slots: HashMap<usize, (&'a str, i64)>,
    raw_bytes: &'a [u8],
    has_rtti_col: bool,
}

/// Checks all compiled `??_7...` vftables in `coff` against `analysis.db` (`export_db`) and `orig`.
pub fn check_vtables(
    unit_name: &str,
    coff: &ObjectFile,
    orig: &OrigImage,
    export_db: &Path,
    undecorated: &HashMap<String, String>,
) -> Result<(CategoryCounts, Vec<NonCodeFinding>), crate::Error> {
    let db_exists = export_db.is_file()
        && std::fs::metadata(export_db)
            .map(|m| m.len() > 0)
            .unwrap_or(false);
    check_vtables_with_lookup(unit_name, coff, orig, undecorated, &mut |class| {
        if !db_exists {
            return Ok(Vec::new());
        }
        Ok(cached_ghidra_vtables_for_class(export_db, class)?
            .as_ref()
            .clone())
    })
}

/// Pure testable entry point checking compiled `??_7...` vftables using an injected vtable lookup.
pub fn check_vtables_with_lookup(
    unit_name: &str,
    coff: &ObjectFile,
    orig: &OrigImage,
    undecorated: &HashMap<String, String>,
    lookup: &mut dyn FnMut(&str) -> Result<Vec<GhidraVtable>, crate::Error>,
) -> Result<(CategoryCounts, Vec<NonCodeFinding>), crate::Error> {
    let compiled = extract_compiled_vftables(coff, undecorated);
    let mut counts = CategoryCounts::default();
    let mut findings = Vec::new();
    let mut cache: HashMap<String, Vec<GhidraVtable>> = HashMap::new();

    for vt in compiled {
        if vt.class_name.is_empty() {
            continue;
        }
        let candidates = if let Some(cached) = cache.get(&vt.class_name) {
            cached
        } else {
            let loaded = lookup(&vt.class_name)?;
            cache.insert(vt.class_name.clone(), loaded);
            cache.get(&vt.class_name).expect("inserted vtables")
        };
        let Some(expected) = select_matching_vtable(&vt, candidates) else {
            continue;
        };
        counts.checked += 1;
        let before = findings.len();
        verify_single_vtable(unit_name, &vt, expected, orig, &mut findings);
        let new_errors = findings[before..]
            .iter()
            .filter(|f| f.severity == FindingSeverity::Error)
            .count();
        let new_warnings = findings[before..]
            .iter()
            .filter(|f| f.severity == FindingSeverity::Warning)
            .count();
        counts.warnings += new_warnings;
        if new_errors == 0 {
            counts.matched += 1;
        } else {
            counts.mismatches += 1;
        }
    }
    Ok((counts, findings))
}

fn verify_single_vtable(
    unit_name: &str,
    compiled: &CompiledVftable<'_>,
    expected: &GhidraVtable,
    orig: &OrigImage,
    findings: &mut Vec<NonCodeFinding>,
) {
    let expected_slots_by_idx: HashMap<usize, &rebyte_storage::GhidraVtableSlot> = expected
        .slots
        .iter()
        .map(|s| (s.slot as usize, s))
        .collect();
    let expected_count = expected
        .slots
        .iter()
        .map(|s| s.slot as usize + 1)
        .max()
        .unwrap_or(0);

    if expected_count > 0 && compiled.slot_count != expected_count {
        findings.push(NonCodeFinding {
            unit: unit_name.to_string(),
            category: NonCodeCategory::Vtable,
            severity: FindingSeverity::Error,
            symbol: compiled.symbol_name.to_string(),
            address: Some(expected.vftable_va),
            detail: format!(
                "vtable `{}` slot count mismatch: compiled {} slot(s), orig has {} slot(s)",
                compiled.class_name, compiled.slot_count, expected_count
            ),
        });
    }

    let check_count = compiled.slot_count.min(expected_count);
    for slot in 0..check_count {
        let orig_slot_va = orig_pointer_at(orig, expected.vftable_va + (slot as u64) * 8);
        let ghidra_slot = expected_slots_by_idx.get(&slot).copied();
        let Some(expected_va) = orig_slot_va.or_else(|| ghidra_slot.map(|s| s.function_va)) else {
            continue;
        };
        if let Some(&(target_name, addend)) = compiled.relocated_slots.get(&slot) {
            if let Some(target_va) = address_of_name(target_name) {
                let effective = target_va.wrapping_add(addend as u64);
                if effective != expected_va {
                    findings.push(NonCodeFinding {
                        unit: unit_name.to_string(),
                        category: NonCodeCategory::Vtable,
                        severity: FindingSeverity::Error,
                        symbol: compiled.symbol_name.to_string(),
                        address: Some(expected.vftable_va + (slot as u64) * 8),
                        detail: format!(
                            "vtable `{}` slot {slot} target mismatch: compiled {effective:#x} ({target_name}), orig {expected_va:#x}",
                            compiled.class_name
                        ),
                    });
                }
            } else if is_purecall_symbol(target_name) {
                let orig_is_purecall = ghidra_slot
                    .is_some_and(|s| s.function.to_ascii_lowercase().contains("purecall"));
                if !orig_is_purecall {
                    findings.push(NonCodeFinding {
                        unit: unit_name.to_string(),
                        category: NonCodeCategory::Vtable,
                        severity: FindingSeverity::Error,
                        symbol: compiled.symbol_name.to_string(),
                        address: Some(expected.vftable_va + (slot as u64) * 8),
                        detail: format!(
                            "vtable `{}` slot {slot} mismatch: compiled `{target_name}`, orig {expected_va:#x}",
                            compiled.class_name
                        ),
                    });
                }
            }
            // Placeholder virtual methods (e.g. `vpad_*` / `v0_*` without `FUN_14...`) are
            // allowed so partial class headers remain verifiable while slot counts and resolved
            // overrides are strictly checked.
        } else {
            let off = slot * 8;
            let raw_val = compiled
                .raw_bytes
                .get(off..off + 8)
                .and_then(|b| b.try_into().ok())
                .map(u64::from_le_bytes)
                .unwrap_or(0);
            if raw_val != expected_va {
                findings.push(NonCodeFinding {
                    unit: unit_name.to_string(),
                    category: NonCodeCategory::Vtable,
                    severity: FindingSeverity::Error,
                    symbol: compiled.symbol_name.to_string(),
                    address: Some(expected.vftable_va + (slot as u64) * 8),
                    detail: format!(
                        "vtable `{}` slot {slot} unrelocated value mismatch: compiled {raw_val:#x}, orig {expected_va:#x}",
                        compiled.class_name
                    ),
                });
            }
        }
    }

    if orig_has_rtti_col(orig, expected.vftable_va) && !compiled.has_rtti_col {
        findings.push(NonCodeFinding {
            unit: unit_name.to_string(),
            category: NonCodeCategory::Vtable,
            severity: FindingSeverity::Error,
            symbol: compiled.symbol_name.to_string(),
            address: Some(expected.vftable_va),
            detail: format!(
                "vtable `{}` is missing an RTTI Complete Object Locator (`??_R4`) slot before `??_7`",
                compiled.class_name
            ),
        });
    }
}

fn extract_compiled_vftables<'a>(
    coff: &'a ObjectFile,
    undecorated: &HashMap<String, String>,
) -> Vec<CompiledVftable<'a>> {
    let mut defined_offsets_by_sec: HashMap<usize, Vec<u32>> = HashMap::new();
    for sym in coff.symbols.iter().flatten() {
        if sym.section > 0 && matches!(sym.storage, 2 | 3) {
            defined_offsets_by_sec
                .entry((sym.section - 1) as usize)
                .or_default()
                .push(sym.value);
        }
    }
    for offsets in defined_offsets_by_sec.values_mut() {
        offsets.sort_unstable();
        offsets.dedup();
    }

    let mut out = Vec::new();
    for sym in coff.symbols.iter().flatten() {
        if sym.section <= 0
            || !matches!(sym.storage, 2 | 3)
            || !sym.name.starts_with("??_7")
            || !sym.name.contains("@@6B")
        {
            continue;
        }
        let sec_idx = (sym.section - 1) as usize;
        let Some(section) = coff.sections.get(sec_idx) else {
            continue;
        };
        if (section.flags & CODE) != 0 {
            continue;
        }
        let start = sym.value as usize;
        let end = defined_offsets_by_sec
            .get(&sec_idx)
            .and_then(|offs| offs.iter().copied().find(|&o| (o as usize) > start))
            .map(|o| o as usize)
            .unwrap_or(section.data.len())
            .min(section.data.len());
        if end < start {
            continue;
        }
        let span = end - start;
        let slot_count = span / 8;
        let raw_bytes = &section.data[start..start + slot_count * 8];
        let mut relocated_slots = HashMap::new();
        let mut has_rtti_col = false;
        for reloc in &section.relocs {
            if reloc.kind != REL_AMD64_ADDR64 {
                continue;
            }
            let Some(target) = coff
                .symbols
                .get(reloc.symbol as usize)
                .and_then(Option::as_ref)
            else {
                continue;
            };
            let off = reloc.offset as usize;
            if start >= 8 && off == start - 8 && target.name.starts_with("??_R4") {
                has_rtti_col = true;
                continue;
            }
            if off >= start && off + 8 <= start + slot_count * 8 && (off - start).is_multiple_of(8)
            {
                let addend = section
                    .data
                    .get(off..off + 8)
                    .and_then(|b| b.try_into().ok())
                    .map(i64::from_le_bytes)
                    .unwrap_or(0);
                relocated_slots.insert((off - start) / 8, (target.name.as_str(), addend));
            }
        }
        let class_name = extract_vftable_class_name(&sym.name, undecorated);
        out.push(CompiledVftable {
            symbol_name: &sym.name,
            class_name,
            is_primary_mangled: sym.name.ends_with("@@6B@"),
            slot_count,
            relocated_slots,
            raw_bytes,
            has_rtti_col,
        });
    }
    out
}

fn select_matching_vtable<'a>(
    compiled: &CompiledVftable<'_>,
    candidates: &'a [GhidraVtable],
) -> Option<&'a GhidraVtable> {
    if candidates.is_empty() {
        return None;
    }
    if candidates.len() == 1 {
        return Some(&candidates[0]);
    }
    let resolved: HashMap<u64, u64> = compiled
        .relocated_slots
        .iter()
        .filter_map(|(&slot, &(name, addend))| {
            let va = address_of_name(name)?.wrapping_add(addend as u64);
            Some((slot as u64, va))
        })
        .collect();
    candidates.iter().max_by_key(|cand| {
        let slot_hits = cand
            .slots
            .iter()
            .filter(|s| resolved.get(&s.slot) == Some(&s.function_va))
            .count();
        let primary_bonus = usize::from(compiled.is_primary_mangled && cand.this_offset == 0);
        let count_match = usize::from(
            cand.slots
                .iter()
                .map(|s| s.slot as usize + 1)
                .max()
                .unwrap_or(0)
                == compiled.slot_count,
        );
        (slot_hits, count_match, primary_bonus)
    })
}

/// Extracts the C++ class name of a `??_7...@@6B...` symbol from its demangled declaration,
/// falling back to parsing non-template MSVC mangling directly.
pub(super) fn extract_vftable_class_name(
    mangled: &str,
    undecorated: &HashMap<String, String>,
) -> String {
    if let Some(decl) = undecorated.get(mangled)
        && let Some(at) = decl.find("::`vftable'")
    {
        let raw: String = decl[..at]
            .chars()
            .rev()
            .take_while(|c| {
                c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '<' | '>' | ',' | ' ')
            })
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        let cleaned = raw.replace("const ", "").trim().to_string();
        if !cleaned.is_empty() {
            return cleaned;
        }
    }
    let Some(rest) = mangled.strip_prefix("??_7") else {
        return String::new();
    };
    let Some(end) = rest.find("@@6B") else {
        return String::new();
    };
    let encoded = &rest[..end];
    if encoded.starts_with("?$") {
        return String::new();
    }
    let mut segments: Vec<String> = encoded
        .split('@')
        .filter(|s| !s.is_empty())
        .map(|seg| {
            if let Some(hex) = seg.strip_prefix("?A0x") {
                format!("_anon_{}", hex.to_ascii_uppercase())
            } else {
                seg.to_string()
            }
        })
        .collect();
    segments.reverse();
    segments.join("::")
}

fn is_purecall_symbol(name: &str) -> bool {
    name == "_purecall" || name == "__purecall"
}

fn orig_pointer_at(orig: &OrigImage, va: u64) -> Option<u64> {
    let slice = orig.slice_at(va, 8)?;
    Some(u64::from_le_bytes(slice.try_into().ok()?))
}

fn orig_has_rtti_col(orig: &OrigImage, vftable_va: u64) -> bool {
    if vftable_va < 8 {
        return false;
    }
    let Some(col_va) = orig_pointer_at(orig, vftable_va - 8) else {
        return false;
    };
    let Some(sec) = orig.section_of(col_va) else {
        return false;
    };
    if sec.writable {
        return false;
    }
    let Some(sig_bytes) = orig.slice_at(col_va, 4) else {
        return false;
    };
    u32::from_le_bytes([sig_bytes[0], sig_bytes[1], sig_bytes[2], sig_bytes[3]]) == X64_RTTI_COL_SIG
}
