//! Unit loading, persistence, and lookup by area, class name, or stem in `rebyte.db`.

use rebyte_storage::Database;

use super::{
    UnitFile, blocked_areas_from_claims, engine_areas_filtered, from_unit_doc, skip_sweep_areas_for,
};
use crate::{CoreContext, Error, db_access, workspace};

/// Loads all units (or one `area`) for the active worktree from freshness-checked `rebyte.db`.
pub fn units(area: Option<&str>) -> Result<Vec<UnitFile>, Error> {
    let root = workspace::root()?;
    let (db, worktree) = db_access::open_ro_fresh(&root)?;
    let docs = db.units().load_all_docs(&worktree, area)?;
    Ok(docs.into_iter().map(from_unit_doc).collect())
}

/// Loads one unit by `(area, stem)` from freshness-checked `rebyte.db`.
pub fn load_unit(area: &str, stem: &str) -> Result<UnitFile, Error> {
    let root = workspace::root()?;
    let (db, worktree) = db_access::open_ro_fresh(&root)?;
    let doc = db
        .units()
        .load_doc(&worktree, area, stem)?
        .ok_or_else(|| Error::Message(format!("unit not found in rebyte.db: {area}/{stem}")))?;
    Ok(from_unit_doc(doc))
}

/// Loads units by area name, `all-engine` alias, class name, or file stem (from freshness-checked `rebyte.db`).
pub fn find(name: &str) -> Result<Vec<UnitFile>, Error> {
    let root = workspace::root()?;
    let (db, worktree) = db_access::open_ro_fresh(&root)?;
    if name == "all-engine" {
        let claims = db.claims().list(&worktree)?;
        let blocked = blocked_areas_from_claims(&claims, &workspace::owner_for(&root));
        let skip = skip_sweep_areas_for(&root);
        let all_areas = db.units().list_areas(&worktree)?;
        let allowed = engine_areas_filtered(&all_areas, &skip, &blocked);
        let allowed_refs: Vec<&str> = allowed.iter().map(String::as_str).collect();
        let docs = db.units().load_docs_for_areas(&worktree, &allowed_refs)?;
        return Ok(docs.into_iter().map(from_unit_doc).collect());
    }
    let docs = db.units().find(&worktree, name)?;
    Ok(docs.into_iter().map(from_unit_doc).collect())
}

/// Writes `unit` into the checkout's cached rows via `ctx` and marks it `dirty_export = 1`,
/// to be recorded as operations by `db_access::record_dirty_units`.
pub fn save_unit(unit: &UnitFile, ctx: &CoreContext) -> Result<(), Error> {
    let doc = unit.to_unit_doc();
    let now = db_access::unix_now();
    ctx.write_db(move |db, worktree| db.units().upsert_doc(worktree, &doc, true, now))
}

/// Persists `unit` into an explicit `Database` handle (test seam and batched writers).
pub fn save_unit_in_db(
    unit: &UnitFile,
    db: &Database,
    worktree: &str,
    dirty_export: bool,
) -> Result<(), Error> {
    let doc = unit.to_unit_doc();
    db.units()
        .upsert_doc(worktree, &doc, dirty_export, db_access::unix_now())?;
    Ok(())
}
