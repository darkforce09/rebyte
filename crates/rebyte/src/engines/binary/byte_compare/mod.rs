//! Is a compiled function byte-identical to the original?
//!
//! Code bytes must be equal outside relocation fields, and every relocation must resolve to the
//! address the original instruction refers to: checked through the address in the target's name,
//! or through the bytes of a literal.

use crate::engines::binary::object_file::{CODE, ObjectFile, address_of_name, rel32_trailing};
use crate::engines::binary::orig_image::OrigImage;

#[cfg(test)]
mod tests;

/// What the byte comparison found.
#[derive(Debug, Clone)]
pub struct Compared {
    pub identical: bool,
    pub same: usize,
    pub bytes: usize,
    pub wrong_references: usize,
    pub notes: Vec<String>,
    /// Recomp bytes with relocation fields patched to orig's, for the instruction diff.
    pub recomp: Vec<u8>,
    /// Orig bytes of the function being compared.
    pub orig: Vec<u8>,
}

/// The bytes of a literal symbol: a datum in a section without code or relocations.
pub fn literal(obj: &ObjectFile, symbol: usize) -> Option<&[u8]> {
    let target = obj.symbols.get(symbol)?.as_ref()?;
    if target.section <= 0 {
        return None;
    }
    let section = obj.sections.get((target.section - 1) as usize)?;
    if section.flags & CODE != 0 || !section.relocs.is_empty() {
        return None;
    }
    section.data.get(target.value as usize..)
}

/// Compares a compiled recomp function with the original executable's bytes.
pub fn compare(
    orig: &OrigImage,
    obj: &ObjectFile,
    symbol: usize,
    section: usize,
    address: u64,
    size: usize,
) -> Compared {
    let code = obj.code_of(symbol, section);
    let base = obj.symbols[symbol].as_ref().expect("a function slot").value as usize;
    let orig_bytes = orig.read(address, code.len().max(size) + 16);
    let mut patched = code.clone();
    let mut notes = Vec::new();
    let mut wrong = 0;
    for reloc in &obj.sections[section].relocs {
        let Some(at) = (reloc.offset as usize).checked_sub(base) else {
            continue;
        };
        if at >= code.len() {
            continue;
        }
        let (resolved, width) = if let Some(trailing) = rel32_trailing(reloc.kind) {
            if at + 4 > code.len() {
                notes.push(format!("+{at:#x}: relocation extends past function end"));
                wrong += 1;
                continue;
            }
            let from_orig =
                i32::from_le_bytes(orig_bytes[at..at + 4].try_into().unwrap_or([0; 4])) as i64;
            let from_recomp =
                i32::from_le_bytes(code[at..at + 4].try_into().unwrap_or([0; 4])) as i64;
            (
                address as i64 + at as i64 + 4 + trailing as i64 + from_orig - from_recomp,
                4,
            )
        } else if reloc.kind == 1 {
            if at + 8 > code.len() {
                notes.push(format!("+{at:#x}: relocation extends past function end"));
                wrong += 1;
                continue;
            }
            let from_orig = u64::from_le_bytes(orig_bytes[at..at + 8].try_into().unwrap_or([0; 8]));
            let from_recomp = i64::from_le_bytes(code[at..at + 8].try_into().unwrap_or([0; 8]));
            ((from_orig.wrapping_sub(from_recomp as u64)) as i64, 8)
        } else if reloc.kind == 3 {
            if at + 4 > code.len() {
                notes.push(format!("+{at:#x}: relocation extends past function end"));
                wrong += 1;
                continue;
            }
            let from_orig = u32::from_le_bytes(orig_bytes[at..at + 4].try_into().unwrap_or([0; 4]));
            let from_recomp = i32::from_le_bytes(code[at..at + 4].try_into().unwrap_or([0; 4]));
            (
                orig.image_base() as i64 + from_orig as i64 - from_recomp as i64,
                4,
            )
        } else {
            notes.push(format!(
                "+{at:#x}: relocation type {} not handled",
                reloc.kind
            ));
            wrong += 1;
            continue;
        };
        let name = obj
            .symbols
            .get(reloc.symbol as usize)
            .and_then(|symbol| symbol.as_ref().map(|symbol| symbol.name.as_str()))
            .unwrap_or("");
        let fits = if let Some(wanted) = address_of_name(name) {
            let fits = wanted as i64 == resolved;
            if !fits {
                notes.push(format!(
                    "+{at:#x}: {name} but the game refers to {resolved:#x}"
                ));
            }
            fits
        } else if let Some(literal) = literal(obj, reloc.symbol as usize) {
            let resolved = resolved as u64;
            let fits = orig.section_of(resolved).is_some() && orig.bytes_eq(resolved, literal);
            if !fits {
                notes.push(format!(
                    "+{at:#x}: literal {name} differs from the game's at {resolved:#x}"
                ));
            }
            fits
        } else {
            // A name with no address (a vftable, a compiler helper): the emulator check covers it.
            true
        };
        if !fits {
            wrong += 1;
        }
        if patched.len() < at + width {
            patched.resize(at + width, 0);
        }
        patched[at..at + width].copy_from_slice(&orig_bytes[at..at + width]);
    }
    let same = patched
        .iter()
        .zip(orig_bytes.iter().take(code.len()))
        .filter(|(recomp, orig)| recomp == orig)
        .count();
    Compared {
        identical: code.len() == size && same == size && wrong == 0,
        same,
        bytes: code.len(),
        wrong_references: wrong,
        notes,
        recomp: patched,
        orig: orig_bytes[..size].to_vec(),
    }
}
