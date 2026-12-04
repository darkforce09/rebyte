//! Per-root cached loader of the project configuration from the operation log in `rebyte.db`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::SystemTime;

use rebyte_storage::Database;

use super::keys::ConfigKey;
use super::schema::ProjectConfig;
use crate::{Error, db_access, workspace};

/// Sizes and modification times of `rebyte.db` and its WAL: any write changes one of them.
type DbStamp = [(u64, Option<SystemTime>); 2];

struct CachedConfig {
    stamp: DbStamp,
    config: Arc<ProjectConfig>,
}

fn config_cache() -> &'static RwLock<HashMap<PathBuf, CachedConfig>> {
    static CACHE: OnceLock<RwLock<HashMap<PathBuf, CachedConfig>>> = OnceLock::new();
    CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

fn file_stamp(path: &Path) -> (u64, Option<SystemTime>) {
    std::fs::metadata(path)
        .map(|meta| (meta.len(), meta.modified().ok()))
        .unwrap_or((0, None))
}

fn db_stamp(db_path: &Path) -> DbStamp {
    let mut wal = db_path.as_os_str().to_owned();
    wal.push("-wal");
    [file_stamp(db_path), file_stamp(Path::new(&wal))]
}

/// Clears the process-wide configuration cache (primarily for tests).
pub fn clear_cache() {
    let mut guard = config_cache()
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.clear();
}

/// Reads the project configuration from the log in `db`.
pub fn from_db(db: &Database) -> Result<ProjectConfig, Error> {
    ConfigKey::build(&db.oplog().configs()?)
}

/// Loads and caches the project configuration of `root`'s `rebyte.db`. Without a database, or
/// with no configuration in the log, every field keeps its default.
pub fn load_for(root: &Path) -> Result<Arc<ProjectConfig>, Error> {
    let db_path = db_access::db_path_for(root);
    let stamp = db_stamp(&db_path);
    {
        let guard = config_cache()
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(entry) = guard.get(&db_path)
            && entry.stamp == stamp
        {
            return Ok(Arc::clone(&entry.config));
        }
    }
    let config = if stamp[0].1.is_some() {
        match Database::open_ro(&db_path) {
            Ok(db) => match from_db(&db) {
                Ok(config) => config,
                // A database whose log tables do not exist yet holds no configuration.
                Err(Error::Storage(rebyte_storage::Error::Sql { .. })) => ProjectConfig::default(),
                Err(err) => return Err(err),
            },
            Err(_) => ProjectConfig::default(),
        }
    } else {
        ProjectConfig::default()
    };
    let config = Arc::new(config);
    let mut guard = config_cache()
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.insert(
        db_path,
        CachedConfig {
            stamp,
            config: Arc::clone(&config),
        },
    );
    Ok(config)
}

/// Loads `root`'s project configuration, falling back to the defaults on any error.
pub fn load_for_or_default(root: &Path) -> Arc<ProjectConfig> {
    load_for(root).unwrap_or_else(|_| Arc::new(ProjectConfig::default()))
}

thread_local! {
    static THREAD_ACTIVE: RefCell<Option<Arc<ProjectConfig>>> = const { RefCell::new(None) };
}

/// Makes [`active`] return `config` on the calling thread (`None` restores the checkout's
/// configuration). Tests use it to run code that reads the active project against a fixture.
pub fn set_thread_active(config: Option<ProjectConfig>) {
    THREAD_ACTIVE.with(|slot| *slot.borrow_mut() = config.map(Arc::new));
}

/// Loads the active checkout's project configuration (the defaults if no repository is active).
pub fn active() -> Arc<ProjectConfig> {
    if let Some(config) = THREAD_ACTIVE.with(|slot| slot.borrow().clone()) {
        return config;
    }
    workspace::root()
        .ok()
        .and_then(|root| load_for(&root).ok())
        .unwrap_or_else(|| Arc::new(ProjectConfig::default()))
}
