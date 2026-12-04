//! Cached discovery of compiler-generated and import-thunk addresses skipped by size-band sweeps.

use std::collections::BTreeSet;
use std::path::Path;

use rebyte_core::db_access;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

use crate::Error;
use crate::engines::ghidra_data;

/// Computes active engine areas from an already-open read-only `rebyte.db` connection.
pub(super) fn engine_areas_from_db(
    root: &Path,
    db: &rebyte_storage::Database,
    wt: &str,
) -> Result<BTreeSet<String>, Error> {
    let all_areas = db.units().list_areas(wt)?;
    let claims = db.claims().list(wt)?;
    let me = paths::owner_for(root);
    let skip = recipe::skip_sweep_areas_for(root);
    let blocked = recipe::blocked_areas_from_claims(&claims, &me);
    Ok(recipe::engine_areas_filtered(&all_areas, &skip, &blocked)
        .into_iter()
        .collect())
}

/// Returns compiler-generated and 6-byte import thunk addresses, cached in `rebyte.db` (`skipped_addrs`).
pub fn skipped_addresses() -> Result<BTreeSet<u64>, Error> {
    let root = paths::root()?;
    let db_path = db_access::db_path_for(&root);
    let (db, wt) = db_access::open_ro_fresh(&root)?;
    if db.skipped_addrs().has_populated()? {
        return Ok(db.skipped_addrs().load_set()?.into_iter().collect());
    }
    let eng_areas = engine_areas_from_db(&root, &db, &wt)?;
    skipped_addresses_with_db(&db_path, &db, &wt, &eng_areas, None)
}

/// Returns cached skipped addresses using an already-open read-only DB (and optional preloaded docs),
/// populating `skipped_addrs` in one batch query on cold miss.
pub(super) fn skipped_addresses_with_db(
    db_path: &Path,
    db: &rebyte_storage::Database,
    wt: &str,
    eng_areas: &BTreeSet<String>,
    existing_docs: Option<&[rebyte_storage::UnitDoc]>,
) -> Result<BTreeSet<u64>, Error> {
    if db.skipped_addrs().has_populated()? {
        return Ok(db.skipped_addrs().load_set()?.into_iter().collect());
    }
    let loaded;
    let docs = match existing_docs {
        Some(docs) => docs,
        None => {
            let area_refs: Vec<&str> = eng_areas.iter().map(String::as_str).collect();
            loaded = db.units().load_docs_for_areas(wt, &area_refs)?;
            &loaded
        }
    };
    let mut candidates: Vec<(u64, u64)> = Vec::new();
    for doc in docs {
        if !eng_areas.contains(&doc.area) {
            continue;
        }
        for row in &doc.rows {
            if row.bytes < 1000 {
                candidates.push((row.address, row.bytes));
            }
        }
    }
    let reasons = ghidra_data::synthetic_reasons_batch(&candidates)?;
    let mut skipped: Vec<(u64, String)> = reasons
        .into_iter()
        .map(|(addr, reason)| (addr, reason.to_string()))
        .collect();
    skipped.sort_by_key(|(addr, _)| *addr);
    let result: BTreeSet<u64> = skipped.iter().map(|(addr, _)| *addr).collect();
    db_access::write_db_at(db_path, move |write_db| {
        write_db.skipped_addrs().replace(&skipped)
    })?;
    Ok(result)
}
