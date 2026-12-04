//! Cached reader for the shared read-only `engine/engine.h` (+ optional `engine/primitives.h`)
//! headers embedded in prompts.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use rebyte_core::workspace as paths;

type FileStamp = (PathBuf, u64, Option<SystemTime>);
type EngineHeaderCache = HashMap<(FileStamp, Option<FileStamp>), String>;

fn file_stamp(path: &PathBuf) -> Option<FileStamp> {
    let meta = std::fs::metadata(path).ok()?;
    let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
    Some((canon, meta.len(), meta.modified().ok()))
}

/// Reads and caches `/engine/include/engine/engine.h` concatenated with `/engine/include/engine/primitives.h`
/// (when present), keyed by path, size, and mtime.
pub fn engine_header() -> Result<String, crate::Error> {
    static CACHE: OnceLock<Mutex<EngineHeaderCache>> = OnceLock::new();
    let root = paths::root()?;
    let path = paths::engine_shared_header(&root);
    let prim_path = path.with_file_name("primitives.h");
    let meta = std::fs::metadata(&path).map_err(|source| crate::Error::Read {
        path: path.clone(),
        source,
    })?;
    let primary_key = (
        std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone()),
        meta.len(),
        meta.modified().ok(),
    );
    let key = (primary_key, file_stamp(&prim_path));
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = cache
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(&key)
        .cloned()
    {
        return Ok(hit);
    }
    let text = std::fs::read_to_string(&path).map_err(|source| crate::Error::Read {
        path: path.clone(),
        source,
    })?;
    let mut combined = text.trim().to_string();
    if let Ok(prim_text) = std::fs::read_to_string(&prim_path)
        && !prim_text.trim().is_empty()
    {
        combined.push_str(
            "\n\n// --- engine/primitives.h (available via #include \"engine/primitives.h\") ---\n",
        );
        combined.push_str(prim_text.trim());
    }
    let mut guard = cache.lock().unwrap_or_else(|error| error.into_inner());
    Ok(guard.entry(key).or_insert(combined).clone())
}
