//! Loads, formats, and records signed waivers (`waiver.sign`/`waiver.revoke` operations).

mod signed_check;

#[cfg(test)]
mod tests;

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rebyte_core::units as recipe;

pub use signed_check::{WaiverCheck, check_signed_waiver, check_signed_waiver_with_entries};

/// One signed waiver.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct WaiverEntry {
    /// Function start virtual address.
    pub address: u64,
    /// `<area>/<stem>`, e.g. `ai-brain/SuppressCache`.
    pub unit: String,
    /// Sorted, deduplicated instruction addresses ruled unreachable.
    pub instructions: Vec<u64>,
    /// Person who reviewed and signed the waiver (e.g. `Sam`, `David`).
    pub signer: String,
    /// UTC date (`YYYY-MM-DD`) when the waiver was signed.
    pub date: String,
    /// Concise explanation of why the listed instructions cannot be reached.
    pub reason: String,
}

/// Returns the canonical `<area>/<stem>` unit key used in waiver records.
pub fn unit_key(unit: &recipe::UnitFile) -> String {
    format!("{}/{}", unit.area, unit.stem)
}

/// Formats instruction addresses as a sorted, deduplicated comma-separated hex list.
pub fn format_addr_list(addrs: &[u64]) -> String {
    let mut sorted: Vec<u64> = addrs.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    sorted
        .into_iter()
        .map(|a| format!("{a:#x}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// Collapses runs of whitespace in a single waiver text field to single spaces.
pub(in crate::systems::verify::waiver) fn sanitize_field(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Returns today's UTC date formatted as `YYYY-MM-DD`.
pub fn utc_today() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    format!("{year:04}-{m:02}-{d:02}")
}

/// Loads all signed waivers from the checkout's freshness-checked cache in `rebyte.db`.
pub fn load_ledger(root: &Path) -> Result<Vec<WaiverEntry>, crate::Error> {
    let db_path = rebyte_core::db_access::db_path_for(root);
    let worktree = rebyte_core::db_access::worktree_for(root);
    let db = rebyte_core::db_access::open_ro_fresh_at(root, &db_path, &worktree)?;
    let mut entries: Vec<WaiverEntry> = db
        .waivers()
        .list(&worktree)?
        .into_iter()
        .map(|w| WaiverEntry {
            address: w.address,
            unit: w.unit,
            instructions: w.instructions,
            signer: w.signer,
            date: w.date,
            reason: w.reason,
        })
        .collect();
    entries.sort_by(|a, b| (a.address, &a.unit).cmp(&(b.address, &b.unit)));
    Ok(entries)
}

/// Makes `entries` the project's waivers: every difference to the log becomes a `waiver.sign` or
/// `waiver.revoke` operation, signed by this machine's member.
pub fn save_ledger(root: &Path, entries: &[WaiverEntry]) -> Result<(), crate::Error> {
    let db_path = rebyte_core::db_access::db_path_for(root);
    let mut records: Vec<rebyte_storage::WaiverRecord> = entries
        .iter()
        .map(|e| {
            let mut instructions = e.instructions.clone();
            instructions.sort_unstable();
            instructions.dedup();
            rebyte_storage::WaiverRecord {
                address: e.address,
                unit: sanitize_field(&e.unit),
                instructions,
                signer: sanitize_field(&e.signer),
                date: sanitize_field(&e.date),
                reason: sanitize_field(&e.reason),
            }
        })
        .collect();
    records.sort_by(|a, b| (a.address, &a.unit).cmp(&(b.address, &b.unit)));
    let root_owned = root.to_path_buf();
    rebyte_core::db_access::write_db_at(&db_path, move |db| {
        rebyte_core::db_access::log_cache::record_waivers(db, &root_owned, &records)
    })?;
    Ok(())
}
