//! Demangles MSVC-decorated C++ symbols via `undname.exe`, cached in memory and in `rebyte.db`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use super::super::wine::run_tool::run_tool;
use rebyte_core::{db_access as store, workspace as paths};

struct DbUndnameCache {
    loaded: AtomicBool,
    load_lock: Mutex<()>,
    known: RwLock<HashMap<String, String>>,
    resolve_lock: Mutex<()>,
}

static UNDNAME_CACHES: OnceLock<RwLock<HashMap<PathBuf, Arc<DbUndnameCache>>>> = OnceLock::new();

fn undname_caches() -> &'static RwLock<HashMap<PathBuf, Arc<DbUndnameCache>>> {
    UNDNAME_CACHES.get_or_init(|| RwLock::new(HashMap::new()))
}

fn canonical_db_key(db_path: &Path) -> PathBuf {
    if let Ok(canonical) = std::fs::canonicalize(db_path) {
        return canonical;
    }
    if let (Some(parent), Some(name)) = (db_path.parent(), db_path.file_name())
        && let Ok(canonical_parent) = std::fs::canonicalize(parent)
    {
        return canonical_parent.join(name);
    }
    paths::resolve_path(db_path)
}

fn cache_for_db(db_path: &Path) -> Arc<DbUndnameCache> {
    let key = canonical_db_key(db_path);
    let caches = undname_caches();
    if let Some(existing) = caches
        .read()
        .unwrap_or_else(|error| error.into_inner())
        .get(&key)
    {
        return Arc::clone(existing);
    }
    let mut guard = caches.write().unwrap_or_else(|error| error.into_inner());
    Arc::clone(guard.entry(key).or_insert_with(|| {
        Arc::new(DbUndnameCache {
            loaded: AtomicBool::new(false),
            load_lock: Mutex::new(()),
            known: RwLock::new(HashMap::new()),
            resolve_lock: Mutex::new(()),
        })
    }))
}

/// Parses `(decorated, declaration)` pairs from `undname.exe` stdout text.
pub fn parse_undname_output(out: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut rest = out;
    while let Some(at) = rest.find("Undecoration of :- \"") {
        let after = &rest[at + "Undecoration of :- \"".len()..];
        let Some(end) = after.find('"') else { break };
        let name = &after[..end];
        let tail = &after[end + 1..];
        let Some(is_at) = tail.find("is :- \"") else {
            rest = tail;
            continue;
        };
        let decl_start = &tail[is_at + "is :- \"".len()..];
        let Some(decl_end) = decl_start.find('"') else {
            break;
        };
        found.push((name.to_string(), decl_start[..decl_end].to_string()));
        rest = &decl_start[decl_end + 1..];
    }
    found
}

/// Loads all cached demangled symbols from `rebyte.db` (empty map if the DB is missing or unreadable).
pub fn load_undnames_db(db_path: &Path) -> HashMap<String, String> {
    if !db_path.is_file() {
        return HashMap::new();
    }
    let Ok(db) = rebyte_storage::Database::open_ro(db_path) else {
        return HashMap::new();
    };
    db.undname().load_all().unwrap_or_default()
}

/// Upserts a batch of `(decorated, declaration)` entries into `rebyte.db`'s `undname` table.
pub fn flush_undnames_db(db_path: &Path, entries: &[(String, String)]) -> Result<(), crate::Error> {
    if entries.is_empty() {
        return Ok(());
    }
    let owned = entries.to_vec();
    store::write_db_at(db_path, move |db| db.undname().upsert_batch(&owned))?;
    Ok(())
}

fn ensure_undname_loaded(cache: &DbUndnameCache, db_path: &Path) {
    if cache.loaded.load(Ordering::Acquire) {
        return;
    }
    let _guard = cache
        .load_lock
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if cache.loaded.load(Ordering::Acquire) {
        return;
    }
    // Load from SQLite outside `known.write()` so concurrent readers stay unblocked.
    let disk = load_undnames_db(db_path);
    if !disk.is_empty() {
        let mut known = cache
            .known
            .write()
            .unwrap_or_else(|error| error.into_inner());
        for (name, declaration) in disk {
            known.entry(name).or_insert(declaration);
        }
    }
    cache.loaded.store(true, Ordering::Release);
}

fn collect_missing(cache: &DbUndnameCache, names: &[String]) -> Vec<String> {
    let known = cache
        .known
        .read()
        .unwrap_or_else(|error| error.into_inner());
    let mut seen: HashSet<&str> = HashSet::new();
    let mut missing = Vec::new();
    for name in names {
        if seen.insert(name.as_str()) && !known.contains_key(name.as_str()) && name.starts_with('?')
        {
            missing.push(name.clone());
        }
    }
    missing
}

/// Demangles MSVC-decorated C++ names using `undname.exe`, backed by the in-memory and SQLite cache.
pub fn demangle(names: &[String]) -> Result<HashMap<String, String>, crate::Error> {
    let root = paths::root()?;
    let db_path = store::db_path_for(&root);
    demangle_at(names, &db_path, |batch| {
        let args: Vec<String> = batch.iter().map(|name| (*name).to_string()).collect();
        let cwd = paths::rebyte_dir_for(&root);
        let output = run_tool("undname.exe", &args, &cwd)?;
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    })
}

/// Demangles `names` against `db_path`, invoking `run_batch` for any cache misses in chunks of 200.
pub fn demangle_at<F>(
    names: &[String],
    db_path: &Path,
    mut run_batch: F,
) -> Result<HashMap<String, String>, crate::Error>
where
    F: FnMut(&[&str]) -> Result<String, crate::Error>,
{
    let cache = cache_for_db(db_path);
    ensure_undname_loaded(&cache, db_path);
    let initial_missing = collect_missing(&cache, names);
    if !initial_missing.is_empty() {
        let _resolve_guard = cache
            .resolve_lock
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        // Re-filter against `known` in case another worker resolved the same symbols first.
        let missing: Vec<String> = {
            let known = cache
                .known
                .read()
                .unwrap_or_else(|error| error.into_inner());
            initial_missing
                .into_iter()
                .filter(|name| !known.contains_key(name.as_str()))
                .collect()
        };
        let mut newly_resolved: Vec<(String, String)> = Vec::new();
        for batch in missing.chunks(200) {
            let batch_refs: Vec<&str> = batch.iter().map(String::as_str).collect();
            let out = run_batch(&batch_refs)?;
            let parsed: HashMap<String, String> = parse_undname_output(&out).into_iter().collect();
            let mut known = cache
                .known
                .write()
                .unwrap_or_else(|error| error.into_inner());
            for name in batch {
                let decl = parsed.get(name).cloned().unwrap_or_default();
                known.insert(name.clone(), decl.clone());
                newly_resolved.push((name.clone(), decl));
            }
        }
        if !newly_resolved.is_empty() {
            flush_undnames_db(db_path, &newly_resolved)?;
        }
    }
    let known = cache
        .known
        .read()
        .unwrap_or_else(|error| error.into_inner());
    let mut result = HashMap::new();
    for name in names {
        if let Some(declaration) = known.get(name)
            && !declaration.is_empty()
        {
            result.insert(name.clone(), declaration.clone());
        }
    }
    Ok(result)
}

/// Clears the process-wide in-memory demangle cache (test helper).
pub fn reset_undname_cache_for_test() {
    undname_caches()
        .write()
        .unwrap_or_else(|error| error.into_inner())
        .clear();
}
