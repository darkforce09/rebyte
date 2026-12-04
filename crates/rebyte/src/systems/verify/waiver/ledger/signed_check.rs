//! Validates that every missed instruction of a `not-covered` report is covered by a signed waiver.

use std::collections::HashSet;
use std::path::Path;

use super::{WaiverEntry, load_ledger};
use crate::systems::verify::emulation_check;
use rebyte_core::number_text::parse_hex;

/// Outcome of validating a row's waiver against a `not-covered` emulator report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaiverCheck {
    /// Waiver does not apply (verdict is not `not-covered`, no waiver, or missed not covered).
    None,
    /// Every missed instruction is in bounds, listed in `row.waiver`, and signed in the operation log.
    Signed { signer: String, count: usize },
    /// `row.waiver` covers the missed instructions, but the operation log has no matching signature.
    Unsigned,
}

fn parse_validated_missed(
    row_addr: u64,
    row_bytes: u64,
    row_waiver: &[u64],
    report: &emulation_check::Report,
) -> Option<HashSet<u64>> {
    if report.verdict != "not-covered" || row_waiver.is_empty() {
        return None;
    }
    // Never waive a truncated missed list or a zero-missed low-run check.
    if report.missed.is_empty()
        || (report.missed_total > 0 && report.missed.len() < report.missed_total)
    {
        return None;
    }
    let mut missed: HashSet<u64> = HashSet::with_capacity(report.missed.len());
    for cell in &report.missed {
        let addr = parse_hex(cell)?;
        missed.insert(addr);
    }
    if missed.is_empty() || missed.len() != report.missed.len() {
        return None;
    }
    let end = row_addr.saturating_add(row_bytes);
    if !missed.iter().all(|&a| a >= row_addr && a < end) {
        return None;
    }
    let row_waived: HashSet<u64> = row_waiver.iter().copied().collect();
    if !missed.is_subset(&row_waived) {
        return None;
    }
    Some(missed)
}

/// Validates whether `row_waiver` promotes `report` from `not-covered` to `equivalent` against
/// preloaded ledger `entries`, requiring every missed instruction to parse cleanly, lie within
/// `[row_addr, row_addr + row_bytes)`, and carry a matching signed ledger record.
pub fn check_signed_waiver_with_entries(
    unit_key: &str,
    row_addr: u64,
    row_bytes: u64,
    row_waiver: &[u64],
    report: &emulation_check::Report,
    entries: &[WaiverEntry],
) -> WaiverCheck {
    let Some(missed) = parse_validated_missed(row_addr, row_bytes, row_waiver, report) else {
        return WaiverCheck::None;
    };
    let end = row_addr.saturating_add(row_bytes);
    for entry in entries {
        if entry.address == row_addr && entry.unit == unit_key {
            let signed_set: HashSet<u64> = entry.instructions.iter().copied().collect();
            let signed_in_bounds = signed_set.iter().all(|&a| a >= row_addr && a < end);
            if signed_in_bounds && missed.is_subset(&signed_set) {
                return WaiverCheck::Signed {
                    signer: entry.signer.clone(),
                    count: missed.len(),
                };
            }
        }
    }
    WaiverCheck::Unsigned
}

/// Validates whether `row_waiver` promotes `report` from `not-covered` to `equivalent`,
/// requiring every missed instruction to lie within `[row_addr, row_addr + row_bytes)` and
/// carry a matching signed waiver in the operation log.
pub fn check_signed_waiver(
    root: &Path,
    unit_key: &str,
    row_addr: u64,
    row_bytes: u64,
    row_waiver: &[u64],
    report: &emulation_check::Report,
) -> Result<WaiverCheck, crate::Error> {
    if parse_validated_missed(row_addr, row_bytes, row_waiver, report).is_none() {
        return Ok(WaiverCheck::None);
    }
    let entries = load_ledger(root)?;
    Ok(check_signed_waiver_with_entries(
        unit_key, row_addr, row_bytes, row_waiver, report, &entries,
    ))
}
