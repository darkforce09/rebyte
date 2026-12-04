//! Shared lightweight test fixtures for `rebyte_core` unit tests.

#![allow(dead_code)]

use std::path::Path;

use rebyte_storage::{Database, FunctionRow, FunctionState, OpBody, PeerKey, UnitDoc};

use crate::resources::db_access::log_cache;
use crate::resources::workspace::{ROOT_MARKER, peer_key_path_for};

/// Builds a minimal single-function [`UnitDoc`] fixture for storage and freshness tests.
pub(super) fn sample_unit_doc(area: &str, stem: &str, address: u64) -> UnitDoc {
    UnitDoc {
        area: area.to_string(),
        stem: stem.to_string(),
        class_name: stem.to_string(),
        rows: vec![FunctionRow {
            address,
            bytes: 9,
            state: FunctionState::Open,
            source: String::new(),
            symbol: String::new(),
            flags: String::new(),
            waiver: Vec::new(),
            updated_at: 0,
        }],
    }
}

/// Records `unit` in the operation log of `db_path`, signed with the checkout's peer key (which
/// starts the log when it is empty).
pub(super) fn log_unit_fixture(root: &Path, db_path: &Path, unit: &UnitDoc) {
    let db = Database::open_rw(db_path).unwrap();
    let key = PeerKey::load_or_create(&peer_key_path_for(root)).unwrap();
    if db.oplog().peers().unwrap().is_empty() {
        db.oplog()
            .append(&key, 1, OpBody::PeerGenesis { name: "Sam".into() })
            .unwrap();
    }
    db.units().upsert_doc("fixture", unit, true, 0).unwrap();
    log_cache::record_dirty_units(&db, "fixture", root).unwrap();
}

/// Creates a temporary repository checkout containing `.repository_root` and a `.git/` directory.
pub(super) fn create_temp_checkout() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join(".git")).unwrap();
    std::fs::write(dir.path().join(ROOT_MARKER), "marker\n").unwrap();
    dir
}

/// Appends `config.set` operations for `(key, text)` pairs to the log of `root`'s `rebyte.db`.
pub(super) fn log_config_fixture(root: &Path, pairs: &[(&str, &str)]) {
    use crate::resources::project::ConfigKey;
    let db = Database::open_rw(&crate::resources::workspace::rebyte_db_path_for(root)).unwrap();
    let key = PeerKey::load_or_create(&peer_key_path_for(root)).unwrap();
    if db.oplog().peers().unwrap().is_empty() {
        db.oplog()
            .append(&key, 1, OpBody::PeerGenesis { name: "Sam".into() })
            .unwrap();
    }
    for (index, (name, text)) in pairs.iter().enumerate() {
        let value = ConfigKey::parse(name).unwrap().encode_text(text).unwrap();
        db.oplog()
            .append(
                &key,
                2 + index as u64,
                OpBody::ConfigSet {
                    key: (*name).to_string(),
                    value,
                },
            )
            .unwrap();
    }
}
