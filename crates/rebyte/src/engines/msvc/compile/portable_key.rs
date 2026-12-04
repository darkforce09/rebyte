//! Portable cross-OS `.obj` cache keys for Linux (Wine) <-> Windows MSVC cache sharing.
//!
//! Unlike the machine-local key in [`super::object_cache`] (which keys on `cl.exe` filesystem
//! `mtime` and host system-include paths), portable keys hash strictly content-derived inputs:
//! pinned toolset version, cached `cl.exe` binary SHA-256, canonically normalized compiler flags
//! (stripping Wine-only switches such as `/cgthreads1`), normalized relative include paths (`/`),
//! and source + transitive local-header content digests.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use sha2::{Digest, Sha256};

use super::super::toolset::compile_arguments::{has_debug_info_flag, split_flag_includes};
use super::super::toolset::{compiler_bin_for, toolset_for};
use super::object_cache::{
    normalize_include_target, parsed_source_file_canonical, resolve_include,
};
use rebyte_core::workspace as paths;

/// Cached `(file_len, mtime, sha256_hex)` for `cl.exe` so the binary is hashed at most once per
/// install while NEVER mixing `mtime` into the portable key itself.
type ClShaCache = HashMap<PathBuf, (u64, Option<SystemTime>, String)>;

/// Computes and memoizes the lowercase hex SHA-256 of the compiler binary at `cl_path`.
///
/// The `(size, mtime)` tuple is used solely to detect local re-installs in memory; the returned
/// digest depends exclusively on the bytes of `cl.exe`, providing identical results on Linux
/// (Wine) and native Windows.
pub fn cl_exe_sha256_cached(cl_path: &Path) -> Option<String> {
    static CACHE: OnceLock<Mutex<ClShaCache>> = OnceLock::new();
    let meta = std::fs::metadata(cl_path).ok()?;
    let len = meta.len();
    let modified = meta.modified().ok();
    let key = cl_path.to_path_buf();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some((cached_len, cached_mod, sha)) =
        cache.lock().unwrap_or_else(|e| e.into_inner()).get(&key)
        && *cached_len == len
        && *cached_mod == modified
    {
        return Some(sha.clone());
    }
    let bytes = std::fs::read(cl_path).ok()?;
    let sha = paths::hex_bytes(&Sha256::digest(&bytes));
    cache
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(key, (len, modified, sha.clone()));
    Some(sha)
}

/// Normalizes compiler flags into a deterministic, cross-OS canonical list:
/// - drops host-specific include search arguments (`/I`, `-I`), output paths (`/Fo`), `/nologo`,
///   `/c`, `/MP*`, and Wine-only `/cgthreads*` switches,
/// - ensures canonical `/Z7` when no explicit CodeView/PDB flag is present, and
/// - sorts and deduplicates tokens so equivalent flag orders hash identically.
pub fn normalize_portable_flags(flags: &str) -> Vec<String> {
    let (kept, _) = split_flag_includes(flags, None);
    let mut out = Vec::with_capacity(kept.len() + 1);
    for raw in kept {
        let canonical = if let Some(rest) = raw.strip_prefix('-') {
            format!("/{rest}")
        } else {
            raw
        };
        let lower = canonical.to_ascii_lowercase();
        if lower == "/nologo"
            || lower == "/c"
            || lower.starts_with("/cgthreads")
            || lower.starts_with("/mp")
            || lower.starts_with("/fo")
        {
            continue;
        }
        out.push(canonical);
    }
    if !has_debug_info_flag(flags) {
        out.push("/Z7".to_string());
    }
    out.sort();
    out.dedup();
    out
}

/// Normalizes a relative or host-prefixed include path into a portable lowercase `/`-separated
/// key segment with any Windows/Wine drive prefix (`C:\`, `Z:\`, `z:/`) stripped.
pub fn normalize_portable_rel_include(path: &str) -> String {
    let trimmed = path.trim();
    let replaced = trimmed.replace('\\', "/");
    let without_drive = strip_drive_prefix(&replaced);
    let mut parts = Vec::new();
    for seg in without_drive.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        parts.push(seg.to_ascii_lowercase());
    }
    parts.join("/")
}

fn strip_drive_prefix(path: &str) -> &str {
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let rest = &path[2..];
        rest.trim_start_matches('/')
    } else {
        path.trim_start_matches('/')
    }
}

/// Computes the deterministic cross-OS SHA-256 portable `.obj` cache key from content-only inputs:
/// `toolset_version`, `cl_exe_sha256`, normalized flags, normalized relative include paths, and
/// the preprocessed or transitive source/header SHA-256.
///
/// Never depends on filesystem `mtime` or host drive prefixes (`Z:\` vs `C:\`).
pub fn portable_obj_cache_key(
    toolset_version: &str,
    cl_exe_sha256: &str,
    normalized_flags: &[String],
    normalized_rel_includes: &[String],
    preprocessed_or_source_sha256: &str,
) -> String {
    let mut flags: Vec<String> = normalized_flags
        .iter()
        .flat_map(|f| normalize_portable_flags(f))
        .collect();
    flags.sort();
    flags.dedup();

    let mut includes: Vec<String> = normalized_rel_includes
        .iter()
        .map(|inc| normalize_portable_rel_include(inc))
        .filter(|inc| !inc.is_empty())
        .collect();
    includes.sort();
    includes.dedup();

    let mut hasher = Sha256::new();
    hasher.update(b"a3-portable-obj-v1\0");
    hasher.update(toolset_version.trim().as_bytes());
    hasher.update(b"\0");
    hasher.update(cl_exe_sha256.trim().to_ascii_lowercase().as_bytes());
    hasher.update(b"\0");
    for flag in &flags {
        hasher.update(b"F:");
        hasher.update(flag.as_bytes());
        hasher.update(b"\0");
    }
    for inc in &includes {
        hasher.update(b"I:");
        hasher.update(inc.as_bytes());
        hasher.update(b"\0");
    }
    hasher.update(b"S:");
    hasher.update(
        preprocessed_or_source_sha256
            .trim()
            .to_ascii_lowercase()
            .as_bytes(),
    );
    hasher.update(b"\0");
    paths::hex_bytes(&hasher.finalize())
}

/// Computes a portable cross-OS `.obj` cache key for `source`, its transitive local `#include`s,
/// external system includes, and `flags`, using explicit `toolset_version` and `cl_exe_sha256`.
///
/// Returns `None` if `source` or a transitive local header cannot be read or contains
/// non-deterministic macros (`__DATE__`, `__TIME__`, `__TIMESTAMP__`, `__FILE__`, or dynamic
/// `#include MACRO`).
pub fn compute_portable_obj_cache_key_with(
    source: &Path,
    includes: &[PathBuf],
    flags: &str,
    toolset_version: &str,
    cl_exe_sha256: &str,
) -> Option<String> {
    let mut visited: HashSet<PathBuf> = HashSet::new();
    let mut seen_raw: HashSet<PathBuf> = HashSet::new();
    seen_raw.insert(source.to_path_buf());
    let root_canonical = std::fs::canonicalize(source).unwrap_or_else(|_| source.to_path_buf());
    visited.insert(root_canonical.clone());

    let mut source_hasher = Sha256::new();
    source_hasher.update(b"a3-portable-tu-v1\0");
    let mut ext_includes: Vec<String> = Vec::new();
    let mut stack: Vec<(String, PathBuf)> = vec![("<source>".to_string(), root_canonical)];

    while let Some((label, canonical)) = stack.pop() {
        let parsed = parsed_source_file_canonical(&canonical)?;
        if parsed.uncacheable {
            return None;
        }
        let portable_digest = portable_content_digest(&canonical, parsed.digest)?;
        let norm_label = if label == "<source>" {
            label
        } else {
            normalize_portable_rel_include(&label)
        };
        source_hasher.update(norm_label.as_bytes());
        source_hasher.update(b"\0");
        source_hasher.update(portable_digest);
        for (quoted, target) in parsed.includes.iter().rev() {
            if let Some(resolved) = resolve_include(&canonical, *quoted, target, includes) {
                if !seen_raw.insert(resolved.clone()) {
                    continue;
                }
                let child_canonical = std::fs::canonicalize(&resolved).unwrap_or(resolved);
                if visited.insert(child_canonical.clone()) {
                    let norm_target = normalize_include_target(target).into_owned();
                    stack.push((norm_target, child_canonical));
                }
            } else {
                let prefix = if *quoted { "q:" } else { "a:" };
                ext_includes.push(format!(
                    "{prefix}{}",
                    normalize_portable_rel_include(target)
                ));
            }
        }
    }

    let source_sha = paths::hex_bytes(&source_hasher.finalize());
    let norm_flags = normalize_portable_flags(flags);
    Some(portable_obj_cache_key(
        toolset_version,
        cl_exe_sha256,
        &norm_flags,
        &ext_includes,
        &source_sha,
    ))
}

/// Computes a CRLF-normalized SHA-256 digest so Linux (`\n`) and Windows (`\r\n`) checkouts
/// of the same C++ source/header produce identical portable keys.
fn portable_content_digest(path: &Path, raw_digest: [u8; 32]) -> Option<[u8; 32]> {
    let bytes = std::fs::read(path).ok()?;
    if !bytes.contains(&b'\r') {
        return Some(raw_digest);
    }
    let mut hasher = Sha256::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' && bytes.get(i + 1) == Some(&b'\n') {
            i += 1;
            continue;
        }
        hasher.update(&bytes[i..i + 1]);
        i += 1;
    }
    Some(hasher.finalize().into())
}

/// Computes the portable cross-OS `.obj` cache key for `source`, `includes`, and `flags` using the
/// workspace's pinned MSVC toolset version and cached `cl.exe` binary SHA-256.
pub fn compute_portable_obj_cache_key(
    source: &Path,
    includes: &[PathBuf],
    flags: &str,
) -> Option<String> {
    let root = paths::root().ok()?;
    let toolset = toolset_for(&root);
    let cl_path = compiler_bin_for(&root).join("cl.exe");
    let cl_sha = cl_exe_sha256_cached(&cl_path)?;
    let engine = paths::engine_dir(&root);
    let (_, flag_includes) = split_flag_includes(flags, Some(&engine));
    let mut all_includes = includes.to_vec();
    all_includes.extend(flag_includes);
    compute_portable_obj_cache_key_with(source, &all_includes, flags, &toolset, &cl_sha)
}
