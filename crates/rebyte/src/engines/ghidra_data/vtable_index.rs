//! Process-cached Ghidra vftable indexes by class name and by virtual address, plus [`VftableLookup`] adapter.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use super::database_access::{DbStamp, db_stamp, with_ghidra_db};
use crate::engines::binary::recomp_link::{Vftable, VftableLookup};
use rebyte_core::workspace as paths;

/// Map from Ghidra class name to all vftables belonging to that class.
pub type VftableIndex = HashMap<String, Vec<Vftable>>;

/// Map from orig virtual address to Ghidra vftable class name.
pub type VtableMap = HashMap<u64, String>;

type PerClassVtableCache =
    HashMap<DbStamp, HashMap<String, Arc<Vec<rebyte_storage::GhidraVtable>>>>;

/// Returns cached raw Ghidra vtables for one `class` in `export_db`, queried lazily via
/// `vtables_for_class` and invalidated whenever `(canonical_path, len, mtime)` changes.
pub(crate) fn cached_ghidra_vtables_for_class(
    export_db: &Path,
    class: &str,
) -> Result<Arc<Vec<rebyte_storage::GhidraVtable>>, crate::Error> {
    static CACHE: OnceLock<Mutex<PerClassVtableCache>> = OnceLock::new();
    let stamp = db_stamp(export_db)?;
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = cache
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(&stamp)
        .and_then(|by_class| by_class.get(class))
        .cloned()
    {
        return Ok(hit);
    }
    let rows = with_ghidra_db(export_db, |db| Ok(db.ghidra().vtables_for_class(class)?))?;
    let loaded = Arc::new(rows);
    let mut guard = cache.lock().unwrap_or_else(|error| error.into_inner());
    guard.retain(|key, _| key.0 != stamp.0 || *key == stamp);
    let by_class = guard.entry(stamp).or_default();
    Ok(by_class.entry(class.to_string()).or_insert(loaded).clone())
}

/// The game's vftables of one class, read lazily from `ghidra.db` and cached per class.
pub fn load_vftables(export_db: &Path, class: &str) -> Result<Vec<Vftable>, crate::Error> {
    let rows = cached_ghidra_vtables_for_class(export_db, class)?;
    let mut by_va: HashMap<u64, Vftable> = HashMap::new();
    let mut order: Vec<u64> = Vec::new();
    for vt in rows.iter() {
        let table = by_va.entry(vt.vftable_va).or_insert_with(|| {
            order.push(vt.vftable_va);
            Vftable {
                address: vt.vftable_va,
                slots: HashMap::new(),
            }
        });
        for slot in &vt.slots {
            table.slots.insert(slot.slot as u32, slot.function_va);
        }
    }
    Ok(order
        .into_iter()
        .filter_map(|va| by_va.remove(&va))
        .collect())
}

/// Process-wide cache of `vftable_va -> class_name` loaded from the workspace Ghidra database.
pub fn cached_vtables_by_va() -> Arc<VtableMap> {
    static CACHE: OnceLock<Mutex<HashMap<DbStamp, Arc<VtableMap>>>> = OnceLock::new();
    let Ok(root) = paths::root() else {
        return Arc::new(HashMap::new());
    };
    let path = rebyte_core::db_access::export_db_path_for(&root);
    let Ok(stamp) = db_stamp(&path) else {
        return Arc::new(HashMap::new());
    };
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(found) = cache
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(&stamp)
        .cloned()
    {
        return found;
    }
    let map = with_ghidra_db(&path, |db| Ok(db.ghidra().vtable_map_by_va()?)).unwrap_or_default();
    let loaded = Arc::new(map);
    let mut guard = cache.lock().unwrap_or_else(|p| p.into_inner());
    guard.retain(|key, _| key.0 != stamp.0 || *key == stamp);
    guard.entry(stamp).or_insert(loaded).clone()
}

/// Lazy Ghidra-backed [`VftableLookup`] adapter that only opens `export_db` if a
/// linked object actually references a `??_7` vftable symbol.
pub struct GhidraVftableLookup<'a> {
    export_db: &'a Path,
}

impl<'a> GhidraVftableLookup<'a> {
    /// Wraps the path to `ghidra.db` for lazy vftable lookups during linking.
    pub fn new(export_db: &'a Path) -> Self {
        Self { export_db }
    }
}

impl VftableLookup for GhidraVftableLookup<'_> {
    fn vftables_for_class(&self, class: &str) -> Result<Vec<Vftable>, crate::Error> {
        load_vftables(self.export_db, class)
    }
}
