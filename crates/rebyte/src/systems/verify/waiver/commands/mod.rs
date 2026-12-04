//! CLI `waive` subcommands (`inspect`, `list`, `revoke`, and `sign`).

mod inspect;
mod list;
mod revoke;
mod sign;

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::ledger::unit_key;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

pub use inspect::inspect_cmd;
pub use list::list_cmd;
pub use revoke::revoke_cmd;
pub use sign::{SignOptions, sign_cmd};

/// Resolves a row's source path, effective compiler flags, and optional custom object stem.
pub(super) fn row_compile_spec(
    root: &Path,
    unit: &recipe::UnitFile,
    source_rel: &str,
    flags_raw: &str,
) -> (PathBuf, String, Option<String>) {
    let default_rel = format!("src/{}/{}.cpp", unit.area, unit.stem);
    let src_path = paths::resolve_engine_path(root, source_rel);
    let trimmed = flags_raw.trim();
    let is_default = source_rel == default_rel && trimmed.is_empty();
    let flags = if trimmed.is_empty() {
        crate::engines::msvc::toolset::FLAGS.to_string()
    } else {
        trimmed.to_string()
    };
    let obj_name = if is_default {
        None
    } else {
        let mut digest = Sha256::new();
        digest.update(unit.area.as_bytes());
        digest.update(b"\0");
        digest.update(unit.stem.as_bytes());
        digest.update(b"\0");
        digest.update(source_rel.as_bytes());
        digest.update(b"\0");
        digest.update(flags.as_bytes());
        let hex = paths::hex_bytes(&digest.finalize());
        Some(format!("waive__{}_{}", unit.stem, &hex[..12]))
    };
    (src_path, flags, obj_name)
}

/// Resolves `name` to the unique unit containing `address`, failing when zero or multiple match.
fn resolve_single_unit(name: &str, address: u64) -> Result<recipe::UnitFile, crate::Error> {
    let units = recipe::find(name)?;
    let matches: Vec<recipe::UnitFile> = units
        .into_iter()
        .filter(|u| u.row(address).is_some())
        .collect();
    match matches.len() {
        0 => Err(crate::Error::Service(format!(
            "no unit matching {name:?} contains function {address:#x}"
        ))),
        1 => Ok(matches.into_iter().next().expect("single unit")),
        _ => {
            let names: Vec<String> = matches.iter().map(unit_key).collect();
            Err(crate::Error::Service(format!(
                "multiple units match {name:?} for {address:#x}: {}",
                names.join(", ")
            )))
        }
    }
}
