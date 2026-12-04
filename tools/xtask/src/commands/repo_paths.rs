//! Minimal repository-root and workstation path helpers for `xtask`.
//!
//! Kept self-contained using only `std` so `tools/xtask` has zero dependencies on `/crates/`.

use std::path::{Path, PathBuf};

/// Tracked marker file placed at the root of every checkout and linked worktree.
pub(crate) const ROOT_MARKER: &str = ".repository_root";

/// Resolves the repository root: the nearest ancestor of the current working directory
/// (or, failing that, of the executable) containing `.repository_root`.
pub(crate) fn root() -> Result<PathBuf, String> {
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
    Err(format!(
        "could not find the repository root (no ancestor holds {ROOT_MARKER})"
    ))
}

/// Walks upward from `start` until an ancestor contains `.repository_root`.
pub(crate) fn find_root(start: &Path) -> Option<PathBuf> {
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

/// Resolves the main checkout for `root`: a linked worktree (whose `.git` is a file
/// pointing into `<main>/.git/worktrees/<name>`) shares its main checkout's `.rebyte/`.
pub(crate) fn main_checkout(root: &Path) -> PathBuf {
    let marker = root.join(".git");
    if marker.is_file()
        && let Ok(text) = std::fs::read_to_string(&marker)
        && let Some((_, raw_gitdir)) = text.split_once(':')
    {
        let raw_path = PathBuf::from(raw_gitdir.trim());
        let gitdir = if raw_path.is_absolute() {
            raw_path
        } else {
            root.join(raw_path)
        };
        let normalized = std::fs::canonicalize(&gitdir).unwrap_or(gitdir);
        if normalized
            .parent()
            .is_some_and(|parent| parent.file_name().is_some_and(|name| name == "worktrees"))
            && let Some(main) = normalized.ancestors().nth(3)
        {
            return main.to_path_buf();
        }
    }
    root.to_path_buf()
}

pub(crate) fn rebyte_dir_for(root: &Path) -> PathBuf {
    main_checkout(root).join(".rebyte")
}

pub(crate) fn bin_dir_for(root: &Path) -> PathBuf {
    rebyte_dir_for(root).join("bin")
}

#[cfg(target_os = "linux")]
pub(crate) fn which(program: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(program);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}
