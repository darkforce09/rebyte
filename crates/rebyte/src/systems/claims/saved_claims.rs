//! Loading claims from the checkout's cache of the operation log and saving them as operations.

use rebyte_core::{db_access as db_store, workspace as paths};
use rebyte_storage::ClaimRecord as ClaimRow;

/// Reads all claim rows from freshness-checked `rebyte.db`.
pub fn load() -> Result<Vec<ClaimRow>, crate::Error> {
    let root = paths::root()?;
    let (db, worktree) = db_store::open_ro_fresh(&root)?;
    Ok(db.claims().list(&worktree)?)
}

/// Makes `rows` the project's claims: every difference to the log becomes a `claim.add` or
/// `claim.drop` operation. Returns the number of operations appended.
pub fn save(rows: &[ClaimRow]) -> Result<usize, crate::Error> {
    let root = paths::root()?;
    let owned_rows = rows.to_vec();
    let root_owned = root.clone();
    Ok(db_store::write_db(&root, move |db, _| {
        db_store::log_cache::record_claims(db, &root_owned, &owned_rows)
    })?)
}
