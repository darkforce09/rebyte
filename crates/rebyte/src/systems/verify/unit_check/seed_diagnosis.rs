//! Replays a single seed against a compiled object to inspect a divergence in detail.

use std::collections::HashMap;

use super::SECONDS;
use super::function_identity::demangle_coff;
use crate::engines::binary::disasm;
use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::orig_image::OrigImage;
use crate::systems::verify::{emulation_check, library_check};
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

/// Replays one `seed` on an already-compiled COFF object for `address` in `unit`,
/// returning `(agreed, Divergence)` for interactive seed diagnosis.
pub fn diagnose_coff_seed(
    coff: &ObjectFile,
    unit: &recipe::UnitFile,
    address: u64,
    seed: u64,
) -> Result<(bool, emulation_check::Divergence), crate::Error> {
    let row = unit.row(address).ok_or_else(|| {
        crate::Error::Service(format!("{address:#x} is not in unit {}", unit.name))
    })?;
    let orig = OrigImage::load_cached(&paths::executable()?)?;
    let root = paths::root()?;
    let export = rebyte_core::db_access::export_db_path_for(&root);
    let is_library = row.state == recipe::FunctionState::Library;
    let found = if is_library {
        coff.function_by_symbol(&row.symbol)
            .or_else(|| coff.function(row.address, &row.symbol))
    } else {
        coff.function(row.address, &row.symbol)
    };
    let mut target_slots: Vec<usize> = found.map(|(sym, _)| vec![sym]).unwrap_or_default();
    let symbols = if is_library {
        let mut syms = library_check::resolve_library_symbols(&orig, coff, &row.source);
        syms.remove(&row.symbol);
        for (sym_idx, slot) in coff.symbols.iter().enumerate() {
            if let Some(sym) = slot.as_ref()
                && sym.name.starts_with('?')
                && syms.contains_key(&sym.name)
            {
                target_slots.push(sym_idx);
            }
        }
        syms
    } else {
        HashMap::new()
    };
    let undecorated = demangle_coff(coff, &target_slots)?;
    let options = emulation_check::Options {
        runs: 1,
        min_runs: 1,
        min_coverage: 1.0,
        seconds: SECONDS as f64,
        strict_float: false,
    };
    emulation_check::diagnose_single_seed(
        coff,
        &orig,
        &emulation_check::Target {
            address: row.address,
            size: disasm::code_size_bounded(
                &orig,
                row.address,
                row.bytes as usize,
                crate::engines::ghidra_data::next_function_address(row.address),
            ),
            decorated: &row.symbol,
            symbols: &symbols,
            undecorated: &undecorated,
            export: &export,
            cache: None,
            options: &options,
            progress: None,
        },
        seed,
    )
}
