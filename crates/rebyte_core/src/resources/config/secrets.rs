//! Central API-key discovery and deduplication from environment variables,
//! `.rebyte/config/config.json`, and legacy key files.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use super::env::env;
use super::legacy;
use super::workstation::load_workstation_in;
use crate::resources::workspace::{config_path_in, rebyte_dir, rebyte_dir_for};

type FileStamp = Option<(PathBuf, u64, Option<SystemTime>)>;

struct CachedGeminiKeys {
    gemini_env: Option<String>,
    google_env: Option<String>,
    config_stamp: FileStamp,
    legacy_nested_config_stamp: FileStamp,
    legacy_config_stamp: FileStamp,
    legacy_stamp: FileStamp,
    keys: Vec<String>,
}

static GEMINI_KEY_CACHE: OnceLock<Mutex<Option<CachedGeminiKeys>>> = OnceLock::new();

fn file_stamp(path: Option<&Path>) -> FileStamp {
    let path = path?;
    let meta = std::fs::metadata(path).ok()?;
    Some((path.to_path_buf(), meta.len(), meta.modified().ok()))
}

fn push_raw(keys: &mut Vec<String>, text: &str) {
    for part in text.split(['\n', ',']) {
        let trimmed = part.trim();
        if !trimmed.is_empty() && !trimmed.starts_with('#') {
            let owned = trimmed.to_string();
            if !keys.contains(&owned) {
                keys.push(owned);
            }
        }
    }
}

pub(super) fn parse_key_list(text: &str) -> Vec<String> {
    let mut keys = Vec::new();
    push_raw(&mut keys, text);
    keys
}

/// Discovers Google AI Studio API keys from `GEMINI_API_KEY`, `GOOGLE_API_KEY`,
/// `.rebyte/config/config.json` (`secrets.gemini_api_keys`), legacy
/// `.workstation/rebyte/config/config.json`, legacy `.workstation/config.json`,
/// and legacy `.workstation/gemini_api_key.txt`, caching the result until env vars
/// or config-file metadata change.
pub fn gemini_api_keys() -> Vec<String> {
    let dir = rebyte_dir().ok();
    gemini_api_keys_in(dir.as_deref())
}

/// Discovers Gemini API keys for an explicit repository `repo_root`.
pub fn gemini_api_keys_for(repo_root: &Path) -> Vec<String> {
    let dir = rebyte_dir_for(repo_root);
    gemini_api_keys_in(Some(&dir))
}

fn gemini_api_keys_in(rebyte_dir: Option<&Path>) -> Vec<String> {
    let env_cfg = env();
    let gemini_env = env_cfg.gemini_api_key;
    let google_env = env_cfg.google_api_key;
    let legacy_ws = rebyte_dir.and_then(legacy::sibling_workstation_for);
    let config_path = rebyte_dir.map(config_path_in);
    let legacy_nested_config_path = legacy_ws.as_deref().map(legacy::legacy_nested_config_file);
    let legacy_config_path = legacy_ws.as_deref().map(legacy::legacy_config_file);
    let legacy_path = legacy_ws.as_deref().map(legacy::legacy_gemini_key_file);
    let config_stamp = file_stamp(config_path.as_deref());
    let legacy_nested_config_stamp = file_stamp(legacy_nested_config_path.as_deref());
    let legacy_config_stamp = file_stamp(legacy_config_path.as_deref());
    let legacy_stamp = file_stamp(legacy_path.as_deref());

    let cache = GEMINI_KEY_CACHE.get_or_init(|| Mutex::new(None));
    {
        let guard = cache.lock().unwrap_or_else(|error| error.into_inner());
        if let Some(entry) = guard.as_ref()
            && entry.gemini_env == gemini_env
            && entry.google_env == google_env
            && entry.config_stamp == config_stamp
            && entry.legacy_nested_config_stamp == legacy_nested_config_stamp
            && entry.legacy_config_stamp == legacy_config_stamp
            && entry.legacy_stamp == legacy_stamp
        {
            return entry.keys.clone();
        }
    }

    let config_keys = rebyte_dir
        .and_then(|dir| load_workstation_in(dir).ok())
        .map(|cfg| cfg.secrets.gemini_api_keys)
        .unwrap_or_default();
    let mut keys = gemini_api_keys_from(gemini_env.as_deref(), google_env.as_deref(), None);
    for key in config_keys {
        push_raw(&mut keys, &key);
    }

    let mut guard = cache.lock().unwrap_or_else(|error| error.into_inner());
    *guard = Some(CachedGeminiKeys {
        gemini_env,
        google_env,
        config_stamp,
        legacy_nested_config_stamp,
        legacy_config_stamp,
        legacy_stamp,
        keys: keys.clone(),
    });
    keys
}

/// Discovers and deduplicates Gemini API keys from explicit environment values and an optional key file.
pub fn gemini_api_keys_from(
    gemini_env: Option<&str>,
    google_env: Option<&str>,
    key_file: Option<&Path>,
) -> Vec<String> {
    let mut keys = Vec::new();
    if let Some(env_val) = gemini_env {
        push_raw(&mut keys, env_val);
    }
    if keys.is_empty()
        && let Some(env_val) = google_env
    {
        push_raw(&mut keys, env_val);
    }
    if let Some(path) = key_file
        && let Ok(text) = std::fs::read_to_string(path)
    {
        push_raw(&mut keys, &text);
    }
    keys
}

/// Resolves the Muse contributor Messages API key from `META_API_KEY`, `ANTHROPIC_AUTH_TOKEN`,
/// or `.rebyte/config/config.json` (`secrets.muse_api_key`).
pub fn muse_api_key() -> Option<String> {
    let dir = rebyte_dir().ok();
    muse_api_key_in(dir.as_deref())
}

/// Resolves the Muse contributor Messages API key for an explicit repository `repo_root`.
pub fn muse_api_key_for(repo_root: &Path) -> Option<String> {
    let dir = rebyte_dir_for(repo_root);
    muse_api_key_in(Some(&dir))
}

fn muse_api_key_in(rebyte_dir: Option<&Path>) -> Option<String> {
    let env_cfg = env();
    env_cfg
        .meta_api_key
        .or(env_cfg.anthropic_auth_token)
        .or_else(|| {
            rebyte_dir
                .and_then(|dir| load_workstation_in(dir).ok())
                .and_then(|cfg| cfg.secrets.muse_api_key)
                .map(|key| key.trim().to_string())
                .filter(|key| !key.is_empty())
        })
}
