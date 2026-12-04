//! Content-addressed `.obj` cache keys, transitive `#include` scanning, and batch partitioning.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

use super::super::toolset::compile_arguments::{msvc_system_include_dirs, split_flag_includes};
use rebyte_core::workspace as paths;

const MAX_PARSED_SOURCE_CACHE: usize = 8192;

#[derive(Debug)]
pub(super) struct ParsedSourceFile {
    pub(super) digest: [u8; 32],
    pub(super) includes: Vec<(bool, String)>,
    pub(super) uncacheable: bool,
}

struct CachedParsedFile {
    len: u64,
    modified: Option<SystemTime>,
    parsed: Arc<ParsedSourceFile>,
    last_used: u64,
}

pub(in crate::engines::msvc) struct ParsedSourceCache {
    entries: HashMap<PathBuf, CachedParsedFile>,
    tick: u64,
    cap: usize,
}

impl ParsedSourceCache {
    pub(in crate::engines::msvc) fn new(cap: usize) -> Self {
        Self {
            entries: HashMap::new(),
            tick: 0,
            cap: cap.max(1),
        }
    }

    fn next_tick(&mut self) -> u64 {
        self.tick = self.tick.wrapping_add(1);
        self.tick
    }

    fn get(
        &mut self,
        canonical: &Path,
        len: u64,
        modified: Option<SystemTime>,
    ) -> Option<Arc<ParsedSourceFile>> {
        let hit = self
            .entries
            .get(canonical)
            .is_some_and(|e| e.len == len && e.modified == modified);
        if !hit {
            return None;
        }
        let tick = self.next_tick();
        let entry = self.entries.get_mut(canonical)?;
        entry.last_used = tick;
        Some(Arc::clone(&entry.parsed))
    }

    fn insert(
        &mut self,
        canonical: PathBuf,
        len: u64,
        modified: Option<SystemTime>,
        parsed: Arc<ParsedSourceFile>,
    ) -> Arc<ParsedSourceFile> {
        let tick = self.next_tick();
        if let Some(existing) = self.entries.get_mut(&canonical) {
            existing.last_used = tick;
            if existing.len == len && existing.modified == modified {
                return Arc::clone(&existing.parsed);
            }
            existing.len = len;
            existing.modified = modified;
            existing.parsed = Arc::clone(&parsed);
            return parsed;
        }
        if self.entries.len() >= self.cap {
            self.evict_oldest_quarter();
        }
        self.entries.insert(
            canonical,
            CachedParsedFile {
                len,
                modified,
                parsed: Arc::clone(&parsed),
                last_used: tick,
            },
        );
        parsed
    }

    fn evict_oldest_quarter(&mut self) {
        let len = self.entries.len();
        if len == 0 {
            return;
        }
        let evict_count = (len / 4).max(1);
        let mut stamps: Vec<u64> = self.entries.values().map(|e| e.last_used).collect();
        let pivot = evict_count.min(stamps.len() - 1);
        let (_, &mut cutoff, _) = stamps.select_nth_unstable(pivot);
        self.entries.retain(|_, e| e.last_used >= cutoff);
        if self.entries.len() >= self.cap
            && let Some(key) = self.entries.keys().next().cloned()
        {
            self.entries.remove(&key);
        }
    }

    #[cfg(test)]
    pub(in crate::engines::msvc) fn len(&self) -> usize {
        self.entries.len()
    }

    #[cfg(test)]
    pub(in crate::engines::msvc) fn contains(&self, canonical: &Path) -> bool {
        self.entries.contains_key(canonical)
    }

    #[cfg(test)]
    pub(in crate::engines::msvc) fn touch_for_test(&mut self, canonical: &Path, len: u64) -> bool {
        self.get(canonical, len, None).is_some()
    }

    #[cfg(test)]
    pub(in crate::engines::msvc) fn insert_dummy_for_test(&mut self, canonical: PathBuf, len: u64) {
        let parsed = Arc::new(ParsedSourceFile {
            digest: [0u8; 32],
            includes: Vec::new(),
            uncacheable: false,
        });
        let _ = self.insert(canonical, len, None, parsed);
    }
}

pub(in crate::engines::msvc) fn normalize_include_target(target: &str) -> Cow<'_, str> {
    if target.contains('\\') {
        Cow::Owned(target.replace('\\', "/"))
    } else {
        Cow::Borrowed(target)
    }
}

fn parse_include_directive(line: &str) -> Option<Result<(bool, String), ()>> {
    let trimmed = line.trim_start();
    let rest = trimmed.strip_prefix('#')?.trim_start();
    let rest = rest.strip_prefix("include")?;
    if rest.is_empty()
        || !rest
            .as_bytes()
            .first()
            .is_some_and(|b| b.is_ascii_whitespace() || *b == b'"' || *b == b'<')
    {
        return None;
    }
    let arg = rest.trim_start();
    if let Some(after) = arg.strip_prefix('"') {
        let end = after.find('"')?;
        return Some(Ok((true, after[..end].to_string())));
    }
    if let Some(after) = arg.strip_prefix('<') {
        let end = after.find('>')?;
        return Some(Ok((false, after[..end].to_string())));
    }
    // Non-literal include such as `#include MACRO` cannot be resolved statically.
    Some(Err(()))
}

fn is_ephemeral_trial_path(path: &Path) -> bool {
    let mut prev_rebyte = false;
    path.components().any(|c| {
        let hit = prev_rebyte && c.as_os_str() == "trials";
        prev_rebyte = c.as_os_str() == ".rebyte";
        hit
    })
}

pub(super) fn parsed_source_file_canonical(canonical: &Path) -> Option<Arc<ParsedSourceFile>> {
    static CACHE: OnceLock<Mutex<ParsedSourceCache>> = OnceLock::new();
    let ephemeral = is_ephemeral_trial_path(canonical);
    let cache = CACHE.get_or_init(|| Mutex::new(ParsedSourceCache::new(MAX_PARSED_SOURCE_CACHE)));
    let (len, modified) = if ephemeral {
        (0, None)
    } else {
        let meta = std::fs::metadata(canonical).ok()?;
        let (len, modified) = (meta.len(), meta.modified().ok());
        if let Some(hit) = cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(canonical, len, modified)
        {
            return Some(hit);
        }
        (len, modified)
    };
    let bytes = std::fs::read(canonical).ok()?;
    let digest: [u8; 32] = Sha256::digest(&bytes).into();
    let text = String::from_utf8_lossy(&bytes);
    let mut uncacheable = ["__DATE__", "__TIME__", "__TIMESTAMP__", "__FILE__"]
        .iter()
        .any(|m| text.contains(m));
    let mut includes = Vec::new();
    for line in text.lines() {
        match parse_include_directive(line) {
            Some(Ok(inc)) => includes.push(inc),
            Some(Err(())) => {
                uncacheable = true;
                break;
            }
            None => {}
        }
    }
    let entry = Arc::new(ParsedSourceFile {
        digest,
        includes,
        uncacheable,
    });
    if ephemeral {
        return Some(entry);
    }
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    Some(guard.insert(canonical.to_path_buf(), len, modified, entry))
}

pub(super) fn resolve_include(
    from_file: &Path,
    quoted: bool,
    target: &str,
    includes: &[PathBuf],
) -> Option<PathBuf> {
    let normalized = normalize_include_target(target);
    let rel = Path::new(normalized.as_ref());
    if quoted && let Some(parent) = from_file.parent() {
        let local = parent.join(rel);
        if local.is_file() {
            return Some(local);
        }
    }
    for dir in includes {
        let candidate = dir.join(rel);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Returns all files transitively `#include`d by `source` (canonicalized) or `None`
/// if any include cannot be resolved statically inside `includes`.
pub fn transitive_includes(source: &Path, includes: &[PathBuf]) -> Option<Vec<PathBuf>> {
    let mut visited: HashSet<PathBuf> = HashSet::new();
    let mut seen_raw: HashSet<PathBuf> = HashSet::new();
    let mut ordered: Vec<PathBuf> = Vec::new();
    seen_raw.insert(source.to_path_buf());
    let root_canonical = std::fs::canonicalize(source).unwrap_or_else(|_| source.to_path_buf());
    visited.insert(root_canonical.clone());
    let mut stack: Vec<PathBuf> = vec![root_canonical];
    while let Some(file) = stack.pop() {
        let parsed = parsed_source_file_canonical(&file)?;
        if parsed.uncacheable {
            return None;
        }
        for (quoted, target) in parsed.includes.iter().rev() {
            let resolved = resolve_include(&file, *quoted, target, includes)?;
            if !seen_raw.insert(resolved.clone()) {
                continue;
            }
            let canonical = std::fs::canonicalize(&resolved).unwrap_or(resolved);
            if visited.insert(canonical.clone()) {
                ordered.push(canonical.clone());
                stack.push(canonical);
            }
        }
    }
    Some(ordered)
}

/// Returns the cached size-and-mtime stamp of the pinned `cl.exe` binary.
pub(in crate::engines::msvc) fn compiler_stamp() -> Option<String> {
    static STAMP: OnceLock<Option<String>> = OnceLock::new();
    STAMP
        .get_or_init(|| {
            let cl = super::super::toolset::compiler_bin().ok()?.join("cl.exe");
            let meta = std::fs::metadata(&cl).ok()?;
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            Some(format!("{}:{}", meta.len(), mtime))
        })
        .clone()
}

/// Returns the cached semicolon-joined stamp of the system MSVC/SDK include folders.
pub(in crate::engines::msvc) fn system_include_stamp() -> String {
    static STAMP: OnceLock<String> = OnceLock::new();
    STAMP
        .get_or_init(|| {
            msvc_system_include_dirs()
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join(";")
        })
        .clone()
}

/// Computes the SHA-256 object cache key for `source`, its transitive includes, and `flags`.
pub(in crate::engines::msvc) fn obj_cache_key_inner(
    source: &Path,
    includes: &[PathBuf],
    flags: &str,
    compiler_tag: &str,
    sys_stamp: Option<&str>,
) -> Option<String> {
    let mut hasher = Sha256::new();
    hasher.update(b"a3-obj-cache-v2-z7\0");
    hasher.update(compiler_tag.as_bytes());
    hasher.update(b"\0");
    hasher.update(flags.as_bytes());
    hasher.update(b"\0");

    let mut visited: HashSet<PathBuf> = HashSet::new();
    let mut seen_raw: HashSet<PathBuf> = HashSet::new();
    seen_raw.insert(source.to_path_buf());
    let root_canonical = std::fs::canonicalize(source).unwrap_or_else(|_| source.to_path_buf());
    visited.insert(root_canonical.clone());
    let mut stack: Vec<(String, PathBuf)> = vec![("<source>".to_string(), root_canonical)];
    let mut hashed_sys_stamp = false;
    while let Some((label, canonical)) = stack.pop() {
        let parsed = parsed_source_file_canonical(&canonical)?;
        if parsed.uncacheable {
            return None;
        }
        hasher.update(label.as_bytes());
        hasher.update(b"\0");
        hasher.update(parsed.digest);
        for (quoted, target) in parsed.includes.iter().rev() {
            if let Some(resolved) = resolve_include(&canonical, *quoted, target, includes) {
                if !seen_raw.insert(resolved.clone()) {
                    continue;
                }
                let child_canonical = std::fs::canonicalize(&resolved).unwrap_or(resolved);
                if visited.insert(child_canonical.clone()) {
                    stack.push((target.clone(), child_canonical));
                }
            } else {
                let stamp = sys_stamp?;
                if !hashed_sys_stamp {
                    hasher.update(b"<sys-inc-stamp>\0");
                    hasher.update(stamp.as_bytes());
                    hasher.update(b"\0");
                    hashed_sys_stamp = true;
                }
                let normalized = normalize_include_target(target);
                hasher.update(if *quoted { b"<ext-q>\0" } else { b"<ext-a>\0" });
                hasher.update(normalized.to_ascii_lowercase().as_bytes());
                hasher.update(b"\0");
            }
        }
    }
    Some(paths::hex_bytes(&hasher.finalize()))
}

/// Content-addressed `.obj` cache key over an explicit `compiler_tag`, `flags`, `source`, and
/// every transitively `#include`d header. Returns `None` if any include is external or dynamic.
pub fn obj_cache_key_with(
    source: &Path,
    includes: &[PathBuf],
    flags: &str,
    compiler_tag: &str,
) -> Option<String> {
    obj_cache_key_inner(source, includes, flags, compiler_tag, None)
}

/// Computes the `.obj` cache key for `source`, `includes`, and `flags` using the pinned compiler.
pub fn obj_cache_key(source: &Path, includes: &[PathBuf], flags: &str) -> Option<String> {
    let stamp = compiler_stamp()?;
    let engine = paths::root().ok().map(|root| paths::engine_dir(&root));
    let (_, flag_includes) = split_flag_includes(flags, engine.as_deref());
    let mut all_includes = includes.to_vec();
    all_includes.extend(flag_includes);
    let sys_stamp = system_include_stamp();
    let sys_opt = (!sys_stamp.is_empty()).then_some(sys_stamp.as_str());
    obj_cache_key_inner(source, &all_includes, flags, &stamp, sys_opt)
}

/// Returns the on-disk `.obj` cache path under `.rebyte/cache/objs/` for `key`.
pub fn obj_cache_path(key: &str) -> Result<PathBuf, crate::Error> {
    Ok(paths::obj_cache_dir()?
        .join(&key[..2])
        .join(format!("{key}.obj")))
}

/// Atomically stores `src_obj` into the object cache under `key`.
pub(in crate::engines::msvc) fn store_obj_cache(src_obj: &Path, key: &str) {
    static TMP_SEQ: AtomicU64 = AtomicU64::new(0);
    let Ok(dest) = obj_cache_path(key) else {
        return;
    };
    if dest.is_file() {
        return;
    }
    if let Some(parent) = dest.parent()
        && std::fs::create_dir_all(parent).is_err()
    {
        return;
    }
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = dest.with_extension(format!("{}.{}.tmp", std::process::id(), seq));
    if std::fs::copy(src_obj, &tmp).is_ok() {
        if std::fs::rename(&tmp, &dest).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    } else {
        let _ = std::fs::remove_file(&tmp);
    }
}

type StemBatch<T> = (HashSet<String>, Vec<(PathBuf, T)>);

/// Splits `(source, extra)` items into batches of at most `max_batch` where no two files
/// in the same batch share a case-insensitive filename stem (so `cl.exe /Fo<dir>\`
/// never collides on `<stem>.obj`).
pub fn partition_stem_unique_batches<T>(
    items: Vec<(PathBuf, T)>,
    max_batch: usize,
) -> Vec<Vec<(PathBuf, T)>> {
    let cap = max_batch.max(1);
    let mut batches: Vec<StemBatch<T>> = Vec::new();
    for (path, extra) in items {
        let stem = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        let target = batches
            .iter_mut()
            .find(|(stems, group)| group.len() < cap && !stems.contains(&stem));
        if let Some((stems, group)) = target {
            stems.insert(stem);
            group.push((path, extra));
        } else {
            let mut stems = HashSet::with_capacity(cap);
            stems.insert(stem);
            let mut group = Vec::with_capacity(cap);
            group.push((path, extra));
            batches.push((stems, group));
        }
    }
    batches.into_iter().map(|(_, group)| group).collect()
}

/// Quotes one argument for an MSVC `@args.rsp` response file using Windows command-line rules.
pub(in crate::engines::msvc) fn quote_rsp_arg(arg: &str) -> String {
    let needs_quotes = arg.is_empty() || arg.bytes().any(|b| b.is_ascii_whitespace() || b == b'"');
    if !needs_quotes {
        return arg.to_string();
    }
    let mut out = String::with_capacity(arg.len() + 4);
    out.push('"');
    let mut backslashes = 0usize;
    for ch in arg.chars() {
        if ch == '\\' {
            backslashes += 1;
        } else if ch == '"' {
            for _ in 0..(backslashes * 2 + 1) {
                out.push('\\');
            }
            out.push('"');
            backslashes = 0;
        } else {
            for _ in 0..backslashes {
                out.push('\\');
            }
            backslashes = 0;
            out.push(ch);
        }
    }
    for _ in 0..(backslashes * 2) {
        out.push('\\');
    }
    out.push('"');
    out
}
