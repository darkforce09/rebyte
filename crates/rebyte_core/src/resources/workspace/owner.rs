//! Single contributor owner lookup from `REBYTE_OWNER` or `.rebyte/config/config.json`.

use std::path::Path;

use super::{rebyte_dir_for, root};
use crate::resources::config;

fn resolve_owner(rebyte_dir: Option<&Path>, env_value: Option<&str>) -> String {
    if let Some(value) = env_value.map(str::trim).filter(|v| !v.is_empty()) {
        return value.to_string();
    }
    rebyte_dir
        .and_then(|dir| config::load_workstation_in(dir).ok())
        .and_then(|cfg| cfg.owner)
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
        .unwrap_or_default()
}

pub(super) fn owner_for_rebyte_dir(rebyte_dir: &Path) -> String {
    if let Some(value) = config::env().owner {
        return value;
    }
    resolve_owner(Some(rebyte_dir), None)
}

/// Returns the contributor owner (`Sam`, `David`), from `REBYTE_OWNER` or `.rebyte/config/config.json`.
pub fn owner() -> String {
    if let Some(value) = config::env().owner {
        return value;
    }
    let dir = root().ok().map(|r| rebyte_dir_for(&r));
    resolve_owner(dir.as_deref(), None)
}

/// Returns the contributor owner for an explicit repository `root`.
pub fn owner_for(root: &Path) -> String {
    if let Some(value) = config::env().owner {
        return value;
    }
    resolve_owner(Some(&rebyte_dir_for(root)), None)
}

/// Resolves the owner for an explicit `.rebyte/` folder and optional env override.
pub fn owner_in(rebyte_dir: &Path, env_value: Option<&str>) -> String {
    resolve_owner(Some(rebyte_dir), env_value)
}
