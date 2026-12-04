//! Overlap rules, ownership lookup, and conflict checks for area + byte-band claims.

use std::collections::BTreeSet;

use rebyte_core::units;
use rebyte_storage::ClaimRecord as ClaimRow;

use super::saved_claims::load;

pub(super) fn overlaps(lo1: u64, hi1: u64, lo2: u64, hi2: u64) -> bool {
    lo1.max(lo2) < hi1.min(hi2)
}

pub(super) fn is_wildcard(area: &str) -> bool {
    area == "all-engine" || area == "*"
}

/// Engine areas: all areas minus the skipped library/deferred sweep areas.
pub fn engine_set(areas: &[String]) -> BTreeSet<String> {
    let skip = units::skip_sweep_areas();
    areas
        .iter()
        .filter(|area| !skip.contains(area.as_str()))
        .cloned()
        .collect()
}

/// Returns the owner name covering `(area, size)`, or `""` when unclaimed.
pub fn claim_owner_of_rows(
    area: &str,
    size: u64,
    rows: &[ClaimRow],
    engine: &BTreeSet<String>,
) -> String {
    let point = size.saturating_add(1);
    let specific = rows
        .iter()
        .find(|row| row.area == area && overlaps(size, point, row.min_bytes, row.max_bytes));
    let wildcard = || {
        rows.iter().find(|row| {
            is_wildcard(&row.area)
                && engine.contains(area)
                && overlaps(size, point, row.min_bytes, row.max_bytes)
        })
    };
    if let Some(first) = specific.or_else(wildcard) {
        return if first.status.eq_ignore_ascii_case("deferred") {
            "deferred".to_string()
        } else {
            first.owner.clone()
        };
    }
    String::new()
}

/// Live `claim_owner_of`: queries freshness-checked `rebyte.db`.
pub fn claim_owner_of(
    area: &str,
    size: u64,
    rows: Option<&[ClaimRow]>,
) -> Result<String, crate::Error> {
    let owned;
    let rows = match rows {
        Some(rows) => rows,
        None => {
            owned = load()?;
            &owned
        }
    };
    let areas = units::areas()?;
    let engine = engine_set(&areas);
    Ok(claim_owner_of_rows(area, size, rows, &engine))
}

/// Why `(area, size)` is off-limits to `owner`, or empty when workable.
pub fn blocker_for_rows(
    area: &str,
    size: u64,
    owner: &str,
    rows: &[ClaimRow],
    engine: &BTreeSet<String>,
) -> String {
    let me = owner.trim();
    let holder = claim_owner_of_rows(area, size, rows, engine);
    if holder.is_empty() {
        return String::new();
    }
    if holder.eq_ignore_ascii_case("deferred") {
        return "deferred".to_string();
    }
    if !me.is_empty() && !holder.eq_ignore_ascii_case(me) {
        return format!("claimed by {holder}");
    }
    String::new()
}

/// Why `(area, size)` is off-limits to `owner`, or empty when workable.
pub fn blocker_for(area: &str, size: u64, owner: &str) -> Result<String, crate::Error> {
    blocker_for_with(area, size, owner, None)
}

/// Live `blocker_for` with injectable rows (test seam).
pub fn blocker_for_with(
    area: &str,
    size: u64,
    owner: &str,
    rows: Option<&[ClaimRow]>,
) -> Result<String, crate::Error> {
    let owned;
    let rows = match rows {
        Some(rows) => rows,
        None => {
            owned = load()?;
            &owned
        }
    };
    let areas = units::areas()?;
    let engine = engine_set(&areas);
    Ok(blocker_for_rows(area, size, owner, rows, &engine))
}

pub(super) fn areas_overlap(row_area: &str, area: &str, engine: &BTreeSet<String>) -> bool {
    row_area == area
        || (is_wildcard(row_area) && (is_wildcard(area) || engine.contains(area)))
        || (is_wildcard(area) && engine.contains(row_area))
}

/// Existing claims by OTHER owners (or deferred) whose area and `[lo, hi)` band overlap.
pub fn conflicts_for_rows(
    owner: &str,
    area: &str,
    lo: u64,
    hi: u64,
    rows: &[ClaimRow],
    engine: &BTreeSet<String>,
) -> Vec<ClaimRow> {
    let me = owner.trim();
    rows.iter()
        .filter(|row| {
            if row.owner.eq_ignore_ascii_case(me) && !row.status.eq_ignore_ascii_case("deferred") {
                return false;
            }
            areas_overlap(&row.area, area, engine) && overlaps(lo, hi, row.min_bytes, row.max_bytes)
        })
        .cloned()
        .collect()
}

/// Live `conflicts_for`: reads from `rebyte.db`.
pub fn conflicts_for(
    owner: &str,
    area: &str,
    lo: u64,
    hi: u64,
    rows: Option<&[ClaimRow]>,
) -> Result<Vec<ClaimRow>, crate::Error> {
    let owned;
    let rows = match rows {
        Some(rows) => rows,
        None => {
            owned = load()?;
            &owned
        }
    };
    let areas = units::areas()?;
    Ok(conflicts_for_rows(
        owner,
        area,
        lo,
        hi,
        rows,
        &engine_set(&areas),
    ))
}

/// Active claims by another owner on the SAME area in a non-overlapping band.
pub fn same_area_other_bands_rows(
    owner: &str,
    area: &str,
    lo: u64,
    hi: u64,
    rows: &[ClaimRow],
    engine: &BTreeSet<String>,
) -> Vec<ClaimRow> {
    let me = owner.trim();
    rows.iter()
        .filter(|row| {
            if !row.status.eq_ignore_ascii_case("active")
                || row.owner.eq_ignore_ascii_case(me)
                || row.owner.eq_ignore_ascii_case("deferred")
            {
                return false;
            }
            areas_overlap(&row.area, area, engine)
                && !overlaps(lo, hi, row.min_bytes, row.max_bytes)
        })
        .cloned()
        .collect()
}
