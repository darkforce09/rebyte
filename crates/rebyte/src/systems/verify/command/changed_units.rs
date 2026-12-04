//! Git diff scanning and include-graph filtering for `verify --changed`.

use crate::engines::msvc;
use rebyte_core::units as recipe;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rayon::prelude::*;

/// Parses `git status --porcelain=v1 -z -uall` output into repo-relative forward-slash paths.
pub fn parse_porcelain_z(bytes: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut parts = bytes.split(|&b| b == 0).filter(|p| !p.is_empty());
    while let Some(entry) = parts.next() {
        if entry.len() < 4 {
            continue;
        }
        let status = &entry[..2];
        let path = String::from_utf8_lossy(&entry[3..]).replace('\\', "/");
        out.push(path);
        // Renames/copies emit a second NUL-terminated original path right after the new path.
        if (status.contains(&b'R') || status.contains(&b'C'))
            && let Some(orig) = parts.next()
        {
            out.push(String::from_utf8_lossy(orig).replace('\\', "/"));
        }
    }
    out
}

/// Collects repo-relative paths modified in the working tree / index (vs `HEAD`) plus
/// any commits on the current branch ahead of `main` (for Law 4 worktrees).
pub fn changed_repo_paths(root: &Path) -> Result<Vec<String>, crate::Error> {
    let mut paths: HashSet<String> = HashSet::new();
    let status = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["status", "--porcelain=v1", "-z", "-uall"])
        .output()
        .map_err(|error| crate::Error::Service(format!("running git status: {error}")))?;
    if !status.status.success() {
        return Err(crate::Error::Service(format!(
            "git status failed: {}",
            String::from_utf8_lossy(&status.stderr).trim()
        )));
    }
    paths.extend(parse_porcelain_z(&status.stdout));

    // Also include branch changes since `main` if the repo is on a feature/area branch.
    if let Ok(diff) = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["diff", "--name-only", "-z", "main...HEAD"])
        .output()
        && diff.status.success()
    {
        for raw in diff.stdout.split(|&b| b == 0).filter(|p| !p.is_empty()) {
            paths.insert(String::from_utf8_lossy(raw).replace('\\', "/"));
        }
    }
    let mut sorted: Vec<String> = paths.into_iter().collect();
    sorted.sort();
    Ok(sorted)
}

fn unit_key_from_path(rel: &str) -> Option<(String, String)> {
    let engine_rel = rel.strip_prefix("engine/").unwrap_or(rel);
    let rest = engine_rel
        .strip_prefix("src/")
        .or_else(|| engine_rel.strip_prefix("include/"))?;
    let (area, file) = rest.split_once('/')?;
    if file.contains('/') {
        return None;
    }
    let stem = Path::new(file).file_stem()?.to_str()?;
    Some((area.to_string(), stem.to_string()))
}

/// Path prefixes whose modification conservatively invalidates every unit in `--changed`.
pub(super) const GLOBAL_INVALIDATION_PREFIXES: &[&str] = &[
    "engine/include/engine/",
    "crates/rebyte/src/systems/verify/",
    "crates/rebyte/src/systems/library_match/",
    "crates/rebyte/src/engines/emulator/",
    "crates/rebyte/src/engines/binary/",
    "crates/rebyte/src/engines/msvc/",
];

/// Keeps only units that `changed_paths` can affect:
/// - changes under `engine/include/engine/`, `crates/rebyte/src/systems/verify/`,
///   `crates/rebyte/src/systems/library_match/`, `crates/rebyte/src/engines/emulator/`,
///   `crates/rebyte/src/engines/binary/`, or `crates/rebyte/src/engines/msvc/` conservatively
///   select every unit;
/// - changes to `engine/src/<area>/<stem>.cpp` or `engine/include/<area>/<stem>.h` select
///   `(area, stem)`;
/// - changes to any header under `engine/include/` also select every unit whose transitive
///   `#include` graph reaches that header.
pub fn filter_changed_units(
    units: Vec<recipe::UnitFile>,
    changed_paths: &[String],
    root: &Path,
) -> Vec<recipe::UnitFile> {
    if changed_paths.is_empty() {
        return Vec::new();
    }
    let global_invalidation = changed_paths.iter().any(|p| {
        GLOBAL_INVALIDATION_PREFIXES
            .iter()
            .any(|prefix| p.starts_with(prefix))
    });
    if global_invalidation {
        return units;
    }
    let mut direct: HashSet<(String, String)> = HashSet::new();
    let mut changed_headers: HashSet<PathBuf> = HashSet::new();
    for rel in changed_paths {
        if let Some(key) = unit_key_from_path(rel) {
            direct.insert(key);
        }
        if rel.starts_with("engine/include/") || rel.starts_with("include/") {
            let full = rebyte_core::workspace::resolve_engine_path(root, rel);
            changed_headers.insert(std::fs::canonicalize(&full).unwrap_or(full));
        }
    }
    let changed_set: HashSet<&str> = changed_paths.iter().map(String::as_str).collect();
    let engine_include = rebyte_core::workspace::engine_include_dir(root);
    let src_root = rebyte_core::workspace::engine_src_dir(root);
    units
        .into_par_iter()
        .filter(|unit| {
            if direct.contains(&(unit.area.clone(), unit.stem.clone())) {
                return true;
            }
            if unit.rows.iter().any(|row| {
                !row.source.is_empty()
                    && (changed_set.contains(row.source.as_str())
                        || changed_set.contains(format!("engine/{}", row.source).as_str()))
            }) {
                return true;
            }
            if changed_headers.is_empty() {
                return false;
            }
            let mut distinct_sources: Vec<&str> = Vec::new();
            for row in &unit.rows {
                if !row.source.is_empty()
                    && !row
                        .source
                        .starts_with(crate::systems::verify::library_check::MSVC_SOURCE_PREFIX)
                    && !distinct_sources.contains(&row.source.as_str())
                {
                    distinct_sources.push(row.source.as_str());
                }
            }
            if distinct_sources.is_empty() {
                // `msvc:`-only (or sourceless) units compile no local C/C++ files.
                return false;
            }
            let mut base_includes = Vec::with_capacity(3);
            let unit_area_inc = engine_include.join(&unit.area);
            if unit_area_inc.is_dir() {
                base_includes.push(unit_area_inc);
            }
            base_includes.push(engine_include.clone());

            distinct_sources.into_iter().any(|src_rel| {
                let src = rebyte_core::workspace::resolve_engine_path(root, src_rel);
                let mut include_dirs = base_includes.clone();
                if let Ok(rel_src) = src.strip_prefix(&src_root)
                    && let Some(src_area) = rel_src.components().next()
                {
                    let src_area_inc = engine_include.join(src_area.as_os_str());
                    if src_area_inc.is_dir() && !include_dirs.contains(&src_area_inc) {
                        let insert_at = include_dirs.len().saturating_sub(1);
                        include_dirs.insert(insert_at, src_area_inc);
                    }
                }
                match msvc::transitive_includes(&src, &include_dirs) {
                    Some(incs) => incs.iter().any(|inc| changed_headers.contains(inc)),
                    // Conservatively keep a unit if its includes could not be resolved statically.
                    None => true,
                }
            })
        })
        .collect()
}
