//! `rebyte config show|set`: the project configuration held in the operation log.

use std::time::{SystemTime, UNIX_EPOCH};

use rebyte_core::project::{self, ConfigKey};
use rebyte_core::{db_access as store, job_context, workspace};
use rebyte_storage::{OpBody, PeerKey};

use super::arguments::ConfigAction;
use crate::Error;

pub(super) fn run(action: ConfigAction) -> Result<i32, Error> {
    let root = workspace::root()?;
    match action {
        ConfigAction::Show { key } => {
            let config = project::load_for(&root)?;
            let keys: Vec<ConfigKey> = match key {
                Some(name) => vec![parse_key(&name)?],
                None => ConfigKey::ALL.to_vec(),
            };
            for key in keys {
                job_context::emit_stdout(format!("{} = {}", key.name(), key.show(&config)));
            }
            Ok(0)
        }
        ConfigAction::Set { key, value } => {
            let key = parse_key(&key)?;
            let value = key.encode_text(&value)?;
            let signer = PeerKey::load_or_create(&workspace::peer_key_path_for(&root))?;
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            store::write_db(&root, move |db, _| {
                db.oplog().append(
                    &signer,
                    now,
                    OpBody::ConfigSet {
                        key: key.name().to_string(),
                        value,
                    },
                )
            })?;
            Ok(0)
        }
    }
}

fn parse_key(name: &str) -> Result<ConfigKey, Error> {
    ConfigKey::parse(name).ok_or_else(|| {
        let known: Vec<&str> = ConfigKey::ALL.iter().map(|k| k.name()).collect();
        Error::Service(format!(
            "unknown config key `{name}`; known keys: {}",
            known.join(", ")
        ))
    })
}
