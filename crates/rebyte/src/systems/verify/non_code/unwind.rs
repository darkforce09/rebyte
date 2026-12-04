//! PE64/COFF `.pdata` and `.xdata` unwind metadata cross-check against `OrigImage`.

use std::collections::HashMap;

use super::{CategoryCounts, FindingSeverity, NonCodeCategory, NonCodeFinding};
use crate::engines::binary::disasm;
use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::orig_image::OrigImage;

/// `UNW_FLAG_EHANDLER`: exception handler present in `UNWIND_INFO`.
pub const UNW_FLAG_EHANDLER: u8 = 0x1;
/// `UNW_FLAG_UHANDLER`: termination/unwind handler present in `UNWIND_INFO`.
pub const UNW_FLAG_UHANDLER: u8 = 0x2;

/// `IMAGE_REL_AMD64_ADDR32NB`: 32-bit image-relative RVA used in COFF `.pdata` entries.
const REL_AMD64_ADDR32NB: u16 = 3;
/// Maximum sane static frame stack allocation (1 MiB) before flagging a stack-blowup error.
const MAX_SANE_STACK_ALLOC: u32 = 0x10_0000;

/// Parsed summary of a PE64/COFF `UNWIND_INFO` header and unwind-code stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnwindSummary {
    pub version: u8,
    pub flags: u8,
    pub has_ehandler: bool,
    pub has_uhandler: bool,
    pub size_of_prolog: u8,
    pub count_of_codes: u8,
    pub frame_register: u8,
    pub stack_alloc_bytes: u32,
}

/// Parses an x64 `UNWIND_INFO` record, returning `None` if truncated or malformed.
pub fn parse_unwind_info(bytes: &[u8]) -> Option<UnwindSummary> {
    if bytes.len() < 4 {
        return None;
    }
    let version = bytes[0] & 0x07;
    if version != 1 && version != 2 {
        return None;
    }
    let flags = bytes[0] >> 3;
    let size_of_prolog = bytes[1];
    let count_of_codes = bytes[2];
    let frame_register = bytes[3] & 0x0f;
    let codes_end = 4 + (count_of_codes as usize) * 2;
    if bytes.len() < codes_end {
        return None;
    }

    let mut stack_alloc_bytes = 0u32;
    let mut slot = 0usize;
    let total_slots = count_of_codes as usize;
    while slot < total_slots {
        let at = 4 + slot * 2;
        let op_info = bytes[at + 1];
        let op = op_info & 0x0f;
        let info = op_info >> 4;
        match op {
            0 => {
                // UWOP_PUSH_NONVOL (1 slot)
                slot += 1;
            }
            1 => {
                // UWOP_ALLOC_LARGE (2 slots if info == 0, 3 slots if info == 1)
                if info == 0 {
                    if slot + 2 > total_slots {
                        return None;
                    }
                    let raw = u16::from_le_bytes([bytes[at + 2], bytes[at + 3]]) as u32;
                    stack_alloc_bytes = stack_alloc_bytes.saturating_add(raw.saturating_mul(8));
                    slot += 2;
                } else if info == 1 {
                    if slot + 3 > total_slots {
                        return None;
                    }
                    let raw = u32::from_le_bytes([
                        bytes[at + 2],
                        bytes[at + 3],
                        bytes[at + 4],
                        bytes[at + 5],
                    ]);
                    stack_alloc_bytes = stack_alloc_bytes.saturating_add(raw);
                    slot += 3;
                } else {
                    return None;
                }
            }
            2 => {
                // UWOP_ALLOC_SMALL (1 slot): size = info * 8 + 8
                stack_alloc_bytes = stack_alloc_bytes.saturating_add(u32::from(info) * 8 + 8);
                slot += 1;
            }
            3 | 6 | 10 => {
                // UWOP_SET_FPREG / UWOP_EPILOG (v2) / UWOP_PUSH_MACHFRAME (1 slot)
                slot += 1;
            }
            4 | 8 => {
                // UWOP_SAVE_NONVOL / UWOP_SAVE_XMM128 (2 slots)
                if slot + 2 > total_slots {
                    return None;
                }
                slot += 2;
            }
            5 | 7 | 9 => {
                // UWOP_SAVE_NONVOL_FAR / UWOP_SPARE_CODE / UWOP_SAVE_XMM128_FAR (3 slots)
                if slot + 3 > total_slots {
                    return None;
                }
                slot += 3;
            }
            _ => return None,
        }
    }

    Some(UnwindSummary {
        version,
        flags,
        has_ehandler: (flags & UNW_FLAG_EHANDLER) != 0,
        has_uhandler: (flags & UNW_FLAG_UHANDLER) != 0,
        size_of_prolog,
        count_of_codes,
        frame_register,
        stack_alloc_bytes,
    })
}

/// Checks `.pdata`/`.xdata` unwind metadata for each `(address, decorated_symbol)` in `functions`
/// defined inside `coff` against `orig`'s PE64 `.pdata` entry.
pub fn check_unwind_metadata(
    unit_name: &str,
    coff: &ObjectFile,
    orig: &OrigImage,
    functions: &[(u64, String)],
) -> (CategoryCounts, Vec<NonCodeFinding>) {
    let coff_pdata = extract_coff_pdata(coff);
    let mut counts = CategoryCounts::default();
    let mut findings = Vec::new();

    for (address, decorated) in functions {
        let Some((sym_idx, sec_idx)) = coff.function(*address, decorated) else {
            continue;
        };
        let Some(sym) = coff.symbols.get(sym_idx).and_then(Option::as_ref) else {
            continue;
        };
        counts.checked += 1;
        let orig_unwind = disasm::lookup_pdata_entry(orig, *address).and_then(|entry| {
            let raw = orig.read(entry.unwind_va, 512);
            parse_unwind_info(&raw)
        });
        let before = findings.len();

        let recomp_unwind = match coff_pdata.get(&(sec_idx, sym.value)) {
            None => None,
            Some(Ok(summary)) => Some(*summary),
            Some(Err(reason)) => {
                findings.push(NonCodeFinding {
                    unit: unit_name.to_string(),
                    category: NonCodeCategory::Unwind,
                    severity: FindingSeverity::Error,
                    symbol: sym.name.clone(),
                    address: Some(*address),
                    detail: format!("malformed COFF `.pdata`/`.xdata` for {address:#x}: {reason}"),
                });
                counts.mismatches += 1;
                continue;
            }
        };

        compare_unwind_pair(
            unit_name,
            &sym.name,
            *address,
            orig_unwind,
            recomp_unwind,
            &mut findings,
        );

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

    (counts, findings)
}

fn compare_unwind_pair(
    unit_name: &str,
    symbol_name: &str,
    address: u64,
    orig: Option<UnwindSummary>,
    recomp: Option<UnwindSummary>,
    findings: &mut Vec<NonCodeFinding>,
) {
    let orig_eh = orig
        .map(|u| (u.has_ehandler, u.has_uhandler))
        .unwrap_or((false, false));
    let recomp_eh = recomp
        .map(|u| (u.has_ehandler, u.has_uhandler))
        .unwrap_or((false, false));

    if orig_eh != recomp_eh {
        let kind = match ((orig_eh.0 || orig_eh.1), (recomp_eh.0 || recomp_eh.1)) {
            (false, true) => "unintended EH handler introduced",
            (true, false) => "missing EH handler",
            _ => "EH handler flag mismatch",
        };
        findings.push(NonCodeFinding {
            unit: unit_name.to_string(),
            category: NonCodeCategory::Unwind,
            severity: FindingSeverity::Error,
            symbol: symbol_name.to_string(),
            address: Some(address),
            detail: format!(
                "{kind} for {address:#x}: compiled (EHANDLER={}, UHANDLER={}), orig (EHANDLER={}, UHANDLER={})",
                recomp_eh.0, recomp_eh.1, orig_eh.0, orig_eh.1
            ),
        });
    }

    if let Some(ru) = recomp {
        if !ru.stack_alloc_bytes.is_multiple_of(8) {
            findings.push(NonCodeFinding {
                unit: unit_name.to_string(),
                category: NonCodeCategory::Unwind,
                severity: FindingSeverity::Error,
                symbol: symbol_name.to_string(),
                address: Some(address),
                detail: format!(
                    "unaligned stack allocation in `.xdata` for {address:#x}: {} bytes",
                    ru.stack_alloc_bytes
                ),
            });
        }
        let orig_alloc = orig.map(|u| u.stack_alloc_bytes).unwrap_or(0);
        let max_allowed = if orig_alloc > 0 {
            orig_alloc.saturating_mul(4).max(4096)
        } else {
            MAX_SANE_STACK_ALLOC
        };
        if ru.stack_alloc_bytes > MAX_SANE_STACK_ALLOC || ru.stack_alloc_bytes > max_allowed {
            findings.push(NonCodeFinding {
                unit: unit_name.to_string(),
                category: NonCodeCategory::Unwind,
                severity: FindingSeverity::Error,
                symbol: symbol_name.to_string(),
                address: Some(address),
                detail: format!(
                    "excessive stack allocation in `.xdata` for {address:#x}: compiled {} bytes vs orig {} bytes",
                    ru.stack_alloc_bytes, orig_alloc
                ),
            });
        }
        if let Some(ou) = orig
            && (ou.size_of_prolog > 0 || ou.count_of_codes > 0)
            && ru.size_of_prolog == 0
            && ru.count_of_codes == 0
        {
            findings.push(NonCodeFinding {
                unit: unit_name.to_string(),
                category: NonCodeCategory::Unwind,
                severity: FindingSeverity::Error,
                symbol: symbol_name.to_string(),
                address: Some(address),
                detail: format!(
                    "empty `.xdata` prolog/codes for framed function {address:#x} (orig prolog={} B, codes={})",
                    ou.size_of_prolog, ou.count_of_codes
                ),
            });
        }
    }

    if orig.is_some() != recomp.is_some() && orig_eh == recomp_eh {
        findings.push(NonCodeFinding {
            unit: unit_name.to_string(),
            category: NonCodeCategory::Unwind,
            severity: FindingSeverity::Warning,
            symbol: symbol_name.to_string(),
            address: Some(address),
            detail: format!(
                "frame/prolog presence differs for {address:#x}: compiled has_pdata={}, orig has_pdata={}",
                recomp.is_some(),
                orig.is_some()
            ),
        });
    }
}

fn extract_coff_pdata(coff: &ObjectFile) -> HashMap<(usize, u32), Result<UnwindSummary, String>> {
    let mut map = HashMap::new();
    for section in &coff.sections {
        if section.name != ".pdata" && !section.name.starts_with(".pdata$") {
            continue;
        }
        let entries = section.data.len() / 12;
        for idx in 0..entries {
            let base = idx * 12;
            let Some((fn_sec, fn_off)) = resolve_rva_reloc(coff, section, base) else {
                continue;
            };
            let parsed = match resolve_rva_reloc(coff, section, base + 8) {
                None => Err("missing `.xdata` relocation at RUNTIME_FUNCTION+8".to_string()),
                Some((xdata_sec, xdata_off)) => coff
                    .sections
                    .get(xdata_sec)
                    .and_then(|sec| sec.data.get(xdata_off as usize..))
                    .and_then(parse_unwind_info)
                    .ok_or_else(|| {
                        format!(
                            "invalid or truncated UNWIND_INFO in section {xdata_sec} at +{xdata_off:#x}"
                        )
                    }),
            };
            map.insert((fn_sec, fn_off), parsed);
        }
    }
    map
}

fn resolve_rva_reloc(
    coff: &ObjectFile,
    section: &crate::engines::binary::object_file::Section,
    offset: usize,
) -> Option<(usize, u32)> {
    let reloc = section
        .relocs
        .iter()
        .find(|r| r.offset as usize == offset && r.kind == REL_AMD64_ADDR32NB)?;
    let sym = coff.symbols.get(reloc.symbol as usize)?.as_ref()?;
    if sym.section <= 0 {
        return None;
    }
    let addend = section
        .data
        .get(offset..offset + 4)
        .and_then(|b| b.try_into().ok())
        .map(u32::from_le_bytes)
        .unwrap_or(0);
    Some(((sym.section - 1) as usize, sym.value.wrapping_add(addend)))
}
