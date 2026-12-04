//! Builds and MSVC-verifies a unit's C++ class header from Ghidra data without calling a model.

use std::collections::BTreeMap;

use super::{parse_vtable_specs, synthesize_header_with_fields};
use crate::engines::ghidra_data::{
    extracted_fields_for_class_in, field_accesses, identifier, load_ghidra_layout_index,
    pseudo_c_batch_in,
};
use crate::engines::llm::work_files::{work_dir, write_text};
use crate::engines::msvc;
use rebyte_core::{db_access as store, units as recipe, workspace as paths};

/// Synthesizes a deterministic C++ class header for `unit` from cached Ghidra vtables and field accesses.
pub fn synthesize_header_for_unit(unit: &recipe::UnitFile) -> Result<Option<String>, crate::Error> {
    let ident = identifier(&unit.name);
    if unit.free() || ident.is_empty() {
        return Ok(None);
    }
    let root = paths::root()?;
    let ghidra_db = store::export_db_path_for(&root);
    let layout_index = load_ghidra_layout_index(&ghidra_db)?;
    let groups = layout_index
        .vtables_by_class
        .get(&unit.name)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let Some(vtables) = parse_vtable_specs(groups) else {
        return Ok(None);
    };
    let addrs: Vec<u64> = unit.rows.iter().map(|row| row.address).collect();
    let pseudos = pseudo_c_batch_in(&ghidra_db, &addrs)?;
    let mut observations: BTreeMap<u64, Vec<String>> = BTreeMap::new();
    for row in &unit.rows {
        if let Some(body) = pseudos.get(&row.address) {
            for (_, off, kind) in field_accesses(body, false) {
                observations.entry(off).or_default().push(kind);
            }
        }
    }
    let mut field_hints: BTreeMap<u64, String> = BTreeMap::new();
    if let Ok(mined_fields) = extracted_fields_for_class_in(&ghidra_db, &unit.name) {
        for fld in mined_fields {
            if matches!(fld.field_type.as_str(), "int" | "float" | "bool") {
                observations
                    .entry(fld.offset)
                    .or_default()
                    .push(fld.field_type.clone());
            }
            let label = if fld.field_type.is_empty() {
                fld.field_name
            } else {
                format!("{} ({})", fld.field_name, fld.field_type)
            };
            field_hints
                .entry(fld.offset)
                .and_modify(|existing| {
                    if !existing.contains(&label) {
                        existing.push_str(", ");
                        existing.push_str(&label);
                    }
                })
                .or_insert(label);
        }
    }
    Ok(synthesize_header_with_fields(
        unit,
        &ident,
        &vtables,
        &observations,
        &pseudos,
        &field_hints,
    ))
}

/// Synthesizes and MSVC-verifies `unit`'s class header without calling a model.
/// Returns `Ok(true)` if the header already exists or was synthesized and compiled cleanly.
pub fn synthesize_header_without_llm(unit: &recipe::UnitFile) -> Result<bool, crate::Error> {
    let root = paths::root()?;
    let header_path = unit.header_path(&root);
    if header_path.exists() {
        return Ok(true);
    }
    if let Some(parent) = header_path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| crate::Error::Io {
            op: "creating",
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let bare = format!(
        "// {} and the types its functions use.\n#pragma once\n#include \"engine/engine.h\"\n#include \"engine/primitives.h\"\n",
        unit.name
    );
    if unit.free() || identifier(&unit.name).is_empty() {
        write_text(&header_path, &bare)?;
        return Ok(true);
    }
    let synth_disabled = !rebyte_core::job_context::stage_switches()
        .checks
        .synth_header;
    if synth_disabled {
        return Ok(false);
    }
    let Ok(Some(synth_header)) = synthesize_header_for_unit(unit) else {
        return Ok(false);
    };
    let work = work_dir()?;
    let trial = rebyte_core::workspace::unit_trials_in(&work, &unit.area, &unit.stem)
        .join("header")
        .join("synth");
    let trial_header = trial
        .join("include")
        .join(&unit.area)
        .join(format!("{}.h", unit.stem));
    write_text(&trial_header, &synth_header)?;
    let probe = trial.join(format!("{}_header.cpp", unit.stem));
    write_text(
        &probe,
        &format!("#include \"{}/{}.h\"\n", unit.area, unit.stem),
    )?;
    let root_include = paths::engine_include_dir(&root);
    if let Ok((Some(obj), _)) = msvc::compile_unit(
        &probe,
        &[trial.join("include"), root_include],
        msvc::toolset::FLAGS,
        Some(&format!("{}__header_synth", unit.stem)),
    ) {
        msvc::cleanup_scratch_obj(&obj);
        std::fs::copy(&trial_header, &header_path).map_err(|source| crate::Error::Io {
            op: "copying",
            path: header_path,
            source,
        })?;
        rebyte_core::job_context::emit_stdout(format!(
            "  {}: header synthesized (0 tokens)",
            unit.name
        ));
        return Ok(true);
    }
    Ok(false)
}
