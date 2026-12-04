//! Machine-local `<main>/.rebyte/` directory paths, toolchain paths, database paths,
//! and target executable lookup.
//!
//! All `rebyte`-owned runtime state, binaries, config, databases, managed toolchains
//! (`msvc/`, `msvc-wine/`, `wine/`, `ghidra/`, `jdk/`), caches, trials, and ephemeral scratch
//! live strictly under `<main>/.rebyte/`. Linked `.worktrees/*` share the main checkout's
//! `.rebyte/` directory.
//!
//! `<main>/.workstation/` is reserved for contributor/agent development scratch and is only
//! referenced via [`legacy_workstation_for`] for one-time migration and fallback reads.

use std::path::{Path, PathBuf};

use sha2::{Digest as _, Sha256};

use super::{hex_bytes, main_checkout, root};
use crate::Error;
use crate::resources::config;

/// Top-level directory at the main checkout root holding the self-contained Rebyte installation.
pub const REBYTE_DIR: &str = ".rebyte";

/// Legacy `.workstation/` directory name (dev scratch; read-only source for one-time migration).
pub const LEGACY_WORKSTATION_DIR: &str = ".workstation";

/// Returns `<main>/.rebyte` for the active repository root.
pub fn rebyte_dir() -> Result<PathBuf, Error> {
    Ok(rebyte_dir_for(&root()?))
}

/// Returns `<main>/.rebyte` for an explicit repository root.
pub fn rebyte_dir_for(root: &Path) -> PathBuf {
    main_checkout(root).join(REBYTE_DIR)
}

/// Returns the legacy `<main>/.workstation` directory for an explicit repository root
/// (used only by one-time migration, legacy config fallback, and sibling-checkout discovery).
pub fn legacy_workstation_for(root: &Path) -> PathBuf {
    main_checkout(root).join(LEGACY_WORKSTATION_DIR)
}

/// Returns `<main>/.rebyte/bin` (staged release binaries; never modified by `rebyte setup`).
pub fn bin_dir_for(root: &Path) -> PathBuf {
    rebyte_dir_for(root).join("bin")
}

/// Returns `<main>/.rebyte/config` for `root`.
pub fn config_dir_for(root: &Path) -> PathBuf {
    config_dir_in(&rebyte_dir_for(root))
}

/// Returns `<rebyte_dir>/config` for an explicit `.rebyte/` directory.
pub fn config_dir_in(rebyte_dir: &Path) -> PathBuf {
    rebyte_dir.join("config")
}

/// Returns `<main>/.rebyte/config/peer.key`, this machine's operation-log signing key.
pub fn peer_key_path_for(root: &Path) -> PathBuf {
    config_dir_for(root).join("peer.key")
}

/// Returns `<main>/.rebyte/config/peer.json`: the relay and addresses this machine syncs
/// the operation log through.
pub fn peer_config_path_for(root: &Path) -> PathBuf {
    config_dir_for(root).join("peer.json")
}

/// Returns `<main>/.rebyte/run/peer_status.json`, written by the daemon's peer node.
pub fn peer_status_path_for(root: &Path) -> PathBuf {
    run_dir_for(root).join("peer_status.json")
}

/// Returns `<main>/.rebyte/config/config.json` for the active repository root.
pub fn config_path() -> Result<PathBuf, Error> {
    Ok(config_path_for(&root()?))
}

/// Returns `<main>/.rebyte/config/config.json` for `root`.
pub fn config_path_for(root: &Path) -> PathBuf {
    config_path_in(&rebyte_dir_for(root))
}

/// Returns `<rebyte_dir>/config/config.json` for an explicit `.rebyte/` directory.
pub fn config_path_in(rebyte_dir: &Path) -> PathBuf {
    config_dir_in(rebyte_dir).join(config::WORKSTATION_CONFIG_FILE)
}

/// Returns `<main>/.rebyte/db` for `root`.
pub fn db_dir_for(root: &Path) -> PathBuf {
    db_dir_in(&rebyte_dir_for(root))
}

/// Returns `<rebyte_dir>/db` for an explicit `.rebyte/` directory.
pub fn db_dir_in(rebyte_dir: &Path) -> PathBuf {
    rebyte_dir.join("db")
}

/// Returns the authoritative state SQLite database path (`<main>/.rebyte/db/state.db`).
pub fn state_db_path_for(root: &Path) -> PathBuf {
    db_dir_for(root).join("state.db")
}

/// Returns the local telemetry SQLite database path (`<main>/.rebyte/db/telemetry.db`).
pub fn telemetry_db_path_for(root: &Path) -> PathBuf {
    telemetry_db_path_beside(&state_db_path_for(root))
}

/// Returns the `telemetry.db` sibling paired with `db_path`.
pub fn telemetry_db_path_beside(db_path: &Path) -> PathBuf {
    rebyte_storage::telemetry_db_path_for_state(db_path)
}

/// Returns the disposable cache SQLite database path (`<main>/.rebyte/db/cache.db`).
pub fn cache_db_path_for(root: &Path) -> PathBuf {
    cache_db_path_beside(&state_db_path_for(root))
}

/// Returns the `cache.db` sibling paired with `db_path`.
pub fn cache_db_path_beside(db_path: &Path) -> PathBuf {
    rebyte_storage::cache_db_path_for_state(db_path)
}

/// Returns the read-only binary/Ghidra analysis SQLite database path (`<main>/.rebyte/db/analysis.db`).
pub fn analysis_db_path_for(root: &Path) -> PathBuf {
    db_dir_for(root).join("analysis.db")
}

/// Returns the main SQLite database path (`<main>/.rebyte/db/state.db`).
pub fn rebyte_db_path() -> Result<PathBuf, Error> {
    Ok(rebyte_db_path_for(&root()?))
}

/// Returns the main SQLite database path (`<main>/.rebyte/db/state.db`) for `root`.
pub fn rebyte_db_path_for(root: &Path) -> PathBuf {
    state_db_path_for(root)
}

/// Returns the read-only analysis SQLite database path (`<main>/.rebyte/db/analysis.db`).
pub fn export_db_path() -> Result<PathBuf, Error> {
    Ok(export_db_path_for(&root()?))
}

/// Returns the read-only analysis SQLite database path (`<main>/.rebyte/db/analysis.db`) for `root`.
pub fn export_db_path_for(root: &Path) -> PathBuf {
    analysis_db_path_for(root)
}

/// Returns the local telemetry/trace SQLite database path (`<main>/.rebyte/db/telemetry.db`) for `root`.
pub fn trace_db_path_for(root: &Path) -> PathBuf {
    telemetry_db_path_for(root)
}

/// Returns the `telemetry.db` sibling that belongs to the state database at `db_path`.
pub fn trace_db_path_beside(db_path: &Path) -> PathBuf {
    telemetry_db_path_beside(db_path)
}

/// Returns `<main>/.rebyte/tools` for the active repository root.
pub fn tools_dir() -> Result<PathBuf, Error> {
    Ok(tools_dir_for(&root()?))
}

/// Returns `<main>/.rebyte/tools` for `root`.
pub fn tools_dir_for(root: &Path) -> PathBuf {
    rebyte_dir_for(root).join("tools")
}

/// Returns `<main>/.rebyte/tools/msvc` for the active repository root.
pub fn msvc_dir() -> Result<PathBuf, Error> {
    Ok(msvc_dir_for(&root()?))
}

/// Returns `<main>/.rebyte/tools/msvc` for `root`.
pub fn msvc_dir_for(root: &Path) -> PathBuf {
    tools_dir_for(root).join("msvc")
}

/// Returns `<main>/.rebyte/tools/msvc-wine` for `root`.
pub fn msvc_wine_dir_for(root: &Path) -> PathBuf {
    tools_dir_for(root).join("msvc-wine")
}

/// Returns `<main>/.rebyte/tools/wine` for `root`.
pub fn wine_dir_for(root: &Path) -> PathBuf {
    tools_dir_for(root).join("wine")
}

/// Returns `<rebyte_dir>/tools/wine/default` for an explicit `.rebyte/` directory.
pub fn wine_default_prefix_in(rebyte_dir: &Path) -> PathBuf {
    rebyte_dir.join("tools").join("wine").join("default")
}

/// Returns `<main>/.rebyte/tools/wine/default` for `root`.
pub fn wine_default_prefix_for(root: &Path) -> PathBuf {
    wine_default_prefix_in(&rebyte_dir_for(root))
}

/// Returns `<main>/.rebyte/tools/wine/shards` for `root`.
pub fn wine_shards_dir_for(root: &Path) -> PathBuf {
    wine_dir_for(root).join("shards")
}

/// Returns `<main>/.rebyte/tools/ghidra` for `root`.
pub fn ghidra_dir_for(root: &Path) -> PathBuf {
    tools_dir_for(root).join("ghidra")
}

/// Returns `<main>/.rebyte/tools/jdk` for `root`.
pub fn jdk_dir_for(root: &Path) -> PathBuf {
    tools_dir_for(root).join("jdk")
}

/// Returns `<main>/.rebyte/tools/kuna` for `root`.
pub fn kuna_dir_for(root: &Path) -> PathBuf {
    tools_dir_for(root).join("kuna")
}

/// Returns the managed Kuna binary path (`<main>/.rebyte/tools/kuna/kuna[.exe]`) for `root`.
pub fn kuna_bin_for(root: &Path) -> PathBuf {
    #[cfg(windows)]
    const NAME: &str = "kuna.exe";
    #[cfg(not(windows))]
    const NAME: &str = "kuna";
    kuna_dir_for(root).join(NAME)
}

/// Returns `<main>/.rebyte/tools/kuna/specs` (pre-compiled x86 SLEIGH `.sla` specs) for `root`.
pub fn kuna_specs_dir_for(root: &Path) -> PathBuf {
    kuna_dir_for(root).join("specs")
}

/// Returns `<main>/.rebyte/tools/kuna/.commit` (pinned commit stamp) for `root`.
pub fn kuna_commit_path_for(root: &Path) -> PathBuf {
    kuna_dir_for(root).join(".commit")
}

/// Returns `<main>/.rebyte/cache/kuna` (Law 4 isolated `XDG_CACHE_HOME`/`LOCALAPPDATA`) for `root`.
pub fn kuna_cache_dir_for(root: &Path) -> PathBuf {
    cache_for(root).join("kuna")
}

/// Returns `<main>/.rebyte/logs/job-<id>.log`, the log file of job `job_id`.
pub fn job_log_path_for(root: &Path, job_id: i64) -> PathBuf {
    logs_dir_for(root).join(format!("job-{job_id}.log"))
}

/// Returns `<main>/.rebyte/logs` for the active repository root.
pub fn logs_dir() -> Result<PathBuf, Error> {
    Ok(logs_dir_for(&root()?))
}

/// Returns `<main>/.rebyte/logs` for `root`.
pub fn logs_dir_for(root: &Path) -> PathBuf {
    rebyte_dir_for(root).join("logs")
}

/// Returns `<main>/.rebyte/run` for the active repository root.
pub fn run_dir() -> Result<PathBuf, Error> {
    Ok(run_dir_for(&root()?))
}

/// Returns `<main>/.rebyte/run` for `root`.
pub fn run_dir_for(root: &Path) -> PathBuf {
    rebyte_dir_for(root).join("run")
}

/// Returns `<main>/.rebyte/cache` for the active repository root.
pub fn cache() -> Result<PathBuf, Error> {
    Ok(cache_for(&root()?))
}

/// Returns `<main>/.rebyte/cache` for `root`.
pub fn cache_for(root: &Path) -> PathBuf {
    rebyte_dir_for(root).join("cache")
}

/// Returns `<main>/.rebyte/cache/objs` for the active repository root.
pub fn obj_cache_dir() -> Result<PathBuf, Error> {
    Ok(obj_cache_dir_for(&root()?))
}

/// Returns `<main>/.rebyte/cache/objs` for `root`.
pub fn obj_cache_dir_for(root: &Path) -> PathBuf {
    cache_for(root).join("objs")
}

/// Returns `<main>/.rebyte/cache/peer_objs` for the active repository root.
pub fn peer_obj_cache_dir() -> Result<PathBuf, Error> {
    Ok(peer_obj_cache_dir_for(&root()?))
}

/// Returns `<main>/.rebyte/cache/peer_objs` for `root`.
pub fn peer_obj_cache_dir_for(root: &Path) -> PathBuf {
    cache_for(root).join("peer_objs")
}

/// Returns `<main>/.rebyte/cache/pch` for the active repository root.
pub fn pch_cache_dir() -> Result<PathBuf, Error> {
    Ok(pch_cache_dir_for(&root()?))
}

/// Returns `<main>/.rebyte/cache/pch` for `root`.
pub fn pch_cache_dir_for(root: &Path) -> PathBuf {
    cache_for(root).join("pch")
}

/// Returns `<main>/.rebyte/cache/msvc-download` (MSVC/WinSDK installer download cache).
pub fn msvc_download_cache_dir_for(root: &Path) -> PathBuf {
    cache_for(root).join("msvc-download")
}

/// Returns `<main>/.rebyte/trials` for the active repository root.
pub fn trials() -> Result<PathBuf, Error> {
    Ok(trials_for(&root()?))
}

/// Returns `<main>/.rebyte/trials` for `root`.
pub fn trials_for(root: &Path) -> PathBuf {
    rebyte_dir_for(root).join("trials")
}

/// Longest unit stem used unchanged as a folder name below `.rebyte/trials/<area>`.
const TRIAL_STEM_FOLDER_MAX: usize = 40;

/// Leading characters of a long unit stem kept in its trial folder name.
const TRIAL_STEM_FOLDER_HEAD: usize = 12;

/// Returns the folder name a unit's trials use below `.rebyte/trials/<area>`: `stem` itself, or
/// for a long stem its first characters, `-`, and eight hex digits of the stem's SHA-256.
///
/// A try folder holds `<stem>.cpp` and `include/<area>/<stem>.h`. With a 129-character stem as
/// the folder name above them as well, those paths pass the 260 characters the MSVC compiler
/// opens on Windows.
pub fn trial_stem_folder(stem: &str) -> String {
    if stem.len() <= TRIAL_STEM_FOLDER_MAX {
        return stem.to_string();
    }
    let head: String = stem.chars().take(TRIAL_STEM_FOLDER_HEAD).collect();
    let hash = hex_bytes(&Sha256::digest(stem.as_bytes()));
    format!("{head}-{}", &hash[..8])
}

/// Returns `<work>/<area>/<trial folder of stem>`, the folder holding every trial of one unit.
pub fn unit_trials_in(work: &Path, area: &str, stem: &str) -> PathBuf {
    work.join(area).join(trial_stem_folder(stem))
}

/// Returns `<main>/.rebyte/tmp` for the active repository root.
pub fn tmp() -> Result<PathBuf, Error> {
    Ok(tmp_for(&root()?))
}

/// Returns `<main>/.rebyte/tmp` for `root`.
pub fn tmp_for(root: &Path) -> PathBuf {
    rebyte_dir_for(root).join("tmp")
}

/// Returns `<main>/.rebyte/tmp/compile` for the active repository root.
pub fn compile_tmp_dir() -> Result<PathBuf, Error> {
    Ok(compile_tmp_dir_for(&root()?))
}

/// Returns `<main>/.rebyte/tmp/compile` for `root`.
pub fn compile_tmp_dir_for(root: &Path) -> PathBuf {
    tmp_for(root).join("compile")
}

/// Returns `<main>/.rebyte/tmp/call-cwd` (empty sandbox cwd for CLI LLM subprocesses).
pub fn call_cwd_dir() -> Result<PathBuf, Error> {
    Ok(call_cwd_dir_for(&root()?))
}

/// Returns `<main>/.rebyte/tmp/call-cwd` for `root`.
pub fn call_cwd_dir_for(root: &Path) -> PathBuf {
    tmp_for(root).join("call-cwd")
}

/// Returns `<main>/.rebyte/tmp/selftest` for the active repository root.
pub fn selftest_tmp_dir() -> Result<PathBuf, Error> {
    Ok(tmp()?.join("selftest"))
}

/// Returns `<main>/.rebyte/tmp/http` for the active repository root.
pub fn http_tmp_dir() -> Result<PathBuf, Error> {
    Ok(http_tmp_dir_for(&root()?))
}

/// Returns `<main>/.rebyte/tmp/http` for `root`.
pub fn http_tmp_dir_for(root: &Path) -> PathBuf {
    tmp_for(root).join("http")
}

/// Returns the target executable path from machine config for the active repository root.
pub fn executable() -> Result<PathBuf, Error> {
    executable_for(&root()?)
}

/// Returns the target executable path from machine config for `root`.
pub fn executable_for(root: &Path) -> Result<PathBuf, Error> {
    let cfg = config::load_workstation(root)?;
    cfg.executable
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| {
            Error::Message(
                "this clone is not set up: run `rebyte setup` (documentation/runbooks/workstation_setup.md)"
                    .to_string(),
            )
        })
}
