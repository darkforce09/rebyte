//! Implements `waive revoke`: removes a signed waiver and downgrades `equivalent` rows when needed.

use super::super::ledger::{load_ledger, save_ledger, unit_key};
use super::{resolve_single_unit, row_compile_spec};
use crate::systems::verify::{library_check, unit_check};
use rebyte_core::{CoreContext, FunctionState, workspace as paths};

/// Removes the waiver for `address` in `name` from the ledger and unit file, re-checking and
/// demoting an `equivalent` function back to `review` if it is no longer fully covered.
pub fn revoke_cmd(name: &str, address: u64) -> Result<i32, crate::Error> {
    let root = paths::root()?;
    let ctx = CoreContext::for_root(&root);
    let mut unit = resolve_single_unit(name, address)?;
    let ukey = unit_key(&unit);
    let mut entries = load_ledger(&root)?;
    let before = entries.len();
    entries.retain(|e| !(e.address == address && e.unit == ukey));
    let removed_ledger = entries.len() < before;
    if removed_ledger {
        save_ledger(&root, &entries)?;
    }

    let mut cleared_row = false;
    let mut was_equivalent = false;
    let mut row_snapshot = None;
    if let Some(row) = unit.row_mut(address) {
        if !row.waiver.is_empty() {
            row.waiver.clear();
            cleared_row = true;
        }
        was_equivalent = row.state == FunctionState::Equivalent;
        row_snapshot = Some(row.clone());
    }
    if !removed_ledger && !cleared_row {
        rebyte_core::job_context::emit_stdout(format!(
            "no waiver recorded for {ukey} {address:#x}"
        ));
        return Ok(0);
    }
    rebyte_core::units::save_unit(&unit, &ctx)?;

    if was_equivalent
        && let Some(row_snap) = row_snapshot
        && !row_snap.source.is_empty()
    {
        let verdict = if row_snap
            .source
            .starts_with(library_check::MSVC_SOURCE_PREFIX)
        {
            Some(library_check::verify_msvc_row(&row_snap)?.verdict)
        } else {
            let (src_path, flags, obj_name) =
                row_compile_spec(&root, &unit, &row_snap.source, &row_snap.flags);
            let results = unit_check::judge_with_flags(
                &unit,
                &src_path,
                Some(&[address]),
                &[],
                &flags,
                obj_name.as_deref(),
                unit_check::RUNS,
            )?;
            results.get(&address).map(|res| res.verdict.clone())
        };
        if verdict.as_deref() == Some("not-covered")
            && let Some(row) = unit.row_mut(address)
        {
            row.state = FunctionState::Review;
            rebyte_core::units::save_unit(&unit, &ctx)?;
            rebyte_core::db_access::record_dirty_units(&root)?;
            rebyte_core::job_context::emit_stdout(format!(
                "revoked waiver for {ukey} {address:#x} (state: equivalent -> review)"
            ));
            return Ok(0);
        }
    }
    rebyte_core::db_access::record_dirty_units(&root)?;
    rebyte_core::job_context::emit_stdout(format!("revoked waiver for {ukey} {address:#x}"));
    Ok(0)
}
