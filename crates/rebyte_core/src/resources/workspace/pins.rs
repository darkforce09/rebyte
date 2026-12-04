//! SHA-256 pins of the external inputs every clone must have byte for byte (the game executable,
//! the Ghidra export, the MSVC binaries), read from the operation log (`pin.set`).

use std::collections::BTreeMap;
use std::path::Path;

use rebyte_storage::Database;

use crate::{Error, db_access};

/// Pins of `root`'s project as `name -> digest`.
pub fn pins_for(root: &Path) -> Result<BTreeMap<String, String>, Error> {
    let db_path = db_access::db_path_for(root);
    let db = Database::open_ro(&db_path).map_err(|err| {
        Error::Message(format!(
            "reading pins from {}: {err} (the project data has not been synced to this machine)",
            db_path.display()
        ))
    })?;
    Ok(db.oplog().pins()?.into_iter().collect())
}
