//! Scoped `meta` key/value handle and typed runtime settings stored in `rebyte.db`.

use rusqlite::{OptionalExtension, params};

use super::Database;
use crate::core::schema::{
    META_KEY_APP_IDLE_TIMEOUT_SECS, META_KEY_HISTORY_VERSION, META_KEY_REBUILDABLE_VERSION,
    META_KEY_UNITS_REVISION,
};
use crate::error::{Error, Result, from_sql_u64};

/// Default idle timeout (seconds) for auto-started `rebyte daemon`, stored in `rebyte.db` `meta`.
pub const DEFAULT_APP_IDLE_TIMEOUT_SECS: u64 = 300;

/// Scoped handle for `meta` key/value operations on a [`Database`].
#[derive(Clone, Copy)]
pub struct Meta<'a> {
    db: &'a Database,
}

impl<'a> Meta<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Fetches a raw `meta` table value by key.
    pub fn get(&self, key: &str) -> Result<Option<String>> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("SELECT value FROM meta WHERE key = ?1")?;
        stmt.query_row(params![key], |r| r.get(0))
            .optional()
            .map_err(Error::from)
    }

    /// Inserts or updates a raw `meta` table key/value pair.
    pub fn set(&self, key: &str, value: &str) -> Result<()> {
        let mut stmt = self.db.conn.prepare_cached(
            "INSERT INTO meta (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        )?;
        stmt.execute(params![key, value])?;
        Ok(())
    }

    /// Fetches a raw `cache.cache_meta` key/value entry (disposable cache metadata).
    pub fn cache_get(&self, key: &str) -> Result<Option<String>> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("SELECT value FROM cache.cache_meta WHERE key = ?1")?;
        stmt.query_row(params![key], |r| r.get(0))
            .optional()
            .map_err(Error::from)
    }

    /// Inserts or updates a raw `cache.cache_meta` key/value entry.
    pub fn cache_set(&self, key: &str, value: &str) -> Result<()> {
        let mut stmt = self.db.conn.prepare_cached(
            "INSERT INTO cache.cache_meta (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        )?;
        stmt.execute(params![key, value])?;
        Ok(())
    }

    /// Returns the stored `history_schema_version` from `meta`.
    pub fn history_schema_version(&self) -> Result<u32> {
        self.get(META_KEY_HISTORY_VERSION)?
            .ok_or_else(|| Error::SchemaMismatch {
                message: "missing history_schema_version in meta".to_string(),
            })?
            .trim()
            .parse::<u32>()
            .map_err(|e| Error::SchemaMismatch {
                message: format!("invalid history_schema_version: {e}"),
            })
    }

    /// Returns the stored `rebuildable_schema_version` from `meta`.
    pub fn rebuildable_schema_version(&self) -> Result<u32> {
        self.get(META_KEY_REBUILDABLE_VERSION)?
            .ok_or_else(|| Error::SchemaMismatch {
                message: "missing rebuildable_schema_version in meta".to_string(),
            })?
            .trim()
            .parse::<u32>()
            .map_err(|e| Error::SchemaMismatch {
                message: format!("invalid rebuildable_schema_version: {e}"),
            })
    }

    /// Auto-started `rebyte daemon` idle timeout in seconds (`0` disables idle exit; default 300).
    pub fn app_idle_timeout_secs(&self) -> Result<u64> {
        match self.get(META_KEY_APP_IDLE_TIMEOUT_SECS)? {
            None => Ok(DEFAULT_APP_IDLE_TIMEOUT_SECS),
            Some(raw) => raw.trim().parse::<u64>().map_err(|_| Error::InvalidFormat {
                path: self.db.path.clone(),
                message: format!("invalid meta {META_KEY_APP_IDLE_TIMEOUT_SECS} `{raw}`"),
            }),
        }
    }

    /// Updates `app_idle_timeout_secs` in `meta` (`0` disables idle exit).
    pub fn set_app_idle_timeout_secs(&self, secs: u64) -> Result<()> {
        self.set(META_KEY_APP_IDLE_TIMEOUT_SECS, &secs.to_string())
    }

    /// Returns the monotonic `units_revision` counter stored in `meta` (`0` if absent).
    pub fn units_revision(&self) -> Result<u64> {
        match self.get(META_KEY_UNITS_REVISION)? {
            None => Ok(0),
            Some(raw) => raw.trim().parse::<u64>().map_err(|_| Error::InvalidFormat {
                path: self.db.path.clone(),
                message: format!("invalid meta {META_KEY_UNITS_REVISION} `{raw}`"),
            }),
        }
    }

    /// Atomically increments `units_revision` in `meta` and returns the new revision value.
    pub fn bump_units_revision(&self) -> Result<u64> {
        let mut stmt = self.db.conn.prepare_cached(
            "INSERT INTO meta (key, value) VALUES (?1, '1')
             ON CONFLICT(key) DO UPDATE SET value = CAST(CAST(value AS INTEGER) + 1 AS TEXT)
             RETURNING CAST(value AS INTEGER)",
        )?;
        let next: i64 = stmt.query_row(params![META_KEY_UNITS_REVISION], |r| r.get(0))?;
        from_sql_u64(next, META_KEY_UNITS_REVISION)
    }
}
