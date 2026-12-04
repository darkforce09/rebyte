//! Extracts candidate functions from COFF objects and checks them against orig byte slices.

use std::collections::HashMap;

use crate::engines::binary::object_file::{ObjectFile, Reloc, rel32_trailing};
use crate::engines::binary::orig_image::OrigImage;
use crate::systems::verify::library_check::{
    literal_bytes, trim_padding, verify_jump_table, vftable_symbol_matches_class,
};

/// Pre-extracted candidate function from a `.lib` archive member or compiled `.obj` file.
#[derive(Debug, Clone)]
pub(super) struct Candidate {
    pub(super) source_tag: String,
    pub(super) symbol: String,
    pub(super) flags: String,
    pub(super) code: Vec<u8>,
    pub(super) mask: Vec<bool>,
    pub(super) non_reloc_bytes: usize,
    pub(super) relocs: Vec<CandidateReloc>,
}

/// One relocation slot inside a pre-extracted library [`Candidate`].
#[derive(Debug, Clone)]
pub(super) struct CandidateReloc {
    pub(super) at: usize,
    pub(super) kind: u16,
    pub(super) target_name: String,
    pub(super) literal: Option<Vec<u8>>,
    pub(super) jump_table: Option<Vec<u32>>,
}

/// Extracts all matchable function candidates and their relocation masks from `coff`.
pub(super) fn extract_candidates_from_coff(
    coff: &ObjectFile,
    source_tag: &str,
    flags: &str,
) -> Vec<Candidate> {
    let mut by_section: HashMap<usize, Vec<(u32, usize, String)>> = HashMap::new();
    for (sym_idx, sec_idx) in coff.all_functions() {
        let sym = coff.symbols[sym_idx].as_ref().expect("function symbol");
        by_section
            .entry(sec_idx)
            .or_default()
            .push((sym.value, sym_idx, sym.name.clone()));
    }
    let mut out = Vec::new();
    for (sec_idx, mut syms) in by_section {
        syms.sort_by_key(|(val, _, _)| *val);
        let starts: Vec<u32> = {
            let mut s: Vec<u32> = syms.iter().map(|(val, _, _)| *val).collect();
            s.dedup();
            s
        };
        let jump_tables = coff.section_jump_tables(sec_idx);
        let mut jtab_starts: Vec<u32> = jump_tables.values().map(|&(off, _)| off).collect();
        jtab_starts.sort_unstable();
        jtab_starts.dedup();
        let sec = &coff.sections[sec_idx];
        let mut sorted_relocs: Vec<&Reloc> = sec.relocs.iter().collect();
        sorted_relocs.sort_by_key(|r| r.offset);
        for (val, _sym_idx, name) in syms {
            let next_start = starts.partition_point(|&s| s <= val);
            let mut next = starts
                .get(next_start)
                .copied()
                .unwrap_or(sec.data.len() as u32);
            let next_jtab = jtab_starts.partition_point(|&j| j <= val);
            if let Some(&jtab_off) = jtab_starts.get(next_jtab)
                && jtab_off < next
            {
                next = jtab_off;
            }
            let raw = sec.data.get(val as usize..next as usize).unwrap_or(&[]);
            let code = trim_padding(raw).to_vec();
            let code_len = code.len();
            if code_len == 0 {
                continue;
            }
            let end_off = (val as usize).saturating_add(code_len);
            let reloc_lo = sorted_relocs.partition_point(|r| r.offset < val);
            let reloc_hi = sorted_relocs.partition_point(|r| (r.offset as usize) < end_off);
            let mut mask = vec![false; code_len];
            let mut relocs = Vec::new();
            let mut bad_reloc = false;
            for reloc in &sorted_relocs[reloc_lo..reloc_hi] {
                let at = (reloc.offset - val) as usize;
                let width = if rel32_trailing(reloc.kind).is_some() || reloc.kind == 3 {
                    4
                } else if reloc.kind == 1 {
                    8
                } else {
                    bad_reloc = true;
                    break;
                };
                if at + width > code_len {
                    bad_reloc = true;
                    break;
                }
                for slot in &mut mask[at..at + width] {
                    *slot = true;
                }
                let jump_table = jump_tables
                    .get(&(reloc.symbol as usize))
                    .map(|(_, entries)| {
                        entries
                            .iter()
                            .map(|target_off| target_off.wrapping_sub(val))
                            .collect()
                    });
                let lit = if jump_table.is_some() {
                    None
                } else {
                    literal_bytes(coff, reloc.symbol as usize).map(<[u8]>::to_vec)
                };
                let target_name = if lit.is_some() || jump_table.is_some() {
                    String::new()
                } else {
                    coff.symbols
                        .get(reloc.symbol as usize)
                        .and_then(Option::as_ref)
                        .map(|s| s.name.clone())
                        .filter(|s| !s.is_empty() && !s.starts_with('.'))
                        .unwrap_or_default()
                };
                relocs.push(CandidateReloc {
                    at,
                    kind: reloc.kind,
                    target_name,
                    literal: lit,
                    jump_table,
                });
            }
            if bad_reloc {
                continue;
            }
            let non_reloc_bytes = mask.iter().filter(|&&m| !m).count();
            out.push(Candidate {
                source_tag: source_tag.to_string(),
                symbol: name,
                flags: flags.to_string(),
                code,
                mask,
                non_reloc_bytes,
                relocs,
            });
        }
    }
    out
}

/// Checks `cand` against trimmed orig bytes at `address`, returning resolved external symbol
/// bindings on a full byte, literal, jump-table, and vftable match.
pub(super) fn check_candidate_against_target(
    image: &OrigImage,
    cand: &Candidate,
    address: u64,
    orig_trimmed: &[u8],
    vtables_by_va: &HashMap<u64, String>,
) -> Option<Vec<(String, u64)>> {
    if cand.code.len() != orig_trimmed.len() {
        return None;
    }
    for (k, &orig_byte) in orig_trimmed.iter().enumerate() {
        if !cand.mask[k] && cand.code[k] != orig_byte {
            return None;
        }
    }
    let mut resolved_targets = Vec::new();
    for reloc in &cand.relocs {
        let at = reloc.at;
        let resolved = if let Some(trailing) = rel32_trailing(reloc.kind) {
            let from_orig =
                i32::from_le_bytes(orig_trimmed[at..at + 4].try_into().unwrap_or([0; 4])) as i64;
            let from_recomp =
                i32::from_le_bytes(cand.code[at..at + 4].try_into().unwrap_or([0; 4])) as i64;
            (address as i64 + at as i64 + 4 + trailing as i64 + from_orig - from_recomp) as u64
        } else if reloc.kind == 1 {
            let from_orig =
                u64::from_le_bytes(orig_trimmed[at..at + 8].try_into().unwrap_or([0; 8]));
            let from_recomp =
                i64::from_le_bytes(cand.code[at..at + 8].try_into().unwrap_or([0; 8]));
            from_orig.wrapping_sub(from_recomp as u64)
        } else if reloc.kind == 3 {
            let from_orig =
                u32::from_le_bytes(orig_trimmed[at..at + 4].try_into().unwrap_or([0; 4])) as i64;
            let from_recomp =
                i32::from_le_bytes(cand.code[at..at + 4].try_into().unwrap_or([0; 4])) as i64;
            (image.image_base() as i64 + from_orig - from_recomp) as u64
        } else {
            return None;
        };
        if let Some(ref rel_targets) = reloc.jump_table {
            if !verify_jump_table(image, resolved, address, rel_targets) {
                return None;
            }
        } else if let Some(ref lit) = reloc.literal {
            if image.section_of(resolved).is_none() || !image.bytes_eq(resolved, lit) {
                return None;
            }
        } else if !reloc.target_name.is_empty() {
            if reloc.target_name == "__ImageBase" {
                if resolved != image.image_base() {
                    return None;
                }
                continue;
            }
            if reloc.target_name.starts_with("??_7") && !vtables_by_va.is_empty() {
                match vtables_by_va.get(&resolved) {
                    Some(orig_class)
                        if vftable_symbol_matches_class(&reloc.target_name, orig_class) => {}
                    _ => return None,
                }
            }
            resolved_targets.push((reloc.target_name.clone(), resolved));
        }
    }
    Some(resolved_targets)
}
