//! Exclusive daemon instance lock (`daemon.lock`) and startup coordination lock (`daemon.start.lock`).

use std::fs::{File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use super::daemon_files::{AppLockInfo, app_lock_path_for, app_start_lock_path_for, boot_id};
use super::protocol::PROTOCOL_VERSION;
use crate::Error;

/// Exclusive OS advisory lock held by the single running `rebyte daemon` instance (`daemon.lock`).
pub struct AppLockGuard {
    file: File,
    path: PathBuf,
}

impl AppLockGuard {
    /// Tries to acquire `<main>/.rebyte/run/daemon.lock` exclusively without blocking.
    /// Returns `Ok(None)` if another live `rebyte daemon` currently holds the lock.
    pub fn try_acquire(main_checkout: &Path, build_id: &str) -> Result<Option<Self>, Error> {
        let path = app_lock_path_for(main_checkout);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|source| Error::FileIo {
                path: path.clone(),
                source,
            })?;
        match file.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => return Ok(None),
            Err(std::fs::TryLockError::Error(source)) => {
                return Err(Error::FileIo { path, source });
            }
        }
        let info = AppLockInfo {
            pid: std::process::id(),
            boot_id: boot_id(),
            build_id: build_id.to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            protocol: PROTOCOL_VERSION,
        };
        let payload = serde_json::to_string(&info)? + "\n";
        file.seek(SeekFrom::Start(0))?;
        file.write_all(payload.as_bytes())?;
        file.set_len(payload.len() as u64)?;
        file.sync_all()?;
        Ok(Some(Self { file, path }))
    }

    /// Returns the filesystem path to the locked `daemon.lock` file.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for AppLockGuard {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

/// Returns `true` if another process currently holds an OS advisory lock on `daemon.lock`.
pub fn is_app_lock_held(path: &Path) -> bool {
    let Ok(file) = OpenOptions::new().read(true).write(true).open(path) else {
        return false;
    };
    match file.try_lock() {
        Ok(()) => {
            let _ = file.unlock();
            false
        }
        Err(std::fs::TryLockError::WouldBlock) => true,
        Err(_) => false,
    }
}

/// Reads metadata JSON from `daemon.lock` if present and valid.
pub fn read_app_lock_info(path: &Path) -> Option<AppLockInfo> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(text.trim()).ok()
}

/// Blocking startup coordination lock (`daemon.start.lock`) held only while spawning/waiting
/// on a headless `rebyte app` or coordinating an idle `build_id` restart.
pub struct StartLockGuard {
    file: File,
}

impl StartLockGuard {
    /// Blocks until `<main>/.rebyte/run/daemon.start.lock` is acquired exclusively.
    pub fn acquire(main_checkout: &Path) -> Result<Self, Error> {
        let path = app_start_lock_path_for(main_checkout);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|source| Error::FileIo {
                path: path.clone(),
                source,
            })?;
        file.lock()
            .map_err(|source| Error::FileIo { path, source })?;
        Ok(Self { file })
    }
}

impl Drop for StartLockGuard {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}
