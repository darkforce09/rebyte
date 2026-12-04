//! Claimed and unclaimed function counts across areas for a byte-size band.

use std::collections::{BTreeMap, BTreeSet};

use rebyte_core::{db_access as db_store, units, workspace as paths};
use rebyte_storage::ClaimRecord as ClaimRow;
use serde::Serialize;

use super::rules::{claim_owner_of_rows, engine_set, is_wildcard, overlaps};

/// Computes the full claimed + unclaimed breakdown across all areas in `[lo, hi)`.
#[derive(Debug, Clone, Serialize)]
pub struct AreaEntry {
    pub area: String,
    pub category: String,
    pub unclaimed_open: u64,
    pub claimed_open: u64,
    pub done: u64,
    pub total_in_band: u64,
    pub holders: Vec<String>,
    pub claimed_bands: Vec<String>,
}

/// The full `claim list` / `claim free` inventory. Field order matches Python.
#[derive(Debug, Clone, Serialize)]
pub struct Inventory {
    pub owner: String,
    pub band: [u64; 2],
    pub claims: Vec<ClaimRow>,
    pub unclaimed_engine_areas: u64,
    pub unclaimed_engine_functions: u64,
    pub areas: Vec<AreaEntry>,
}

/// Options for `rebyte claim`, mirroring the Python flags name-for-name.
#[derive(Debug, Clone, Default)]
pub struct ClaimOptions {
    pub action: String,
    pub areas: Vec<String>,
    pub min_bytes: u64,
    pub max_bytes: u64,
    pub target_functions: Option<u64>,
    pub json: bool,
    pub owner: Option<String>,
    pub status: String,
    pub note: String,
    pub force: bool,
}

/// Computes the claim inventory across all areas for `[lo, hi)`.
pub fn inventory(lo: u64, hi: u64) -> Result<Inventory, crate::Error> {
    inventory_with(lo, hi, None)
}

/// Live `inventory` with injectable rows (reads units, areas, and claims
/// from one freshness-checked `rebyte.db` connection).
pub fn inventory_with(
    lo: u64,
    hi: u64,
    rows: Option<&[ClaimRow]>,
) -> Result<Inventory, crate::Error> {
    let root = paths::root()?;
    let (db, worktree) = db_store::open_ro_fresh(&root)?;
    let owned_rows;
    let rows = match rows {
        Some(rows) => rows,
        None => {
            owned_rows = db.claims().list(&worktree)?;
            &owned_rows
        }
    };
    let all = db.units().list_areas(&worktree)?;
    let engine = engine_set(&all);
    let libraries: BTreeSet<String> = units::library_areas_for(&root).into_iter().collect();
    let deferred: BTreeSet<String> = units::deferred_areas_for(&root).into_iter().collect();
    let docs = db.units().load_all_docs(&worktree, None)?;
    let units_list: Vec<units::UnitFile> = docs.into_iter().map(units::from_unit_doc).collect();
    Ok(inventory_from_units(
        &units_list,
        &all,
        lo,
        hi,
        rows,
        &engine,
        &libraries,
        &deferred,
        &paths::owner_for(&root),
    ))
}

/// Inputs for a hermetic inventory over explicit units.
pub struct InventoryInputs<'a> {
    pub units: &'a [units::UnitFile],
    pub areas: &'a [String],
    pub lo: u64,
    pub hi: u64,
    pub rows: &'a [ClaimRow],
    pub engine: &'a BTreeSet<String>,
    pub libraries: &'a BTreeSet<String>,
    pub deferred: &'a BTreeSet<String>,
    pub owner: &'a str,
}

/// Hermetic inventory over explicit units (test seam).
pub fn inventory_at(inputs: &InventoryInputs<'_>) -> Result<Inventory, crate::Error> {
    Ok(inventory_from_units(
        inputs.units,
        inputs.areas,
        inputs.lo,
        inputs.hi,
        inputs.rows,
        inputs.engine,
        inputs.libraries,
        inputs.deferred,
        inputs.owner,
    ))
}

#[allow(clippy::too_many_arguments)]
fn inventory_from_units(
    units: &[units::UnitFile],
    areas: &[String],
    lo: u64,
    hi: u64,
    rows: &[ClaimRow],
    engine: &BTreeSet<String>,
    libraries: &BTreeSet<String>,
    deferred: &BTreeSet<String>,
    owner: &str,
) -> Inventory {
    let mut by_area: BTreeMap<&str, Vec<&units::UnitFile>> = BTreeMap::new();
    for u in units {
        by_area.entry(u.area.as_str()).or_default().push(u);
    }
    let mut areas_out = Vec::new();
    for area in areas {
        let category = if libraries.contains(area.as_str()) {
            "library"
        } else if deferred.contains(area.as_str()) {
            "deferred"
        } else {
            "engine"
        };
        let (mut unclaimed_open, mut claimed_open, mut done_in_band, mut total_in_band) =
            (0u64, 0u64, 0u64, 0u64);
        let mut holders = BTreeSet::new();
        for unit in by_area.get(area.as_str()).into_iter().flatten() {
            for row in &unit.rows {
                if !(lo <= row.bytes && row.bytes < hi) {
                    continue;
                }
                total_in_band += 1;
                let holder = claim_owner_of_rows(area, row.bytes, rows, engine);
                if !holder.is_empty() {
                    holders.insert(holder.clone());
                }
                if row.state != units::FunctionState::Open {
                    done_in_band += 1;
                } else if !holder.is_empty() {
                    claimed_open += 1;
                } else {
                    unclaimed_open += 1;
                }
            }
        }
        let area_bands: Vec<String> = rows
            .iter()
            .filter(|row| {
                (row.area == *area || (is_wildcard(&row.area) && engine.contains(area)))
                    && overlaps(lo, hi, row.min_bytes, row.max_bytes)
            })
            .map(|row| format!("{}[{},{})", row.owner, row.min_bytes, row.max_bytes))
            .collect();
        areas_out.push(AreaEntry {
            area: area.clone(),
            category: category.to_string(),
            unclaimed_open,
            claimed_open,
            done: done_in_band,
            total_in_band,
            holders: holders.into_iter().collect(),
            claimed_bands: area_bands,
        });
    }
    let unclaimed_engine: Vec<&AreaEntry> = areas_out
        .iter()
        .filter(|entry| entry.category == "engine" && entry.unclaimed_open > 0)
        .collect();
    Inventory {
        owner: owner.to_string(),
        band: [lo, hi],
        claims: rows.to_vec(),
        unclaimed_engine_areas: unclaimed_engine.len() as u64,
        unclaimed_engine_functions: unclaimed_engine
            .iter()
            .map(|entry| entry.unclaimed_open)
            .sum(),
        areas: areas_out,
    }
}
