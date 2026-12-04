//! Computes content identities for compiled functions so unchanged siblings skip re-checking.

use std::collections::{HashMap, HashSet};

use sha2::{Digest, Sha256};

use crate::engines::binary::call_sites as callsite;
use crate::engines::binary::disasm;
use crate::engines::binary::object_file::{ObjectFile, address_of_name};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::recomp_link::link;
use crate::engines::ghidra_data::vtable_index::GhidraVftableLookup;
use crate::engines::msvc;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

/// Demangles all address-bearing symbols, vftables, and `extra_targets` present in `coff`.
pub(in crate::systems::verify) fn demangle_coff(
    coff: &ObjectFile,
    extra_targets: &[usize],
) -> Result<HashMap<String, String>, crate::Error> {
    let mut names: Vec<String> = coff
        .symbols
        .iter()
        .flatten()
        .filter(|symbol| address_of_name(&symbol.name).is_some() || symbol.name.starts_with("??_7"))
        .map(|symbol| symbol.name.clone())
        .collect();
    for &target in extra_targets {
        if let Some(symbol) = coff.symbols.get(target).and_then(Option::as_ref) {
            names.push(symbol.name.clone());
        }
    }
    names.sort_unstable();
    names.dedup();
    msvc::demangle(&names)
}

/// Content identity of each compiled function in `coff` (its linked code/data blobs, call-site
/// signatures, notes, and reachable symbol declarations). Two builds with the same identity
/// produce identical emulator inputs and therefore identical verdicts.
pub fn function_identities(
    coff: &ObjectFile,
    unit: &recipe::UnitFile,
    addresses: &[u64],
) -> Result<HashMap<u64, String>, crate::Error> {
    if addresses.is_empty() {
        return Ok(HashMap::new());
    }
    let orig = OrigImage::load_cached(&paths::executable()?)?;
    let root = paths::root()?;
    let export = rebyte_core::db_access::export_db_path_for(&root);
    let rows: Vec<&recipe::UnitFunction> = unit
        .rows
        .iter()
        .filter(|row| addresses.contains(&row.address))
        .collect();
    let found_slots: Vec<(&recipe::UnitFunction, (usize, usize))> = rows
        .into_iter()
        .filter_map(|row| {
            coff.function(row.address, &row.symbol)
                .map(|slot| (row, slot))
        })
        .collect();
    let target_indices: Vec<usize> = found_slots.iter().map(|(_, (sym, _))| *sym).collect();
    let undecorated = demangle_coff(coff, &target_indices)?;
    let vftables = GhidraVftableLookup::new(&export);
    let symbols = HashMap::new();
    let mut out = HashMap::new();
    for (row, found) in found_slots {
        let Ok(analysis) = disasm::analyze_orig_function(
            &orig,
            row.address,
            disasm::code_size_bounded(
                &orig,
                row.address,
                row.bytes as usize,
                crate::engines::ghidra_data::next_function_address(row.address),
            ),
        ) else {
            continue;
        };
        let with_probe;
        let row_symbols = match analysis.probes.first().copied() {
            Some(probe) => {
                let mut all = symbols.clone();
                all.insert("__chkstk".to_string(), probe);
                with_probe = all;
                &with_probe
            }
            None => &symbols,
        };
        let Ok(linked) = link(
            coff,
            &orig,
            found,
            row_symbols,
            &analysis.references,
            &vftables,
            &undecorated,
        ) else {
            continue;
        };
        let mut digest = Sha256::new();
        digest.update(format!(
            "{:#x} {} {:#x}",
            row.address, row.bytes, linked.entry
        ));
        let call_sites = callsite::extract_call_sites(coff, &linked.section_bases);
        let mut blobs = linked.blobs;
        blobs.sort_by_key(|(base, _)| *base);
        for (base, blob) in &blobs {
            digest.update(format!("{base:#x}"));
            digest.update(blob);
        }
        call_sites.digest_into(&mut digest);
        for note in &linked.notes {
            digest.update(note.as_bytes());
            digest.update(b"\n");
        }
        if let Some(sym) = coff.symbols[found.0].as_ref()
            && let Some(decl) = undecorated.get(&sym.name)
        {
            digest.update(decl.as_bytes());
        }
        // Only hash declarations of address-bearing symbols reachable from this function,
        // so adding an unrelated sibling function to the same translation unit does not
        // invalidate this function's identity.
        let mut seen_sections = HashSet::from([found.1]);
        let mut stack = vec![found.1];
        let mut reached_syms: Vec<&str> = Vec::new();
        while let Some(sec_idx) = stack.pop() {
            for reloc in &coff.sections[sec_idx].relocs {
                if let Some(sym) = coff
                    .symbols
                    .get(reloc.symbol as usize)
                    .and_then(Option::as_ref)
                {
                    if address_of_name(&sym.name).is_some() {
                        reached_syms.push(&sym.name);
                    }
                    if sym.section > 0 {
                        let next = (sym.section - 1) as usize;
                        if next < coff.sections.len() && seen_sections.insert(next) {
                            stack.push(next);
                        }
                    }
                }
            }
        }
        reached_syms.sort_unstable();
        reached_syms.dedup();
        for name in reached_syms {
            if let Some(decl) = undecorated.get(name) {
                digest.update(name.as_bytes());
                digest.update(b"=");
                digest.update(decl.as_bytes());
                digest.update(b"\n");
            }
        }
        out.insert(row.address, paths::hex_bytes(&digest.finalize()));
    }
    Ok(out)
}
