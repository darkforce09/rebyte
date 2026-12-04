//! Sole compatibility reader for legacy machine-local `.workstation/` files
//! (`.workstation/rebyte/config/config.json`, flat `.workstation/config.json`, `paths.json`,
//! `owner.txt`, `gemini_api_key.txt`, and `work/gemini-quota.json`).
//!
//! Legacy files are read only as a non-destructive fallback when
//! `.rebyte/config/config.json` (or SQLite `gemini_quota`) does not yet carry the
//! corresponding setting. Nothing in the workspace ever writes these legacy paths.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use super::pipeline::PIPELINE_CONFIG_FILE;
use super::workstation::{WORKSTATION_CONFIG_FILE, WorkstationConfig};
use crate::Error;
use crate::resources::workspace::{LEGACY_WORKSTATION_DIR, REBYTE_DIR};

/// Legacy nested `rebyte` directory name inside `.workstation/`.
const LEGACY_NESTED_REBYTE_DIR: &str = "rebyte";
/// Legacy setup paths JSON filename under `.workstation/`.
const LEGACY_PATHS_FILE: &str = "paths.json";
/// Legacy contributor owner text filename under `.workstation/`.
const LEGACY_OWNER_FILE: &str = "owner.txt";
/// Legacy Gemini API key text filename under `.workstation/`.
const LEGACY_GEMINI_KEY_FILE: &str = "gemini_api_key.txt";
/// Legacy Gemini quota JSON relative path under `.workstation/`.
const LEGACY_GEMINI_QUOTA_REL: &str = "work/gemini-quota.json";

/// Parsed contents of legacy `.workstation/paths.json`.
#[derive(Debug, Clone, Default)]
pub(super) struct LegacyPaths {
    pub(super) executable: Option<String>,
    pub(super) export: Option<String>,
}

fn warn_once(path: &Path, message: &str) {
    if cfg!(test) {
        return;
    }
    static WARNED: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    let seen = WARNED.get_or_init(|| Mutex::new(HashSet::new()));
    let mut guard = seen.lock().unwrap_or_else(|err| err.into_inner());
    if guard.insert(path.to_path_buf()) {
        eprintln!("note: {message}");
    }
}

/// Derives the sibling `.workstation/` path for a `.rebyte/` directory (if `rebyte_dir` is named `.rebyte`).
pub(super) fn sibling_workstation_for(rebyte_dir: &Path) -> Option<PathBuf> {
    if rebyte_dir.file_name().is_some_and(|n| n == REBYTE_DIR) {
        rebyte_dir
            .parent()
            .map(|parent| parent.join(LEGACY_WORKSTATION_DIR))
    } else {
        None
    }
}

/// Returns the legacy nested `.workstation/rebyte/config/config.json` path inside `workstation`.
pub(super) fn legacy_nested_config_file(workstation: &Path) -> PathBuf {
    workstation
        .join(LEGACY_NESTED_REBYTE_DIR)
        .join("config")
        .join(WORKSTATION_CONFIG_FILE)
}

/// Returns the legacy nested `.workstation/rebyte/config/pipeline.json` path inside `workstation`.
pub fn legacy_nested_pipeline_file(workstation: &Path) -> PathBuf {
    workstation
        .join(LEGACY_NESTED_REBYTE_DIR)
        .join("config")
        .join(PIPELINE_CONFIG_FILE)
}

/// Returns the legacy nested `.workstation/rebyte/config` directory inside `workstation`.
pub fn legacy_nested_config_dir(workstation: &Path) -> PathBuf {
    workstation.join(LEGACY_NESTED_REBYTE_DIR).join("config")
}

/// Returns the legacy flat `.workstation/config.json` path inside `workstation`.
pub(super) fn legacy_config_file(workstation: &Path) -> PathBuf {
    workstation.join(WORKSTATION_CONFIG_FILE)
}

/// Returns the legacy `.workstation/paths.json` path inside `workstation`.
pub(super) fn legacy_paths_file(workstation: &Path) -> PathBuf {
    workstation.join(LEGACY_PATHS_FILE)
}

/// Returns the legacy `.workstation/gemini_api_key.txt` path inside `workstation`.
pub(super) fn legacy_gemini_key_file(workstation: &Path) -> PathBuf {
    workstation.join(LEGACY_GEMINI_KEY_FILE)
}

/// Emits a one-time stderr note when a legacy config file actually supplied a fallback field.
pub(super) fn warn_legacy_used(path: &Path, message: &str) {
    warn_once(path, message);
}

/// Reads legacy nested `.workstation/rebyte/config/config.json` when present.
pub(super) fn read_legacy_nested_config(
    workstation: &Path,
) -> Result<Option<(PathBuf, WorkstationConfig)>, Error> {
    let path = legacy_nested_config_file(workstation);
    if !path.is_file() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path).map_err(|source| Error::FileIo {
        path: path.clone(),
        source,
    })?;
    let cfg = serde_json::from_str::<WorkstationConfig>(&text)
        .map_err(|error| Error::Message(format!("reading {}: {error}", path.display())))?;
    Ok(Some((path, cfg)))
}

/// Reads legacy flat `.workstation/config.json` when present.
pub(super) fn read_legacy_config(
    workstation: &Path,
) -> Result<Option<(PathBuf, WorkstationConfig)>, Error> {
    let path = legacy_config_file(workstation);
    if !path.is_file() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path).map_err(|source| Error::FileIo {
        path: path.clone(),
        source,
    })?;
    let cfg = serde_json::from_str::<WorkstationConfig>(&text)
        .map_err(|error| Error::Message(format!("reading {}: {error}", path.display())))?;
    Ok(Some((path, cfg)))
}

/// Reads legacy `.workstation/paths.json` when present.
pub(super) fn read_legacy_paths(workstation: &Path) -> Result<Option<LegacyPaths>, Error> {
    let path = legacy_paths_file(workstation);
    if !path.is_file() {
        return Ok(None);
    }
    warn_once(
        &path,
        "reading legacy .workstation/paths.json; run `rebyte setup` to migrate to .rebyte/config/config.json",
    );
    let text = std::fs::read_to_string(&path).map_err(|source| Error::FileIo {
        path: path.clone(),
        source,
    })?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| Error::Message(format!("reading {}: {error}", path.display())))?;
    let executable = value
        .get("executable")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let export = value
        .get("export")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    Ok(Some(LegacyPaths { executable, export }))
}

/// Reads legacy `.workstation/owner.txt` when present and non-empty.
pub(super) fn read_legacy_owner(workstation: &Path) -> Option<String> {
    let path = workstation.join(LEGACY_OWNER_FILE);
    let text = std::fs::read_to_string(&path).ok()?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    warn_once(
        &path,
        "reading legacy .workstation/owner.txt; run `rebyte setup --owner <NAME>` to migrate to .rebyte/config/config.json",
    );
    Some(trimmed.to_string())
}

/// Reads legacy `.workstation/gemini_api_key.txt` raw text when present.
pub(super) fn read_legacy_gemini_key_text(workstation: &Path) -> Option<String> {
    let path = legacy_gemini_key_file(workstation);
    let text = std::fs::read_to_string(&path).ok()?;
    if text.trim().is_empty() {
        return None;
    }
    warn_once(
        &path,
        "reading legacy .workstation/gemini_api_key.txt; you may move keys into .rebyte/config/config.json under `secrets.gemini_api_keys`",
    );
    Some(text)
}

/// Reads legacy `.workstation/work/gemini-quota.json` (or `.workstation/rebyte/work/gemini-quota.json`)
/// raw text once for cold SQLite import.
pub fn read_legacy_gemini_quota_json(workstation: &Path) -> Option<String> {
    let candidates = [
        workstation.join(LEGACY_GEMINI_QUOTA_REL),
        workstation
            .join(LEGACY_NESTED_REBYTE_DIR)
            .join(LEGACY_GEMINI_QUOTA_REL),
    ];
    for path in candidates {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        if text.trim().is_empty() {
            continue;
        }
        warn_once(
            &path,
            "importing legacy gemini-quota.json into rebyte.db; the old file can be removed",
        );
        return Some(text);
    }
    None
}
