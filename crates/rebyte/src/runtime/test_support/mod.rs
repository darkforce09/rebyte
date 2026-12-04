//! Fixtures shared by unit tests: a started operation log and project configuration in a
//! temporary checkout's `rebyte.db`.

use std::path::Path;

use rebyte_core::project::{ConfigKey, ProjectConfig};
use rebyte_storage::{Database, OpBody, PeerKey};

/// Opens `root`'s `rebyte.db`, starting its log with this checkout's key as owner `Sam`.
pub(crate) fn start_log(root: &Path) -> (Database, PeerKey) {
    let db_path = rebyte_core::db_access::db_path_for(root);
    let db = Database::open_rw(&db_path).expect("open fixture rebyte.db");
    let key = PeerKey::load_or_create(&rebyte_core::workspace::peer_key_path_for(root))
        .expect("fixture peer key");
    if db.oplog().peers().expect("peers").is_empty() {
        db.oplog()
            .append(&key, 1, OpBody::PeerGenesis { name: "Sam".into() })
            .expect("genesis");
    }
    (db, key)
}

/// A configuration with `(key, text)` pairs set on top of the defaults.
pub(crate) fn config(pairs: &[(&str, &str)]) -> ProjectConfig {
    let mut config = ProjectConfig::default();
    for (name, text) in pairs {
        let key = ConfigKey::parse(name).expect("config key");
        key.apply(&mut config, &key.encode_text(text).expect("config value"))
            .expect("apply config");
    }
    config
}

/// Records `(key, text)` pairs as `config.set` operations in `root`'s `rebyte.db`.
pub(crate) fn log_config(root: &Path, pairs: &[(&str, &str)]) {
    let (db, key) = start_log(root);
    for (at, (name, text)) in pairs.iter().enumerate() {
        let value = ConfigKey::parse(name)
            .expect("config key")
            .encode_text(text)
            .expect("config value");
        db.oplog()
            .append(
                &key,
                10 + at as u64,
                OpBody::ConfigSet {
                    key: (*name).to_string(),
                    value,
                },
            )
            .expect("config.set");
    }
}
