//! Source section, model-free header, and unified accepted-function commit helpers.

use std::collections::HashMap;

use super::super::clones::record_accepted_clone;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::ghidra_data;
use crate::engines::llm::header_synthesis;
use crate::engines::llm::work_files::{AcceptedCommit, commit_accepted_function};
use rebyte_core::{source_sections, units as recipe, workspace as paths};

/// Returns `true` when `source` already contains a `// ---- 0x<addr>` section for `address`.
/// Unlike `mentions_symbol`, this does NOT falsely skip an open function merely because an
/// already-generated sibling (e.g. an adjustor thunk) calls or forward-declares it.
pub(super) fn has_defined_section(source: &str, address: u64) -> bool {
    source_sections::has_defined_section(source, address)
}

/// Ensures `unit` has a compilable header without invoking any model (returns `false` when a
/// named class header does not exist yet and cannot be synthesized deterministically).
pub(super) fn ensure_header_no_llm(unit: &recipe::UnitFile) -> Result<bool, crate::Error> {
    let root = paths::root()?;
    let header_path = unit.header_path(&root);
    if header_path.is_file() {
        return Ok(true);
    }
    if unit.free() || ghidra_data::identifier(&unit.name).is_empty() {
        if let Some(parent) = header_path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| crate::Error::Io {
                op: "creating",
                path: parent.to_path_buf(),
                source,
            })?;
        }
        std::fs::write(&header_path, "#pragma once\n#include \"engine/engine.h\"\n").map_err(
            |source| crate::Error::Io {
                op: "writing",
                path: header_path,
                source,
            },
        )?;
        return Ok(true);
    }
    header_synthesis::synthesize_header_without_llm(unit)
}

/// Persists an accepted candidate function via [`commit_accepted_function`] and, when
/// `clone_image` is `Some`, registers it in the live clone propagation index.
pub(crate) fn commit_accepted_with_clone(
    unit: &mut recipe::UnitFile,
    commit: AcceptedCommit<'_>,
    baseline_identities: &mut HashMap<u64, String>,
    clone_image: Option<&OrigImage>,
) -> Result<(), crate::Error> {
    let (address, size, code) = (commit.address, commit.size, commit.code);
    commit_accepted_function(unit, commit, baseline_identities)?;
    if let Some(image) = clone_image {
        record_accepted_clone(image, address, &unit.area, &unit.name, size, code);
    }
    Ok(())
}
