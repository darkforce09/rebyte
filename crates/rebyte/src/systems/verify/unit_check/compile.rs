//! Compiles a unit source file with the pinned MSVC compiler and loads its COFF object.

use std::path::{Path, PathBuf};

use crate::engines::binary::object_file::ObjectFile;
use crate::engines::msvc;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

/// Returns the last `keep` characters of `text`.
pub(super) fn tail(text: &str, keep: usize) -> String {
    if text.chars().count() <= keep {
        return text.to_string();
    }
    text.chars().skip(text.chars().count() - keep).collect()
}

/// RAII handle holding a loaded COFF object alongside its on-disk scratch `.obj` path so
/// downstream tools (e.g. Kuna `.obj` diffing) can inspect the file before drop cleans it up.
pub struct RetainedObj {
    pub coff: ObjectFile,
    pub path: PathBuf,
}

impl Drop for RetainedObj {
    fn drop(&mut self) {
        msvc::cleanup_scratch_obj(&self.path);
    }
}

fn compile_unit_to_disk(
    unit: &recipe::UnitFile,
    source: &Path,
    includes: &[PathBuf],
    flags: &str,
    name: Option<&str>,
) -> Result<Result<PathBuf, String>, crate::Error> {
    let mut search = includes.to_vec();
    let root = paths::root()?;
    let engine_include = paths::engine_include_dir(&root);
    let area_include = engine_include.join(&unit.area);
    if area_include.is_dir() && !search.contains(&area_include) {
        search.push(area_include);
    }
    // Cross-area vendor rows also need the source file's own `engine/include/<src_area>/` folder.
    if let Ok(rel_src) = source.strip_prefix(paths::engine_src_dir(&root))
        && let Some(src_area) = rel_src.components().next()
    {
        let src_area_include = engine_include.join(src_area.as_os_str());
        if src_area_include.is_dir() && !search.contains(&src_area_include) {
            search.push(src_area_include);
        }
    }
    search.push(engine_include);
    let default_name = format!("{}__{}", unit.area, unit.stem);
    let (obj, log) =
        msvc::compile_unit(source, &search, flags, Some(name.unwrap_or(&default_name)))?;
    let Some(obj) = obj else {
        let errors: Vec<&str> = log.lines().filter(|line| line.contains("error")).collect();
        let joined = errors[..errors.len().min(30)].join("\n");
        let text = if joined.is_empty() {
            tail(&log, 3000)
        } else {
            joined
        };
        return Ok(Err(text));
    };
    Ok(Ok(obj))
}

/// Compiles `source` for `unit` using `flags` and loads its COFF object, or returns
/// the compiler's formatted error text on a build failure.
pub fn compile_object_with_flags(
    unit: &recipe::UnitFile,
    source: &Path,
    includes: &[PathBuf],
    flags: &str,
    name: Option<&str>,
) -> Result<Result<ObjectFile, String>, crate::Error> {
    let obj = match compile_unit_to_disk(unit, source, includes, flags, name)? {
        Ok(path) => path,
        Err(err_text) => return Ok(Err(err_text)),
    };
    let loaded = ObjectFile::load(&obj);
    msvc::cleanup_scratch_obj(&obj);
    Ok(Ok(loaded?))
}

/// Compiles `source` for `unit` with explicit compiler `flags` and retains the scratch `.obj`
/// on disk via an RAII [`RetainedObj`] guard until dropped.
pub fn compile_object_retained_with_flags(
    unit: &recipe::UnitFile,
    source: &Path,
    includes: &[PathBuf],
    flags: &str,
    name: Option<&str>,
) -> Result<Result<RetainedObj, String>, crate::Error> {
    let obj = match compile_unit_to_disk(unit, source, includes, flags, name)? {
        Ok(path) => path,
        Err(err_text) => return Ok(Err(err_text)),
    };
    match ObjectFile::load(&obj) {
        Ok(coff) => Ok(Ok(RetainedObj { coff, path: obj })),
        Err(err) => {
            msvc::cleanup_scratch_obj(&obj);
            Err(err)
        }
    }
}

/// Compiles `source` for `unit` with default compiler flags and retains the scratch `.obj`
/// on disk via an RAII [`RetainedObj`] guard until dropped.
pub fn compile_object_retained(
    unit: &recipe::UnitFile,
    source: &Path,
    includes: &[PathBuf],
    name: Option<&str>,
) -> Result<Result<RetainedObj, String>, crate::Error> {
    compile_object_retained_with_flags(unit, source, includes, msvc::toolset::FLAGS, name)
}

/// Compiles `source` for `unit` with default compiler flags and loads its COFF object,
/// or returns the compiler's formatted error text on a build failure.
pub fn compile_object(
    unit: &recipe::UnitFile,
    source: &Path,
    includes: &[PathBuf],
    name: Option<&str>,
) -> Result<Result<ObjectFile, String>, crate::Error> {
    compile_object_with_flags(unit, source, includes, msvc::toolset::FLAGS, name)
}
