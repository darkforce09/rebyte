//! Loads known `library` rows and resolves proven `(symbol -> orig_va)` bindings for vendor objects.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use super::compare_function::compare_library_function_with_vtables;
use super::vftable::cached_vtables_by_va;
use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::orig_image::OrigImage;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

/// Metadata of a recorded `library` row: `(source, symbol, address, bytes)`.
pub(crate) type LibraryRowEntry = (String, String, u64, u64);

type FileStamp = Option<(u64, SystemTime)>;
type LibraryRowsKey = (PathBuf, String, FileStamp, FileStamp);

fn file_stamp(path: &Path) -> FileStamp {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.len(), meta.modified().ok()?))
}

fn library_rows_cache() -> &'static Mutex<HashMap<LibraryRowsKey, Arc<Vec<LibraryRowEntry>>>> {
    static CACHE: OnceLock<Mutex<HashMap<LibraryRowsKey, Arc<Vec<LibraryRowEntry>>>>> =
        OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Clears the process-wide cache of recorded `library` rows so subsequent lookups observe
/// newly saved unit updates.
pub fn invalidate_library_rows_cache() {
    library_rows_cache()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clear();
}

/// Loads all recorded `library` rows across configured library areas sorted by orig address.
pub(crate) fn load_library_rows_from_disk(root: &Path) -> Vec<LibraryRowEntry> {
    let lib_areas = recipe::library_areas_for(root);
    if lib_areas.is_empty() {
        return Vec::new();
    }
    let area_refs: Vec<&str> = lib_areas.iter().map(String::as_str).collect();
    let Ok((db, worktree)) = rebyte_core::db_access::open_ro_fresh(root) else {
        return Vec::new();
    };
    let Ok(docs) = db.units().load_docs_for_areas(&worktree, &area_refs) else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for doc in docs {
        for row in doc.rows {
            if row.state == recipe::FunctionState::Library
                && !row.symbol.is_empty()
                && !row.source.is_empty()
            {
                rows.push((row.source, row.symbol, row.address, row.bytes));
            }
        }
    }
    rows.sort_by_key(|(_, _, addr, _)| *addr);
    rows
}

/// Process-wide cache of recorded `library` rows for the active repository root, keyed by
/// `(canonical_root, worktree, db_stamp, wal_stamp)`.
pub(super) fn cached_library_rows() -> Arc<Vec<LibraryRowEntry>> {
    let Ok(root) = paths::root() else {
        return Arc::new(Vec::new());
    };
    let canonical = std::fs::canonicalize(&root).unwrap_or(root);
    let worktree = rebyte_core::db_access::worktree_for(&canonical);
    let db_path = rebyte_core::db_access::db_path_for(&canonical);
    let mut wal_os = db_path.as_os_str().to_os_string();
    wal_os.push("-wal");
    let wal_path = PathBuf::from(wal_os);
    let key: LibraryRowsKey = (
        canonical.clone(),
        worktree.clone(),
        file_stamp(&db_path),
        file_stamp(&wal_path),
    );
    let cache = library_rows_cache();
    if let Some(found) = cache
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(&key)
        .cloned()
    {
        return found;
    }
    let loaded = Arc::new(load_library_rows_from_disk(&canonical));
    let fresh_key: LibraryRowsKey = (
        canonical.clone(),
        worktree.clone(),
        file_stamp(&db_path),
        file_stamp(&wal_path),
    );
    let mut guard = cache.lock().unwrap_or_else(|p| p.into_inner());
    guard.retain(|(r, w, _, _), _| !(r == &canonical && w == &worktree));
    guard.insert(fresh_key, Arc::clone(&loaded));
    loaded
}

/// Resolves proven `(symbol_name -> orig_va)` bindings for a compiled vendor COFF object
/// from `known_rows` (verified `library` rows across `LIBRARY_AREAS`) plus the exact
/// relocation targets of every byte-identical `library` function in the same `coff`.
pub fn resolve_library_symbols_from(
    image: &OrigImage,
    coff: &ObjectFile,
    source_rel: &str,
    known_rows: &[LibraryRowEntry],
) -> HashMap<String, u64> {
    // Symbols with internal (`static`) linkage in this COFF object (IMAGE_SYM_CLASS_STATIC = 3)
    // must only resolve against rows from the same translation unit, never a same-named `static`
    // function in another file.
    let static_syms: HashSet<&str> = coff
        .symbols
        .iter()
        .flatten()
        .filter(|sym| sym.storage == 3 && sym.section > 0)
        .map(|sym| sym.name.as_str())
        .collect();
    let mut sym_vas: HashMap<&str, HashSet<u64>> = HashMap::new();
    for (src, sym, addr, _) in known_rows {
        if static_syms.contains(sym.as_str()) && src != source_rel {
            continue;
        }
        sym_vas.entry(sym.as_str()).or_default().insert(*addr);
    }
    let mut resolved = HashMap::new();
    for (sym, vas) in sym_vas {
        if vas.len() == 1
            && let Some(&va) = vas.iter().next()
        {
            resolved.insert(sym.to_string(), va);
        }
    }
    // Extract exact relocation targets (including CRT helpers and file-local `static` callees)
    // directly from byte-identical functions in this very COFF.
    let vtables = cached_vtables_by_va();
    let mut extra_vas: HashMap<String, HashSet<u64>> = HashMap::new();
    for (src, sym, addr, bytes) in known_rows {
        if src != source_rel {
            continue;
        }
        let Some((sym_idx, sec_idx)) = coff.function_by_symbol(sym) else {
            continue;
        };
        let cmp = compare_library_function_with_vtables(
            image,
            coff,
            sym_idx,
            sec_idx,
            *addr,
            *bytes as usize,
            &vtables,
        );
        if cmp.matched {
            for (tname, tva) in cmp.resolved_targets {
                if !tname.starts_with("??_7") {
                    extra_vas.entry(tname).or_default().insert(tva);
                }
            }
        }
    }
    for (tname, vas) in extra_vas {
        if vas.len() == 1
            && let Some(&va) = vas.iter().next()
        {
            resolved.insert(tname, va);
        }
    }
    resolved
}

/// Resolves proven `(symbol_name -> orig_va)` bindings when checking an emulator-verified
/// `library` row from `source_rel`.
pub fn resolve_library_symbols(
    image: &OrigImage,
    coff: &ObjectFile,
    source_rel: &str,
) -> HashMap<String, u64> {
    let rows = cached_library_rows();
    resolve_library_symbols_from(image, coff, source_rel, &rows)
}
