//! Repository root discovery from the active job context, cached working directory, or executable.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::ROOT_MARKER;
use crate::Error;

static DISCOVERED_ROOT: OnceLock<PathBuf> = OnceLock::new();

fn discover_from_env() -> Result<PathBuf, Error> {
    if let Ok(cwd) = std::env::current_dir()
        && let Some(found) = find_root(&cwd)
    {
        return Ok(found);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(found) = find_root(&exe)
    {
        return Ok(found);
    }
    Err(Error::Message(format!(
        "could not find the repository root (no ancestor holds {ROOT_MARKER})"
    )))
}

/// Returns the repository root: the active job's checkout root, or the cached nearest
/// ancestor of the working directory or executable holding `.repository_root`.
pub fn root() -> Result<PathBuf, Error> {
    if let Some(active) = crate::job_context::current_root() {
        return Ok(active);
    }
    if let Some(cached) = DISCOVERED_ROOT.get() {
        return Ok(cached.clone());
    }
    let found = discover_from_env()?;
    let _ = DISCOVERED_ROOT.set(found.clone());
    Ok(found)
}

/// Walks upward from `start` until an ancestor contains `.repository_root`.
pub fn find_root(start: &Path) -> Option<PathBuf> {
    let mut dir = if start.is_file() {
        start.parent()?.to_path_buf()
    } else {
        start.to_path_buf()
    };
    loop {
        if dir.join(ROOT_MARKER).is_file() {
            return Some(dir);
        }
        if !dir.pop() {
            return None;
        }
    }
}
