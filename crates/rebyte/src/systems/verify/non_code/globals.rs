//! Initialized `DAT_14...` / `PTR_14...` global and `.rdata` constant verification against `OrigImage`.

use std::collections::HashMap;

use super::{CategoryCounts, FindingSeverity, NonCodeCategory, NonCodeFinding};
use crate::engines::binary::object_file::{CODE, ObjectFile, Reloc, address_of_name};
use crate::engines::binary::orig_image::OrigImage;

/// COFF section characteristic marking uninitialized `.bss` data.
const IMAGE_SCN_CNT_UNINITIALIZED_DATA: u32 = 0x0000_0080;
/// COFF section characteristic marking writable data sections.
const IMAGE_SCN_MEM_WRITE: u32 = 0x8000_0000;

/// AMD64 COFF relocation types carrying pointer/RVA slots in initialized data.
const REL_AMD64_ADDR64: u16 = 1;
const REL_AMD64_ADDR32: u16 = 2;
const REL_AMD64_ADDR32NB: u16 = 3;

/// Extracts the virtual address from a `DAT_14xxxxxxx` or `PTR_14xxxxxxx` symbol name.
pub fn data_symbol_address(name: &str) -> Option<u64> {
    if name.starts_with("??_7") || name.starts_with("??_R") {
        return None;
    }
    let bytes = name.as_bytes();
    for at in 0..bytes.len().saturating_sub(12) {
        let tag = &bytes[at..at + 4];
        if tag != b"DAT_" && tag != b"PTR_" {
            continue;
        }
        let digits = &bytes[at + 4..at + 13];
        if digits.len() == 9
            && digits.starts_with(b"14")
            && digits.iter().all(u8::is_ascii_hexdigit)
        {
            return u64::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok();
        }
    }
    None
}

/// Checks initialized `DAT_14...`/`PTR_14...` definitions and `.rdata` constants (`??_C@`,
/// `__real@`, `__xmm@`) in `coff` against `orig`.
pub fn check_globals_and_rdata(
    unit_name: &str,
    coff: &ObjectFile,
    orig: &OrigImage,
) -> (CategoryCounts, Vec<NonCodeFinding>) {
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

    let mut counts = CategoryCounts::default();
    let mut findings = Vec::new();

    for sym in coff.symbols.iter().flatten() {
        if sym.section <= 0 || !matches!(sym.storage, 2 | 3) {
            continue;
        }
        let sec_idx = (sym.section - 1) as usize;
        let Some(section) = coff.sections.get(sec_idx) else {
            continue;
        };
        if (section.flags & CODE) != 0
            || (section.flags & IMAGE_SCN_CNT_UNINITIALIZED_DATA) != 0
            || section.data.is_empty()
        {
            continue;
        }
        let start = sym.value as usize;
        let end = defined_offsets_by_sec
            .get(&sec_idx)
            .and_then(|offs| offs.iter().copied().find(|&o| (o as usize) > start))
            .map(|o| o as usize)
            .unwrap_or(section.data.len())
            .min(section.data.len());
        if end <= start {
            continue;
        }

        if let Some(va) = data_symbol_address(&sym.name) {
            counts.checked += 1;
            let before = findings.len();
            verify_addressed_global(
                unit_name,
                coff,
                orig,
                &sym.name,
                va,
                &section.data,
                &section.relocs,
                start,
                end,
                &mut findings,
            );
            if findings.len() == before {
                counts.matched += 1;
            } else {
                counts.mismatches += 1;
            }
            continue;
        }

        let is_readonly = (section.flags & IMAGE_SCN_MEM_WRITE) == 0;
        if is_readonly
            && section.relocs.is_empty()
            && let Some(const_len) = rdata_constant_len(&sym.name, end - start)
        {
            let blob = &section.data[start..start + const_len];
            counts.checked += 1;
            if orig.find_readonly(blob).is_some() {
                counts.matched += 1;
            } else {
                counts.mismatches += 1;
                findings.push(NonCodeFinding {
                    unit: unit_name.to_string(),
                    category: NonCodeCategory::Globals,
                    severity: FindingSeverity::Error,
                    symbol: sym.name.clone(),
                    address: None,
                    detail: format!(
                        "read-only `.rdata` constant `{}` ({const_len} B) not found in orig read-only sections",
                        sym.name
                    ),
                });
            }
        }
    }

    (counts, findings)
}

#[allow(clippy::too_many_arguments)]
fn verify_addressed_global(
    unit_name: &str,
    coff: &ObjectFile,
    orig: &OrigImage,
    symbol_name: &str,
    va: u64,
    section_data: &[u8],
    relocs: &[Reloc],
    start: usize,
    end: usize,
    findings: &mut Vec<NonCodeFinding>,
) {
    let len = end - start;
    if orig.section_of(va).is_none() {
        findings.push(NonCodeFinding {
            unit: unit_name.to_string(),
            category: NonCodeCategory::Globals,
            severity: FindingSeverity::Error,
            symbol: symbol_name.to_string(),
            address: Some(va),
            detail: format!("global `{symbol_name}` address {va:#x} is not mapped in orig image"),
        });
        return;
    }

    let mut covered = vec![false; len];
    for reloc in relocs {
        let off = reloc.offset as usize;
        let width = match reloc.kind {
            REL_AMD64_ADDR64 => 8usize,
            REL_AMD64_ADDR32 | REL_AMD64_ADDR32NB => 4usize,
            _ => continue,
        };
        if off < start || off + width > end {
            continue;
        }
        let rel_off = off - start;
        for byte in &mut covered[rel_off..rel_off + width] {
            *byte = true;
        }
        let Some(target) = coff
            .symbols
            .get(reloc.symbol as usize)
            .and_then(Option::as_ref)
        else {
            continue;
        };
        let Some(target_va) = address_of_name(&target.name) else {
            // Relocatable pointer to an internal or non-addressed symbol: skip raw-byte diff.
            continue;
        };
        let slot_va = va + rel_off as u64;
        match reloc.kind {
            REL_AMD64_ADDR64 => {
                let addend =
                    i64::from_le_bytes(section_data[off..off + 8].try_into().unwrap_or([0; 8]));
                let expected = target_va.wrapping_add(addend as u64);
                let orig_bytes = orig.read(slot_va, 8);
                let actual = u64::from_le_bytes(orig_bytes.try_into().unwrap_or([0; 8]));
                if actual != expected {
                    findings.push(NonCodeFinding {
                        unit: unit_name.to_string(),
                        category: NonCodeCategory::Globals,
                        severity: FindingSeverity::Error,
                        symbol: symbol_name.to_string(),
                        address: Some(slot_va),
                        detail: format!(
                            "global `{symbol_name}`+{rel_off:#x} relocated pointer mismatch: compiled {expected:#x} ({}), orig {actual:#x}",
                            target.name
                        ),
                    });
                }
            }
            REL_AMD64_ADDR32NB => {
                let addend =
                    i32::from_le_bytes(section_data[off..off + 4].try_into().unwrap_or([0; 4]))
                        as i64;
                let expected =
                    (target_va.wrapping_sub(orig.image_base()) as i64).wrapping_add(addend) as u32;
                let orig_bytes = orig.read(slot_va, 4);
                let actual = u32::from_le_bytes(orig_bytes.try_into().unwrap_or([0; 4]));
                if actual != expected {
                    findings.push(NonCodeFinding {
                        unit: unit_name.to_string(),
                        category: NonCodeCategory::Globals,
                        severity: FindingSeverity::Error,
                        symbol: symbol_name.to_string(),
                        address: Some(slot_va),
                        detail: format!(
                            "global `{symbol_name}`+{rel_off:#x} relocated RVA mismatch: compiled {expected:#x} ({}), orig {actual:#x}",
                            target.name
                        ),
                    });
                }
            }
            REL_AMD64_ADDR32 => {
                let addend =
                    i32::from_le_bytes(section_data[off..off + 4].try_into().unwrap_or([0; 4]))
                        as i64;
                let expected = (target_va as i64).wrapping_add(addend) as u32;
                let orig_bytes = orig.read(slot_va, 4);
                let actual = u32::from_le_bytes(orig_bytes.try_into().unwrap_or([0; 4]));
                if actual != expected {
                    findings.push(NonCodeFinding {
                        unit: unit_name.to_string(),
                        category: NonCodeCategory::Globals,
                        severity: FindingSeverity::Error,
                        symbol: symbol_name.to_string(),
                        address: Some(slot_va),
                        detail: format!(
                            "global `{symbol_name}`+{rel_off:#x} relocated 32-bit pointer mismatch: compiled {expected:#x} ({}), orig {actual:#x}",
                            target.name
                        ),
                    });
                }
            }
            _ => {}
        }
    }

    let orig_bytes = orig.read(va, len);
    let mut diff_count = 0usize;
    let mut first_diff: Option<(usize, u8, u8)> = None;
    for i in 0..len {
        if covered[i] {
            continue;
        }
        let ours = section_data[start + i];
        let game = orig_bytes[i];
        if ours != game {
            diff_count += 1;
            if first_diff.is_none() {
                first_diff = Some((i, ours, game));
            }
        }
    }
    if let Some((off, ours, game)) = first_diff {
        findings.push(NonCodeFinding {
            unit: unit_name.to_string(),
            category: NonCodeCategory::Globals,
            severity: FindingSeverity::Error,
            symbol: symbol_name.to_string(),
            address: Some(va + off as u64),
            detail: format!(
                "global `{symbol_name}` byte mismatch ({diff_count} of {len} non-relocated bytes differ; first at +{off:#x}: compiled {ours:#04x}, orig {game:#04x})"
            ),
        });
    }
}

fn rdata_constant_len(name: &str, available: usize) -> Option<usize> {
    if available == 0 {
        return None;
    }
    if let Some(hex) = name.strip_prefix("__real@") {
        let wanted = match hex.len() {
            8 => 4,
            16 => 8,
            _ => available,
        };
        return (available >= wanted).then_some(wanted);
    }
    if name.starts_with("__xmm@") {
        return (available >= 16).then_some(16);
    }
    if name.starts_with("??_C@") {
        return Some(available);
    }
    None
}
