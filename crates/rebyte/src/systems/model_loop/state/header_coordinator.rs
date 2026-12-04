//! Per-class [`HeaderCoordinator`] serializing concurrent edits to the same header and
//! verifying dependent units that `#include` an edited class header before committing.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

use crate::systems::verify::unit_check as judge;

type HeaderLockMap = HashMap<(String, String), Arc<Mutex<()>>>;

/// Serializes concurrent header commits per `(area, stem)` across worker threads.
#[derive(Default)]
pub struct HeaderCoordinator {
    locks: Mutex<HeaderLockMap>,
}

impl HeaderCoordinator {
    /// Creates an empty [`HeaderCoordinator`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the per-header mutex for `(area, stem)`, creating it on first use.
    pub fn mutex_for(&self, area: &str, stem: &str) -> Arc<Mutex<()>> {
        let mut guard = self.locks.lock().unwrap_or_else(|e| e.into_inner());
        Arc::clone(
            guard
                .entry((area.to_string(), stem.to_string()))
                .or_insert_with(|| Arc::new(Mutex::new(()))),
        )
    }
}

static GLOBAL_COORDINATOR: OnceLock<HeaderCoordinator> = OnceLock::new();

/// Returns the process-wide [`HeaderCoordinator`].
pub fn global_header_coordinator() -> &'static HeaderCoordinator {
    GLOBAL_COORDINATOR.get_or_init(HeaderCoordinator::new)
}

/// Scans `engine/src/<edited_area>/*.cpp` for other units (`stem != edited_stem`) whose source
/// explicitly `#include`s `"<edited_area>/<edited_stem>.h"` or `"<edited_stem>.h"`.
pub fn find_header_dependents(
    root: &Path,
    edited_area: &str,
    edited_stem: &str,
) -> Vec<(String, String, PathBuf)> {
    let area_src = paths::engine_src_dir(root).join(edited_area);
    let Ok(entries) = std::fs::read_dir(&area_src) else {
        return Vec::new();
    };
    let full_needle = format!("\"{edited_area}/{edited_stem}.h\"");
    let short_needle = format!("\"{edited_stem}.h\"");
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("cpp") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if stem == edited_stem || !seen.insert(stem.to_string()) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let includes_it = text.lines().any(|line| {
            let trimmed = line.trim();
            trimmed.starts_with("#include")
                && (trimmed.contains(&full_needle) || trimmed.contains(&short_needle))
        });
        if includes_it {
            found.push((edited_area.to_string(), stem.to_string(), path));
        }
    }
    found.sort_by(|a, b| a.1.cmp(&b.1));
    found
}

/// Re-compiles any external unit `.cpp` in `edited_area` that `#include`s the edited header
/// against the candidate header inside `trial_include_dir`.
///
/// Returns `Ok(())` when no dependent unit breaks (fast-path `<1 ms` when zero dependents exist),
/// or `Ok(Err(broken_names))` listing any dependent unit whose build broke under the candidate header.
pub(in crate::systems::model_loop) fn verify_header_dependents(
    root: &Path,
    edited_area: &str,
    edited_stem: &str,
    trial_include_dir: &Path,
    attempt_tag: &str,
) -> Result<Result<(), Vec<String>>, crate::Error> {
    let dependents = find_header_dependents(root, edited_area, edited_stem);
    if dependents.is_empty() {
        return Ok(Ok(()));
    }
    let mut broken = Vec::new();
    for (dep_area, dep_stem, dep_src) in dependents {
        let Ok(dep_unit) = recipe::load_unit(&dep_area, &dep_stem) else {
            continue;
        };
        let has_settled = dep_unit.rows.iter().any(|r| {
            matches!(
                r.state,
                recipe::FunctionState::Identical
                    | recipe::FunctionState::Equivalent
                    | recipe::FunctionState::Generated
            )
        });
        if !has_settled {
            continue;
        }
        let obj_tag = format!("hdrdep_{dep_stem}_{attempt_tag}");
        let includes = [trial_include_dir.to_path_buf()];
        match judge::compile_object(&dep_unit, &dep_src, &includes, Some(&obj_tag))? {
            Ok(_) => {}
            Err(_) => broken.push(format!(
                "{dep_area}/{dep_stem} (dependent unit build failed)"
            )),
        }
    }
    if broken.is_empty() {
        Ok(Ok(()))
    } else {
        Ok(Err(broken))
    }
}
