//! Reads `c2.pdb` (Microsoft's public symbols for the back end) into a flat symbol list.
//!
//! Public symbols (`S_PUB32`) give names and addresses; DBI section contributions give each
//! symbol's size and owning object module where a contribution starts exactly at the symbol.

use std::collections::HashMap;
use std::fs::File;
use std::path::Path;

use pdb2::FallibleIterator;

use super::{Symbol, SymbolKind};

/// GUID (symbol-server form) and age stored in a PDB's information stream.
pub fn pdb_identity(path: &Path) -> Result<(String, u32), String> {
    let file = File::open(path).map_err(|error| format!("opening {}: {error}", path.display()))?;
    let mut pdb = pdb2::PDB::open(file).map_err(|error| format!("{}: {error}", path.display()))?;
    let info = pdb
        .pdb_information()
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let (d1, d2, d3, d4) = info.guid.as_fields();
    let mut guid = format!("{d1:08X}{d2:04X}{d3:04X}");
    for byte in d4 {
        guid.push_str(&format!("{byte:02X}"));
    }
    let dbi_age = pdb
        .debug_information()
        .ok()
        .and_then(|dbi| dbi.age())
        .unwrap_or(info.age);
    Ok((guid, dbi_age))
}

/// Reads every public symbol of the PDB at `path`.
pub fn read_symbols(path: &Path) -> Result<Vec<Symbol>, String> {
    let file = File::open(path).map_err(|error| format!("opening {}: {error}", path.display()))?;
    let mut pdb = pdb2::PDB::open(file).map_err(|error| format!("{}: {error}", path.display()))?;
    let fail = |error: pdb2::Error| format!("{}: {error}", path.display());
    let address_map = pdb.address_map().map_err(fail)?;
    let dbi = pdb.debug_information().map_err(fail)?;

    let mut module_names = Vec::new();
    let mut modules = dbi.modules().map_err(fail)?;
    while let Some(module) = modules.next().map_err(fail)? {
        let name = module.module_name().into_owned();
        let short = name
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(name.as_str())
            .to_string();
        module_names.push(short);
    }

    let mut contributions: HashMap<u32, (u32, usize)> = HashMap::new();
    let mut contribs = dbi.section_contributions().map_err(fail)?;
    while let Some(contribution) = contribs.next().map_err(fail)? {
        if let Some(rva) = contribution.offset.to_rva(&address_map) {
            contributions
                .entry(rva.0)
                .or_insert((contribution.size, contribution.module));
        }
    }

    let globals = pdb.global_symbols().map_err(fail)?;
    let mut iter = globals.iter();
    let mut out = Vec::new();
    while let Some(symbol) = iter.next().map_err(fail)? {
        let Ok(pdb2::SymbolData::Public(public)) = symbol.parse() else {
            continue;
        };
        let Some(rva) = public.offset.to_rva(&address_map) else {
            continue;
        };
        let kind = if public.function {
            SymbolKind::Function
        } else if public.code {
            SymbolKind::Code
        } else {
            SymbolKind::Data
        };
        let (size, module) = contributions
            .get(&rva.0)
            .map(|(size, module)| {
                (
                    *size,
                    module_names.get(*module).cloned().unwrap_or_default(),
                )
            })
            .unwrap_or_default();
        out.push(Symbol {
            rva: rva.0,
            size,
            kind,
            module,
            mangled: public.name.to_string().into_owned(),
        });
    }
    out.sort_by(|a, b| a.rva.cmp(&b.rva).then_with(|| a.mangled.cmp(&b.mangled)));
    Ok(out)
}
