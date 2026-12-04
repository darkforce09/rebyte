//! Reads the current Git branch name and HEAD commit hash from a checkout, supporting
//! linked worktrees (`commondir`), `packed-refs`, and Linux container mount aliases.

use std::path::{Path, PathBuf};

/// Resolves `(branch, commit_sha)` from `checkout/.git`, returning empty strings if unavailable.
pub fn read_git_head_summary(checkout: &Path) -> (String, String) {
    let Some(git_dir) = resolve_git_dir(checkout) else {
        return (String::new(), String::new());
    };
    let Ok(head) = std::fs::read_to_string(git_dir.join("HEAD")) else {
        return (String::new(), String::new());
    };
    let trimmed = head.trim();
    if let Some(rest) = trimmed.strip_prefix("ref:") {
        let ref_path = rest.trim();
        if ref_path.is_empty() {
            return (String::new(), String::new());
        }
        let branch = ref_path
            .strip_prefix("refs/heads/")
            .unwrap_or(ref_path)
            .to_string();
        let common_dir = resolve_common_dir(&git_dir);
        let sha = resolve_ref_sha(&git_dir, &common_dir, ref_path).unwrap_or_default();
        (branch, sha)
    } else {
        (String::new(), trimmed.to_string())
    }
}

fn resolve_git_dir(checkout: &Path) -> Option<PathBuf> {
    let git_entry = checkout.join(".git");
    if git_entry.is_dir() {
        return Some(git_entry);
    }
    if !git_entry.is_file() {
        return None;
    }
    let text = std::fs::read_to_string(&git_entry).ok()?;
    let raw = text
        .lines()
        .find(|line| !line.trim().is_empty())
        .and_then(|line| line.trim().strip_prefix("gitdir:"))
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    let p = PathBuf::from(raw);
    let joined = if p.is_absolute() { p } else { checkout.join(p) };
    Some(normalize_container_mount_path(&joined))
}

fn resolve_common_dir(git_dir: &Path) -> PathBuf {
    let Ok(raw) = std::fs::read_to_string(git_dir.join("commondir")) else {
        return git_dir.to_path_buf();
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return git_dir.to_path_buf();
    }
    let p = PathBuf::from(trimmed);
    let resolved = if p.is_absolute() { p } else { git_dir.join(p) };
    normalize_container_mount_path(&resolved)
}

fn resolve_ref_sha(git_dir: &Path, common_dir: &Path, ref_path: &str) -> Option<String> {
    if let Some(sha) = read_loose_ref(&git_dir.join(ref_path)) {
        return Some(sha);
    }
    if common_dir != git_dir
        && let Some(sha) = read_loose_ref(&common_dir.join(ref_path))
    {
        return Some(sha);
    }
    let packed = std::fs::read_to_string(common_dir.join("packed-refs")).ok()?;
    for raw_line in packed.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('^') {
            continue;
        }
        let mut parts = line.split_whitespace();
        if let (Some(sha), Some(name)) = (parts.next(), parts.next())
            && name == ref_path
        {
            return Some(sha.to_string());
        }
    }
    None
}

fn read_loose_ref(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Normalizes cross-container Linux mount aliases (`/run/host/`, `/var/home/` <-> `/home/`,
/// `/run/media/` <-> `/media/`) when resolving `.git` gitdir/commondir paths.
pub(super) fn normalize_container_mount_path(path: &Path) -> PathBuf {
    if path.exists() {
        return path.to_path_buf();
    }
    let raw = path.to_string_lossy();
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(stripped) = raw.strip_prefix("/run/host/") {
        candidates.push(PathBuf::from(format!("/{stripped}")));
    } else if raw.starts_with('/') {
        candidates.push(PathBuf::from(format!("/run/host{raw}")));
    }

    let mut bases = candidates.clone();
    bases.insert(0, path.to_path_buf());
    for base in bases {
        let s = base.to_string_lossy();
        for (from, to) in [
            ("/var/home/", "/home/"),
            ("/home/", "/var/home/"),
            ("/run/media/", "/media/"),
            ("/media/", "/run/media/"),
        ] {
            if let Some(rest) = s.strip_prefix(from) {
                let swapped = format!("{to}{rest}");
                candidates.push(PathBuf::from(&swapped));
                if swapped.starts_with('/') && !swapped.starts_with("/run/host/") {
                    candidates.push(PathBuf::from(format!("/run/host{swapped}")));
                }
            }
        }
    }

    for cand in candidates {
        if cand.exists() {
            return cand;
        }
    }
    path.to_path_buf()
}
