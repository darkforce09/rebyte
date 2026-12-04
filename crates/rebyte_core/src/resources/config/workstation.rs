//! Unified machine-local configuration (`.rebyte/config/config.json`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::legacy;
use crate::Error;
use crate::resources::workspace::{
    config_path_for, config_path_in, legacy_workstation_for, rebyte_dir_for, root,
};

/// Filename of the unified machine-local configuration inside `.rebyte/config/`.
pub const WORKSTATION_CONFIG_FILE: &str = "config.json";

fn default_schema_version() -> u32 {
    1
}

/// Optional machine-local API credentials stored inside `.rebyte/config/config.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkstationSecrets {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gemini_api_keys: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub muse_api_key: Option<String>,
}

impl WorkstationSecrets {
    /// Returns `true` when no machine-local API keys are stored.
    pub fn is_empty(&self) -> bool {
        self.gemini_api_keys.is_empty()
            && self
                .muse_api_key
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
    }
}

/// Optional machine-local toolchain preferences persisted in `.rebyte/config/config.json`
/// (reducing reliance on per-shell `REBYTE_*` environment variables).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolchainConfig {
    /// Enable shared `/Yc`/`/Yu` precompiled header caching for `engine/engine.h`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub use_pch: Option<bool>,
    /// Disable isolated single-function shadow-TU trial compilation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_shadow_tu: Option<bool>,
    /// Number of independent Linux Wine prefixes for parallel `cl.exe` scaling.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wine_shards: Option<usize>,
}

impl ToolchainConfig {
    /// Returns `true` when all toolchain settings are unset.
    pub fn is_empty(&self) -> bool {
        self.use_pch.is_none() && self.no_shadow_tu.is_none() && self.wine_shards.is_none()
    }
}

/// Machine-local settings persisted at `<main>/.rebyte/config/config.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkstationConfig {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub executable: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export: Option<String>,
    #[serde(default, skip_serializing_if = "WorkstationSecrets::is_empty")]
    pub secrets: WorkstationSecrets,
    #[serde(default, skip_serializing_if = "ToolchainConfig::is_empty")]
    pub toolchain: ToolchainConfig,
}

impl Default for WorkstationConfig {
    fn default() -> Self {
        Self {
            schema_version: default_schema_version(),
            owner: None,
            executable: None,
            export: None,
            secrets: WorkstationSecrets::default(),
            toolchain: ToolchainConfig::default(),
        }
    }
}

/// Effective PCH toggle (`REBYTE_USE_PCH` env override, else `config.json` `toolchain.use_pch`).
pub fn effective_use_pch(repo_root: &Path) -> bool {
    if super::env::env().use_pch {
        return true;
    }
    load_workstation(repo_root)
        .ok()
        .and_then(|c| c.toolchain.use_pch)
        .unwrap_or(false)
}

/// Effective shadow-TU disable toggle (`REBYTE_NO_SHADOW_TU` env override, else `config.json` `toolchain.no_shadow_tu`).
pub fn effective_no_shadow_tu(repo_root: &Path) -> bool {
    if super::env::env().no_shadow_tu {
        return true;
    }
    load_workstation(repo_root)
        .ok()
        .and_then(|c| c.toolchain.no_shadow_tu)
        .unwrap_or(false)
}

/// Effective Wine shard count (`REBYTE_WINE_SHARDS` env override, else `config.json` `toolchain.wine_shards`).
pub fn effective_wine_shards(repo_root: &Path) -> Option<usize> {
    if let Some(n) = super::env::env().wine_shards {
        return Some(n);
    }
    load_workstation(repo_root)
        .ok()
        .and_then(|c| c.toolchain.wine_shards)
        .filter(|&n| n > 0)
}

/// Returns `<main>/.rebyte/config/config.json` for the active repository root.
pub fn workstation_config_path() -> Result<PathBuf, Error> {
    Ok(workstation_config_path_for(&root()?))
}

/// Returns `<main>/.rebyte/config/config.json` for `repo_root`.
pub fn workstation_config_path_for(repo_root: &Path) -> PathBuf {
    config_path_for(repo_root)
}

/// Loads `.rebyte/config/config.json` for `repo_root`, transparently falling back to legacy
/// `.workstation/rebyte/config/config.json`, flat `.workstation/config.json`, `paths.json`,
/// `owner.txt`, and `gemini_api_key.txt` for any unset fields.
pub fn load_workstation(repo_root: &Path) -> Result<WorkstationConfig, Error> {
    load_workstation_with_legacy(
        &rebyte_dir_for(repo_root),
        Some(&legacy_workstation_for(repo_root)),
    )
}

fn needs_fallback(cfg: &WorkstationConfig) -> bool {
    cfg.owner.as_deref().map(str::trim).unwrap_or("").is_empty()
        || cfg.executable.is_none()
        || cfg.export.is_none()
        || cfg.secrets.gemini_api_keys.is_empty()
        || cfg
            .secrets
            .muse_api_key
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .is_empty()
}

fn merge_fallback(cfg: &mut WorkstationConfig, fallback: WorkstationConfig) -> bool {
    let mut changed = false;
    if cfg.owner.as_deref().map(str::trim).unwrap_or("").is_empty()
        && fallback
            .owner
            .as_deref()
            .map(str::trim)
            .is_some_and(|s| !s.is_empty())
    {
        cfg.owner = fallback.owner;
        changed = true;
    }
    if cfg.executable.is_none() && fallback.executable.is_some() {
        cfg.executable = fallback.executable;
        changed = true;
    }
    if cfg.export.is_none() && fallback.export.is_some() {
        cfg.export = fallback.export;
        changed = true;
    }
    if cfg.secrets.gemini_api_keys.is_empty() && !fallback.secrets.gemini_api_keys.is_empty() {
        cfg.secrets.gemini_api_keys = fallback.secrets.gemini_api_keys;
        changed = true;
    }
    if cfg
        .secrets
        .muse_api_key
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .is_empty()
        && fallback
            .secrets
            .muse_api_key
            .as_deref()
            .map(str::trim)
            .is_some_and(|s| !s.is_empty())
    {
        cfg.secrets.muse_api_key = fallback.secrets.muse_api_key;
        changed = true;
    }
    changed
}

/// Loads `config/config.json` from `rebyte_dir` with non-destructive fallback to a sibling
/// legacy `.workstation/` directory (if present).
pub fn load_workstation_in(rebyte_dir: &Path) -> Result<WorkstationConfig, Error> {
    let sibling_ws = legacy::sibling_workstation_for(rebyte_dir);
    load_workstation_with_legacy(rebyte_dir, sibling_ws.as_deref())
}

fn load_workstation_with_legacy(
    rebyte_dir: &Path,
    legacy_ws: Option<&Path>,
) -> Result<WorkstationConfig, Error> {
    let path = config_path_in(rebyte_dir);
    let mut cfg = if path.is_file() {
        let text = std::fs::read_to_string(&path).map_err(|source| Error::FileIo {
            path: path.clone(),
            source,
        })?;
        serde_json::from_str::<WorkstationConfig>(&text)
            .map_err(|error| Error::Message(format!("reading {}: {error}", path.display())))?
    } else {
        WorkstationConfig::default()
    };

    if let Some(ws) = legacy_ws {
        if needs_fallback(&cfg)
            && let Some((legacy_path, nested)) = legacy::read_legacy_nested_config(ws)?
            && merge_fallback(&mut cfg, nested)
        {
            legacy::warn_legacy_used(
                &legacy_path,
                "reading legacy .workstation/rebyte/config/config.json; run `rebyte setup` to migrate to .rebyte/config/config.json",
            );
        }
        if needs_fallback(&cfg)
            && let Some((legacy_path, flat)) = legacy::read_legacy_config(ws)?
            && merge_fallback(&mut cfg, flat)
        {
            legacy::warn_legacy_used(
                &legacy_path,
                "reading legacy .workstation/config.json; run `rebyte setup` to migrate to .rebyte/config/config.json",
            );
        }
        if (cfg.executable.is_none() || cfg.export.is_none())
            && let Some(legacy_paths) = legacy::read_legacy_paths(ws)?
        {
            if cfg.executable.is_none() {
                cfg.executable = legacy_paths.executable;
            }
            if cfg.export.is_none() {
                cfg.export = legacy_paths.export;
            }
        }
        if cfg.owner.as_deref().map(str::trim).unwrap_or("").is_empty() {
            cfg.owner = legacy::read_legacy_owner(ws);
        }
        if cfg.secrets.gemini_api_keys.is_empty()
            && let Some(raw) = legacy::read_legacy_gemini_key_text(ws)
        {
            cfg.secrets.gemini_api_keys = super::secrets::parse_key_list(&raw);
        }
    }
    Ok(cfg)
}

/// Writes `<main>/.rebyte/config/config.json` for `repo_root`, restricting mode to
/// `0600` on Unix whenever machine-local secrets are present.
pub fn save_workstation(repo_root: &Path, cfg: &WorkstationConfig) -> Result<(), Error> {
    save_workstation_in(&rebyte_dir_for(repo_root), cfg)
}

/// Writes `config/config.json` inside `rebyte_dir`.
pub fn save_workstation_in(rebyte_dir: &Path, cfg: &WorkstationConfig) -> Result<(), Error> {
    let path = config_path_in(rebyte_dir);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| Error::FileIo {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let mut text = serde_json::to_string_pretty(cfg)
        .map_err(|error| Error::Message(format!("serializing {}: {error}", path.display())))?;
    text.push('\n');
    std::fs::write(&path, text).map_err(|source| Error::FileIo {
        path: path.clone(),
        source,
    })?;
    #[cfg(unix)]
    if !cfg.secrets.is_empty() {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).map_err(
            |source| Error::FileIo {
                path: path.clone(),
                source,
            },
        )?;
    }
    Ok(())
}
