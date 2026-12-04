//! Daemon socket, lock, log, and pipe paths plus running-executable build identity.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::{Error, workspace};

/// Maximum Unix domain socket path length (in bytes) safely below Linux `SUN_LEN` (108)
/// and macOS `SUN_LEN` (104), reserving space for the trailing NUL terminator.
pub const MAX_UNIX_SOCK_PATH_BYTES: usize = 104;

/// Metadata JSON stored inside `<main>/.rebyte/run/daemon.lock` while `rebyte daemon` holds the OS lock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppLockInfo {
    pub pid: u32,
    pub boot_id: String,
    pub build_id: String,
    pub version: String,
    pub protocol: u32,
}

/// Returns `<main>/.rebyte/run/daemon.sock`.
pub fn app_sock_path_for(root: &Path) -> PathBuf {
    workspace::run_dir_for(root).join("daemon.sock")
}

/// Returns `<main>/.rebyte/run/daemon.lock`.
pub fn app_lock_path_for(root: &Path) -> PathBuf {
    workspace::run_dir_for(root).join("daemon.lock")
}

/// Returns the legacy nested `<main>/.workstation/rebyte/run/daemon.lock` path checked before DB migration.
pub fn legacy_rebyte_app_lock_path_for(root: &Path) -> PathBuf {
    workspace::legacy_workstation_for(root)
        .join("rebyte")
        .join("run")
        .join("daemon.lock")
}

/// Returns the legacy flat `<main>/.workstation/daemon.lock` path checked before DB migration.
pub fn legacy_app_lock_path_for(root: &Path) -> PathBuf {
    workspace::legacy_workstation_for(root).join("daemon.lock")
}

/// Returns `<main>/.rebyte/run/daemon.start.lock`.
pub fn app_start_lock_path_for(root: &Path) -> PathBuf {
    workspace::run_dir_for(root).join("daemon.start.lock")
}

/// Returns `<main>/.rebyte/run/migrate.lock` used to serialize one-time DB migration.
pub fn migrate_lock_path_for(root: &Path) -> PathBuf {
    workspace::run_dir_for(root).join("migrate.lock")
}

/// Returns `<main>/.rebyte/logs/daemon.log`.
pub fn app_log_path_for(root: &Path) -> PathBuf {
    workspace::logs_dir_for(root).join("daemon.log")
}

/// Stable 16-hex-char identifier derived from the canonical `main_checkout` path
/// (used for Windows named pipes and Linux systemd scope unit names).
pub fn app_unit_hash(root: &Path) -> String {
    let main = workspace::resolve_path(&workspace::main_checkout(root));
    let mut digest = Sha256::new();
    digest.update(main.to_string_lossy().as_bytes());
    let hex = workspace::hex_bytes(&digest.finalize());
    hex[..16].to_string()
}

/// Windows named pipe path (`\\.\pipe\rebyte-daemon-<sha256_16_of_main_checkout>`).
pub fn app_pipe_name_for(root: &Path) -> String {
    format!(r"\\.\pipe\rebyte-daemon-{}", app_unit_hash(root))
}

/// Linux kernel boot UUID (`/proc/sys/kernel/random/boot_id`), or empty on non-Linux hosts.
pub fn boot_id() -> String {
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/sys/kernel/random/boot_id")
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    }
    #[cfg(not(target_os = "linux"))]
    {
        String::new()
    }
}

/// Cached SHA-256 hex digest of the running `rebyte` executable (`build_id` for `hello` handshake).
pub fn current_exe_build_id() -> Result<String, Error> {
    static BUILD_ID: OnceLock<String> = OnceLock::new();
    if let Some(id) = BUILD_ID.get() {
        return Ok(id.clone());
    }
    if let Some(override_id) = crate::resources::config::env().test_build_id {
        return Ok(override_id.trim().to_string());
    }
    let exe = std::env::current_exe()
        .map_err(|e| Error::Message(format!("locating current executable: {e}")))?;
    let hash = workspace::sha256_file(&exe)?;
    let _ = BUILD_ID.set(hash.clone());
    Ok(hash)
}
