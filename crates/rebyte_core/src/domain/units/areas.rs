//! Area classification, area listing, and claim-based engine-area filtering backed by the
//! project configuration and the claims in `rebyte.db`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rebyte_storage::ClaimRecord;

use crate::resources::project;
use crate::{Error, db_access, workspace};

/// Returns sorted Track L third-party library area names from the active checkout's the project configuration.
pub fn library_areas() -> Vec<String> {
    project::active().library_areas()
}

/// Returns sorted Track L third-party library area names from `root`'s project configuration.
pub fn library_areas_for(root: &Path) -> Vec<String> {
    project::load_for_or_default(root).library_areas()
}

/// Returns explicitly deferred area names from the active checkout's the project configuration.
pub fn deferred_areas() -> Vec<String> {
    project::active().deferred_areas().to_vec()
}

/// Returns explicitly deferred area names from `root`'s project configuration.
pub fn deferred_areas_for(root: &Path) -> Vec<String> {
    project::load_for_or_default(root).deferred_areas().to_vec()
}

/// Returns the set of library and deferred areas skipped by engine sweeps (active checkout).
pub fn skip_sweep_areas() -> BTreeSet<String> {
    project::active().skip_sweep_areas()
}

/// Returns the set of library and deferred areas skipped by engine sweeps for `root`.
pub fn skip_sweep_areas_for(root: &Path) -> BTreeSet<String> {
    project::load_for_or_default(root).skip_sweep_areas()
}

/// Sorted list of all areas for the active worktree from freshness-checked `rebyte.db`.
pub fn areas() -> Result<Vec<String>, Error> {
    let root = workspace::root()?;
    let (db, worktree) = db_access::open_ro_fresh(&root)?;
    Ok(db.units().list_areas(&worktree)?)
}

/// Filters `claims` (`rebyte.db` `claims`) to areas deferred or held at
/// area-level (`max_bytes >= 1000`, non-wildcard) by someone other than `owner`.
pub fn blocked_areas_from_claims(claims: &[ClaimRecord], owner: &str) -> BTreeMap<String, String> {
    let me = owner.trim().to_lowercase();
    let mut seen_areas: BTreeSet<&str> = BTreeSet::new();
    for row in claims {
        if row.area != "all-engine" && row.area != "*" {
            seen_areas.insert(row.area.as_str());
        }
    }
    let mut blocked = BTreeMap::new();
    for area in seen_areas {
        let Some(holder) = project::area_claim_owner(claims, area) else {
            continue;
        };
        if holder.eq_ignore_ascii_case("deferred") {
            blocked.insert(area.to_string(), "deferred".to_string());
        } else if !me.is_empty() && !holder.eq_ignore_ascii_case(&me) {
            blocked.insert(area.to_string(), holder);
        }
    }
    blocked
}

/// Areas deferred or claimed at area level by someone other than `owner`, read from `rebyte.db`.
pub fn blocked_areas(owner: Option<&str>) -> Result<BTreeMap<String, String>, Error> {
    let root = workspace::root()?;
    let (db, worktree) = db_access::open_ro_fresh(&root)?;
    let claims = db.claims().list(&worktree)?;
    let me_owned;
    let me = match owner {
        Some(owner) => owner,
        None => {
            me_owned = workspace::owner_for(&root);
            &me_owned
        }
    };
    Ok(blocked_areas_from_claims(&claims, me))
}

/// Returns active engine areas from `rebyte.db`, excluding skipped and blocked areas.
pub fn engine_areas(owner: Option<&str>) -> Result<Vec<String>, Error> {
    let root = workspace::root()?;
    let (db, worktree) = db_access::open_ro_fresh(&root)?;
    let all_areas = db.units().list_areas(&worktree)?;
    let claims = db.claims().list(&worktree)?;
    let me_owned;
    let me = match owner {
        Some(owner) => owner,
        None => {
            me_owned = workspace::owner_for(&root);
            &me_owned
        }
    };
    let skip = skip_sweep_areas_for(&root);
    let blocked = blocked_areas_from_claims(&claims, me);
    Ok(engine_areas_filtered(&all_areas, &skip, &blocked))
}

/// Filters `all` areas to exclude `skip` and `blocked`.
pub fn engine_areas_filtered(
    all: &[String],
    skip: &BTreeSet<String>,
    blocked: &BTreeMap<String, String>,
) -> Vec<String> {
    all.iter()
        .filter(|area| !skip.contains(area.as_str()) && !blocked.contains_key(*area))
        .cloned()
        .collect()
}
