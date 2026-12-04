//! Cached access to Ghidra function metadata, pseudo-C bodies, and the orig executable image.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use crate::engines::binary::orig_image::OrigImage;
use rebyte_core::{db_access as store, workspace as paths};

/// File identity stamp `(canonical_path, byte_len, modified_time)` for DB cache invalidation.
pub(crate) type DbStamp = (PathBuf, u64, Option<SystemTime>);

/// Computes the invalidation stamp for `path`.
pub(crate) fn db_stamp(path: &Path) -> Result<DbStamp, crate::Error> {
    let meta = std::fs::metadata(path).map_err(|source| crate::Error::Read {
        path: path.to_path_buf(),
        source,
    })?;
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    Ok((canonical, meta.len(), meta.modified().ok()))
}

/// Resolves the workspace's `analysis.db` path (migrating legacy `ghidra.db` if needed),
/// returning a clear setup hint if absent or empty.
pub(crate) fn workspace_ghidra_db() -> Result<PathBuf, crate::Error> {
    let root = paths::root()?;
    let path = store::ensure_export_db_ready(&root)?;
    let non_empty = std::fs::metadata(&path)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false);
    if !non_empty {
        return Err(crate::Error::Service(format!(
            "missing analysis database at {}: run `rebyte setup` to build it",
            path.display()
        )));
    }
    Ok(path)
}

thread_local! {
    static GHIDRA_RO_CONN: RefCell<Option<(DbStamp, rebyte_storage::Database)>> =
        const { RefCell::new(None) };
}

#[cfg(all(test, windows))]
pub(crate) fn clear_thread_ghidra_db_cache() {
    GHIDRA_RO_CONN.with(|cell| {
        *cell.borrow_mut() = None;
    });
}

/// Runs `f` against a thread-local read-only `ghidra.db` connection cached by
/// `(canonical_path, file_len, mtime)`, eliminating process-wide mutex contention and
/// per-call database opens.
pub(crate) fn with_ghidra_db<T>(
    path: &Path,
    f: impl FnOnce(&rebyte_storage::Database) -> Result<T, crate::Error>,
) -> Result<T, crate::Error> {
    let stamp = db_stamp(path)?;
    GHIDRA_RO_CONN.with(|cell| {
        let needs_open = cell
            .borrow()
            .as_ref()
            .is_none_or(|(cached, _)| *cached != stamp);
        if needs_open {
            let mut slot = cell.borrow_mut();
            *slot = None;
            let db = rebyte_storage::Database::open_ghidra_ro(&stamp.0)?;
            *slot = Some((stamp, db));
        }
        let guard = cell.borrow();
        let (_, db) = guard.as_ref().expect("thread ghidra db opened");
        f(db)
    })
}

/// One row of Ghidra function metadata: source file, byte size, owner, and name.
#[derive(Debug, Clone, Default)]
pub struct GhidraFn {
    pub file: String,
    pub bytes: u64,
    pub owner: String,
    pub name: String,
}

/// Loads the function metadata map from an explicit Ghidra SQLite database path.
pub fn load_ghidra_functions(ghidra_db: &Path) -> Result<HashMap<u64, GhidraFn>, crate::Error> {
    let rows = with_ghidra_db(ghidra_db, |db| Ok(db.ghidra().all_function_meta()?))?;
    let mut found = HashMap::with_capacity(rows.len());
    for row in rows {
        found.insert(
            row.address,
            GhidraFn {
                file: row.file,
                bytes: row.bytes,
                owner: row.owner,
                name: row.name,
            },
        );
    }
    Ok(found)
}

/// Orig virtual address to Ghidra function metadata.
type GhidraFnMap = HashMap<u64, GhidraFn>;

static GHIDRA_FUNCTIONS: OnceLock<Mutex<Option<Arc<GhidraFnMap>>>> = OnceLock::new();
static GHIDRA_SORTED_ADDRS: OnceLock<Mutex<Option<Arc<Vec<u64>>>>> = OnceLock::new();

/// Returns the process-cached Ghidra function metadata map, retrying after errors.
pub fn ghidra_functions() -> Result<Arc<GhidraFnMap>, crate::Error> {
    let cache = GHIDRA_FUNCTIONS.get_or_init(|| Mutex::new(None));
    if let Some(hit) = cache
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone()
    {
        return Ok(hit);
    }
    let ghidra_db = workspace_ghidra_db()?;
    let loaded = Arc::new(load_ghidra_functions(&ghidra_db)?);
    *cache.lock().unwrap_or_else(|error| error.into_inner()) = Some(loaded.clone());
    Ok(loaded)
}

/// Returns the smallest known Ghidra function virtual address strictly greater than `address`,
/// or `None` when `address` is the last function or `ghidra.db` is unavailable.
pub fn next_function_address(address: u64) -> Option<u64> {
    let cache = GHIDRA_SORTED_ADDRS.get_or_init(|| Mutex::new(None));
    let sorted = {
        let hit = cache
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone();
        if let Some(hit) = hit {
            hit
        } else {
            let fns = ghidra_functions().ok()?;
            let mut addrs: Vec<u64> = fns.keys().copied().collect();
            addrs.sort_unstable();
            let loaded = Arc::new(addrs);
            *cache.lock().unwrap_or_else(|error| error.into_inner()) = Some(loaded.clone());
            loaded
        }
    };
    let idx = sorted.partition_point(|&va| va <= address);
    sorted.get(idx).copied()
}

fn normalize_pseudo(body: Option<String>) -> String {
    match body {
        Some(text) if !text.trim().is_empty() => text,
        _ => "(no pseudo-C)".to_string(),
    }
}

/// Returns Ghidra's pseudo-C for one orig function address from the workspace database.
pub fn pseudo_c(address: u64) -> Result<String, crate::Error> {
    let ghidra_db = workspace_ghidra_db()?;
    pseudo_c_in(&ghidra_db, address)
}

/// Reads Ghidra's pseudo-C for one address from an explicit Ghidra database path.
pub fn pseudo_c_in(ghidra_db: &Path, address: u64) -> Result<String, crate::Error> {
    let body = with_ghidra_db(ghidra_db, |db| Ok(db.ghidra().pseudo_c(address)?))?;
    Ok(normalize_pseudo(body))
}

/// Batch-fetches Ghidra pseudo-C for `addresses` from the workspace database,
/// normalizing missing or blank bodies to `"(no pseudo-C)"`.
pub fn pseudo_c_batch(addresses: &[u64]) -> Result<HashMap<u64, String>, crate::Error> {
    if addresses.is_empty() {
        return Ok(HashMap::new());
    }
    let ghidra_db = workspace_ghidra_db()?;
    pseudo_c_batch_in(&ghidra_db, addresses)
}

/// Batch-fetches Ghidra pseudo-C for `addresses` from an explicit Ghidra database path,
/// normalizing missing or blank bodies to `"(no pseudo-C)"`.
pub fn pseudo_c_batch_in(
    ghidra_db: &Path,
    addresses: &[u64],
) -> Result<HashMap<u64, String>, crate::Error> {
    if addresses.is_empty() {
        return Ok(HashMap::new());
    }
    let mut raw = with_ghidra_db(ghidra_db, |db| Ok(db.ghidra().pseudo_c_batch(addresses)?))?;
    let mut out = HashMap::with_capacity(addresses.len());
    for &address in addresses {
        if out.contains_key(&address) {
            continue;
        }
        out.insert(address, normalize_pseudo(raw.remove(&address)));
    }
    Ok(out)
}

/// Returns the process-cached orig PE executable image shared with the checker.
pub fn orig_image() -> Result<Arc<OrigImage>, crate::Error> {
    OrigImage::load_cached(&paths::executable()?)
}
