//! Pre-compiles shared custom and vendor source files once per `verify` run.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::Arc;

use rayon::prelude::*;
use sha2::{Digest, Sha256};

use crate::engines::binary::object_file::ObjectFile;
use crate::systems::verify::{library_check, unit_check};
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

/// Key `(area, source_rel, flags)` identifying one shared custom/vendor translation unit.
pub(super) type CustomCoffKey = (String, String, String);

/// Pre-compiled object or formatted compiler error text for a shared translation unit.
pub(super) type CustomCoffOutcome = Result<Arc<ObjectFile>, String>;

/// Map of pre-compiled custom objects shared across parallel unit checks.
pub(super) type CustomCoffCache = HashMap<CustomCoffKey, CustomCoffOutcome>;

/// Builds a collision-free object filename stem for a custom or library translation unit.
pub(super) fn custom_obj_name(
    area: &str,
    src_rel: &str,
    flags: &str,
    unit_stem: Option<&str>,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(area.as_bytes());
    hasher.update(b"\0");
    hasher.update(src_rel.as_bytes());
    hasher.update(b"\0");
    hasher.update(flags.as_bytes());
    if let Some(stem) = unit_stem {
        hasher.update(b"\0");
        hasher.update(stem.as_bytes());
    }
    let hex = paths::hex_bytes(&hasher.finalize());
    let base = Path::new(src_rel)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("src")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .take(32)
        .collect::<String>();
    format!("lib__{base}_{}", &hex[..12])
}

/// Pre-compiles every shared custom/vendor `(area, source_rel, flags)` referenced by `units`
/// once so parallel unit workers never race on or redundantly rebuild the same `.obj`.
pub(super) fn precompile_custom_sources(
    units: &[recipe::UnitFile],
    jobs: usize,
) -> Result<CustomCoffCache, crate::Error> {
    let mut unique: BTreeMap<CustomCoffKey, &recipe::UnitFile> = BTreeMap::new();
    for unit in units {
        let default_source = format!("src/{}/{}.cpp", unit.area, unit.stem);
        for row in &unit.rows {
            if row.source.is_empty()
                || row.source.starts_with(library_check::MSVC_SOURCE_PREFIX)
                || (row.source == default_source && row.flags.is_empty())
            {
                continue;
            }
            unique
                .entry((unit.area.clone(), row.source.clone(), row.flags.clone()))
                .or_insert(unit);
        }
    }
    if unique.is_empty() {
        return Ok(HashMap::new());
    }
    let root = paths::root()?;
    let items: Vec<(CustomCoffKey, &recipe::UnitFile)> = unique.into_iter().collect();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(jobs.clamp(1, 6))
        .build()
        .expect("custom precompile pool");
    let parent_ctx = rebyte_core::job_context::capture();
    let compiled: Vec<Result<(CustomCoffKey, CustomCoffOutcome), crate::Error>> =
        pool.install(|| {
            items
                .par_iter()
                .map(|(key, unit)| {
                    rebyte_core::job_context::with_context(parent_ctx.clone(), || {
                        let (area, src_rel, flags_str) = key;
                        let src_path = paths::resolve_engine_path(&root, src_rel);
                        let flags = if flags_str.trim().is_empty() {
                            crate::engines::msvc::toolset::FLAGS
                        } else {
                            flags_str.trim()
                        };
                        let obj_name = custom_obj_name(area, src_rel, flags, None);
                        let res = unit_check::compile_object_with_flags(
                            unit,
                            &src_path,
                            &[],
                            flags,
                            Some(&obj_name),
                        )?
                        .map(Arc::new);
                        Ok((key.clone(), res))
                    })
                })
                .collect()
        });
    let mut cache = HashMap::with_capacity(compiled.len());
    for entry in compiled {
        let (key, val) = entry?;
        cache.insert(key, val);
    }
    Ok(cache)
}
