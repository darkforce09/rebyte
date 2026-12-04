//! Records dirty units and creates a local git commit for one reconstructed area, carrying the
//! data state it was made at as a `Rebyte-Data:` trailer.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

use crate::runtime::git;

/// Stages and commits changes strictly scoped to `area`'s existing `engine/{src,include}/<area>`
/// folders inside `root`, never touching unrelated staged files and no-oping when none exist or differ.
/// Returns `Ok(true)` if a commit was created and `Ok(false)` if there was nothing to commit.
pub(in crate::systems::model_loop) fn commit_area_with_message(
    root: &Path,
    area: &str,
    build_message: impl FnOnce() -> Result<String, crate::Error>,
) -> Result<bool, crate::Error> {
    let folders = [
        format!("engine/src/{area}"),
        format!("engine/include/{area}"),
    ];
    let present: Vec<&str> = folders
        .iter()
        .filter(|folder| root.join(folder).exists())
        .map(String::as_str)
        .collect();
    if present.is_empty() || !git::has_changes(root, &present)? {
        return Ok(false);
    }
    let message = build_message()?;
    git::stage_paths(root, &present)?;
    git::commit_only(root, &present, &message, true)?;
    Ok(true)
}

/// Records dirty units and commits the area's files when they changed; never pushes.
pub fn commit_area(area: &str) -> Result<(), crate::Error> {
    let root = paths::root()?;
    rebyte_core::db_access::record_dirty_units(&root)?;
    let mut summary_counts = (0u64, 0u64);
    let committed = commit_area_with_message(&root, area, || {
        let mut total = 0u64;
        let mut done = 0u64;
        for unit in recipe::units(Some(area))? {
            for row in &unit.rows {
                total += 1;
                if row.state.is_done() {
                    done += 1;
                }
            }
        }
        summary_counts = (done, total);
        let state = mark_data_state(&root)?;
        Ok(format!(
            "Reconstruct {area}: {done} of {total} functions accepted\n\nRebyte-Data: {state}"
        ))
    })?;
    if committed {
        let (done, total) = summary_counts;
        rebyte_core::job_context::emit_stdout(format!(
            "committed {area}: {done} of {total} functions accepted"
        ));
    }
    Ok(())
}

/// Records the current data state (`state.mark`) and returns its id for the commit trailer.
fn mark_data_state(root: &Path) -> Result<String, crate::Error> {
    let key = rebyte_storage::PeerKey::load_or_create(&paths::peer_key_path_for(root))?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    Ok(rebyte_core::db_access::write_db(root, move |db, _| {
        db.oplog().mark_state(&key, now)
    })?)
}
