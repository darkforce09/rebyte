//! Byte and relocation comparison of a single library COFF function against orig code.

use std::collections::HashMap;

use super::vftable::{cached_vtables_by_va, vftable_symbol_matches_class};
use crate::engines::binary::object_file::{CODE, ObjectFile, rel32_trailing};
use crate::engines::binary::orig_image::OrigImage;

/// Result of comparing one library COFF function against the orig executable.
#[derive(Debug, Clone)]
pub struct LibraryCompare {
    pub matched: bool,
    pub non_reloc_bytes: usize,
    pub same: usize,
    pub bytes: usize,
    pub resolved_targets: Vec<(String, u64)>,
    pub notes: Vec<String>,
}

/// Trims trailing x64 alignment padding (`int3` and multi-byte `nop`) from function bytes.
pub(crate) fn trim_padding(bytes: &[u8]) -> &[u8] {
    crate::engines::binary::object_file::trim_x64_padding(bytes)
}

/// Verifies that an orig jump table at `resolved_va` matches every relative target offset in `rel_targets`.
pub(crate) fn verify_jump_table(
    image: &OrigImage,
    resolved_va: u64,
    fn_address: u64,
    rel_targets: &[u32],
) -> bool {
    let table_bytes = rel_targets.len().saturating_mul(4);
    if table_bytes == 0 || image.section_of(resolved_va).is_none() {
        return false;
    }
    let raw = image.read(resolved_va, table_bytes);
    if raw.len() != table_bytes {
        return false;
    }
    let image_base = image.image_base();
    for (idx, &rel_off) in rel_targets.iter().enumerate() {
        let rva = u32::from_le_bytes(raw[idx * 4..idx * 4 + 4].try_into().unwrap_or([0; 4]));
        let orig_target = image_base.wrapping_add(u64::from(rva));
        let expected = fn_address.wrapping_add(u64::from(rel_off));
        if orig_target != expected {
            return false;
        }
    }
    true
}

/// Returns read-only literal bytes referenced by `symbol` in `coff` when its section holds no code or relocs.
pub(crate) fn literal_bytes(coff: &ObjectFile, symbol: usize) -> Option<&[u8]> {
    let target = coff.symbols.get(symbol)?.as_ref()?;
    if target.section <= 0 {
        return None;
    }
    let section = coff.sections.get((target.section - 1) as usize)?;
    if section.flags & CODE != 0 || !section.relocs.is_empty() {
        return None;
    }
    section.data.get(target.value as usize..)
}

/// Compares one COFF function against the orig bytes at `(address, size)` with full
/// non-relocation byte equality, literal-relocation validation, and `??_7` vftable verification.
pub fn compare_library_function(
    image: &OrigImage,
    coff: &ObjectFile,
    symbol: usize,
    section: usize,
    address: u64,
    size: usize,
) -> LibraryCompare {
    let vtables = cached_vtables_by_va();
    compare_library_function_with_vtables(image, coff, symbol, section, address, size, &vtables)
}

/// Compares one COFF function against orig using an explicit `vtables_by_va` lookup map.
pub(crate) fn compare_library_function_with_vtables(
    image: &OrigImage,
    coff: &ObjectFile,
    symbol: usize,
    section: usize,
    address: u64,
    size: usize,
    vtables_by_va: &HashMap<u64, String>,
) -> LibraryCompare {
    let code = coff.code_of_any(symbol, section);
    let base = coff.symbols[symbol]
        .as_ref()
        .expect("a function slot")
        .value as usize;
    let orig_raw = image.read(address, size);
    let orig_trimmed = trim_padding(&orig_raw);
    let code_len = code.len();
    if code_len == 0 || code_len != orig_trimmed.len() {
        return LibraryCompare {
            matched: false,
            non_reloc_bytes: 0,
            same: 0,
            bytes: code_len,
            resolved_targets: Vec::new(),
            notes: vec![format!(
                "length mismatch: library {code_len} B, game {} B (raw {size} B)",
                orig_trimmed.len()
            )],
        };
    }

    let mut mask = vec![false; code_len];
    let mut notes = Vec::new();
    let mut resolved_targets = Vec::new();
    let mut wrong_relocs = 0usize;
    let jump_tables = coff.section_jump_tables(section);

    for reloc in &coff.sections[section].relocs {
        let Some(at) = (reloc.offset as usize).checked_sub(base) else {
            continue;
        };
        if at >= code_len {
            continue;
        }
        let (resolved, width) = if let Some(trailing) = rel32_trailing(reloc.kind) {
            if at + 4 > code_len {
                wrong_relocs += 1;
                notes.push(format!("+{at:#x}: rel32 extends past code end"));
                continue;
            }
            let from_orig =
                i32::from_le_bytes(orig_trimmed[at..at + 4].try_into().unwrap_or([0; 4])) as i64;
            let from_recomp =
                i32::from_le_bytes(code[at..at + 4].try_into().unwrap_or([0; 4])) as i64;
            (
                (address as i64 + at as i64 + 4 + trailing as i64 + from_orig - from_recomp) as u64,
                4usize,
            )
        } else if reloc.kind == 1 {
            if at + 8 > code_len {
                wrong_relocs += 1;
                notes.push(format!("+{at:#x}: addr64 extends past code end"));
                continue;
            }
            let from_orig =
                u64::from_le_bytes(orig_trimmed[at..at + 8].try_into().unwrap_or([0; 8]));
            let from_recomp = i64::from_le_bytes(code[at..at + 8].try_into().unwrap_or([0; 8]));
            (from_orig.wrapping_sub(from_recomp as u64), 8usize)
        } else if reloc.kind == 3 {
            if at + 4 > code_len {
                wrong_relocs += 1;
                notes.push(format!("+{at:#x}: addr32nb extends past code end"));
                continue;
            }
            let from_orig =
                u32::from_le_bytes(orig_trimmed[at..at + 4].try_into().unwrap_or([0; 4])) as i64;
            let from_recomp =
                i32::from_le_bytes(code[at..at + 4].try_into().unwrap_or([0; 4])) as i64;
            (
                (image.image_base() as i64 + from_orig - from_recomp) as u64,
                4usize,
            )
        } else {
            wrong_relocs += 1;
            notes.push(format!(
                "+{at:#x}: relocation kind {} unsupported",
                reloc.kind
            ));
            continue;
        };
        for slot in &mut mask[at..(at + width).min(code_len)] {
            *slot = true;
        }
        if let Some((_, entries)) = jump_tables.get(&(reloc.symbol as usize)) {
            let rel_targets: Vec<u32> = entries
                .iter()
                .map(|target_off| target_off.wrapping_sub(base as u32))
                .collect();
            if !verify_jump_table(image, resolved, address, &rel_targets) {
                wrong_relocs += 1;
                notes.push(format!(
                    "+{at:#x}: jump table at {resolved:#x} differs from game"
                ));
            }
        } else if let Some(lit) = literal_bytes(coff, reloc.symbol as usize) {
            if image.section_of(resolved).is_none() || image.read(resolved, lit.len()) != lit {
                wrong_relocs += 1;
                notes.push(format!(
                    "+{at:#x}: literal differs from game at {resolved:#x}"
                ));
            }
        } else if let Some(sym) = coff
            .symbols
            .get(reloc.symbol as usize)
            .and_then(Option::as_ref)
            && !sym.name.is_empty()
            && !sym.name.starts_with('.')
        {
            if sym.name == "__ImageBase" {
                let expected_base = image.image_base();
                if resolved != expected_base {
                    wrong_relocs += 1;
                    notes.push(format!(
                        "+{at:#x}: __ImageBase resolved to {resolved:#x}, expected {expected_base:#x}"
                    ));
                }
                continue;
            }
            if sym.name.starts_with("??_7") && !vtables_by_va.is_empty() {
                match vtables_by_va.get(&resolved) {
                    Some(orig_class) if vftable_symbol_matches_class(&sym.name, orig_class) => {}
                    Some(orig_class) => {
                        wrong_relocs += 1;
                        notes.push(format!(
                            "+{at:#x}: vftable {} does not match game vftable {orig_class} at {resolved:#x}",
                            sym.name
                        ));
                    }
                    None => {
                        wrong_relocs += 1;
                        notes.push(format!(
                            "+{at:#x}: vftable {} points to {resolved:#x}, not a known vftable",
                            sym.name
                        ));
                    }
                }
            }
            resolved_targets.push((sym.name.clone(), resolved));
        }
    }

    let mut non_reloc_bytes = 0usize;
    let mut same = 0usize;
    for k in 0..code_len {
        if mask[k] {
            same += 1;
        } else {
            non_reloc_bytes += 1;
            if code[k] == orig_trimmed[k] {
                same += 1;
            }
        }
    }

    LibraryCompare {
        matched: same == code_len && wrong_relocs == 0,
        non_reloc_bytes,
        same,
        bytes: code_len,
        resolved_targets,
        notes,
    }
}
