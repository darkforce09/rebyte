//! Main checkout discovery, worktree session naming, and `.worktrees/` checkout resolution.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, RwLock};

use super::{ROOT_MARKER, resolve_path};
use crate::Error;

const MAX_CACHED_CHECKOUTS: usize = 1024;

#[derive(Debug)]
struct CheckoutMeta {
    main_checkout: PathBuf,
    worktree_name: String,
}

static CHECKOUT_CACHE: OnceLock<RwLock<HashMap<PathBuf, Arc<CheckoutMeta>>>> = OnceLock::new();

fn checkout_cache() -> &'static RwLock<HashMap<PathBuf, Arc<CheckoutMeta>>> {
    CHECKOUT_CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

fn checkout_meta(root: &Path) -> Arc<CheckoutMeta> {
    {
        let guard = checkout_cache()
            .read()
            .unwrap_or_else(|err| err.into_inner());
        if let Some(cached) = guard.get(root) {
            return Arc::clone(cached);
        }
    }
    let (meta, cacheable) = compute_checkout_meta(root);
    let arc = Arc::new(meta);
    if cacheable {
        let mut guard = checkout_cache()
            .write()
            .unwrap_or_else(|err| err.into_inner());
        if guard.len() < MAX_CACHED_CHECKOUTS {
            guard
                .entry(root.to_path_buf())
                .or_insert_with(|| Arc::clone(&arc));
        }
    }
    arc
}

/// Computes `(CheckoutMeta, cacheable)` by reading `root/.git` at most once.
/// Directories without any `.git` marker are not cached so test temp dirs initialized in
/// stages observe newly created `.git` markers without stale cache entries.
fn compute_checkout_meta(root: &Path) -> (CheckoutMeta, bool) {
    let marker = root.join(".git");
    if marker.is_file() {
        if let Ok(text) = std::fs::read_to_string(&marker)
            && let Some((_, raw_gitdir)) = text.split_once(':')
        {
            let raw = PathBuf::from(raw_gitdir.trim());
            let joined = if raw.is_absolute() {
                raw
            } else {
                root.join(raw)
            };
            let gitdir = normalize_container_mount_path(&joined);
            let is_linked_worktree = gitdir
                .parent()
                .is_some_and(|parent| parent.file_name().is_some_and(|name| name == "worktrees"));
            if is_linked_worktree {
                let main = gitdir
                    .ancestors()
                    .nth(3)
                    .map(normalize_container_mount_path)
                    .unwrap_or_else(|| root.to_path_buf());
                let worktree_name = gitdir
                    .file_name()
                    .and_then(|n| n.to_str())
                    .filter(|n| !n.is_empty())
                    .map(str::to_string)
                    .or_else(|| {
                        if resolve_path(root) != resolve_path(&main) {
                            root.file_name()
                                .and_then(|n| n.to_str())
                                .filter(|n| !n.is_empty())
                                .map(str::to_string)
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| "main".to_string());
                return (
                    CheckoutMeta {
                        main_checkout: main,
                        worktree_name,
                    },
                    true,
                );
            }
        }
        return (
            CheckoutMeta {
                main_checkout: root.to_path_buf(),
                worktree_name: "main".to_string(),
            },
            true,
        );
    }

    let cacheable = marker.is_dir();
    (
        CheckoutMeta {
            main_checkout: root.to_path_buf(),
            worktree_name: "main".to_string(),
        },
        cacheable,
    )
}

/// Returns the main checkout for a repository root; linked worktrees share its `.rebyte/`.
pub fn main_checkout(root: &Path) -> PathBuf {
    checkout_meta(root).main_checkout.clone()
}

/// Returns the canonical worktree session name (`"main"` or linked worktree name) for `root`.
pub fn worktree_name_for(root: &Path) -> String {
    checkout_meta(root).worktree_name.clone()
}

/// Resolves `"main"` or a `.worktrees/<name>` checkout under `main_checkout`, failing closed if invalid.
pub fn resolve_worktree_checkout(main_checkout: &Path, worktree: &str) -> Result<PathBuf, Error> {
    if worktree == "main" {
        let resolved = resolve_path(main_checkout);
        if !resolved.join(ROOT_MARKER).is_file() {
            return Err(Error::Message(format!(
                "main checkout {} is missing {}",
                resolved.display(),
                ROOT_MARKER
            )));
        }
        return Ok(resolved);
    }
    if !is_valid_worktree_segment(worktree) {
        return Err(Error::Message(format!(
            "invalid worktree name `{worktree}`: must be `main` or a single segment under `.worktrees/<name>`"
        )));
    }
    let candidate = main_checkout.join(".worktrees").join(worktree);
    if !candidate.is_dir() || !candidate.join(ROOT_MARKER).is_file() {
        return Err(Error::Message(format!(
            "worktree `{worktree}` not found at {} (Law 4 requires linked worktrees under `.worktrees/<name>`)",
            candidate.display()
        )));
    }
    Ok(resolve_path(&candidate))
}

/// Returns `true` if `name` is a single safe path segment for `.worktrees/<name>`.
pub fn is_valid_worktree_segment(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains('\0')
        && !name.contains(':')
}

/// Normalizes cross-container Linux mount aliases (`/run/host/`, `/var/home/` <-> `/home/`,
/// `/media/` <-> `/run/media/`) when resolving a linked worktree's `.git` gitdir path.
fn normalize_container_mount_path(path: &Path) -> PathBuf {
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
    let mut expanded = candidates.clone();
    expanded.insert(0, path.to_path_buf());
    for base in expanded {
        let s = base.to_string_lossy();
        for (from, to) in [
            ("/var/home/", "/home/"),
            ("/home/", "/var/home/"),
            ("/run/media/", "/media/"),
            ("/media/", "/run/media/"),
        ] {
            if let Some(rest) = s.strip_prefix(from) {
                candidates.push(PathBuf::from(format!("{to}{rest}")));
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
