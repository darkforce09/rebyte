//! Scoped handle (`Undname`) for shared workstation cache operations on `undname`.

use std::collections::HashMap;

use rusqlite::{OptionalExtension, params};

use crate::core::Database;
use crate::error::{Error, Result};

const UPSERT_UNDNAME_SQL: &str = "\
INSERT INTO cache.undname (decorated, undecorated) VALUES (?1, ?2)
ON CONFLICT(decorated) DO UPDATE SET undecorated = excluded.undecorated";

/// Scoped handle for the shared `undname` MSVC demangled-symbol cache table.
#[derive(Clone, Copy)]
pub struct Undname<'a> {
    db: &'a Database,
}

impl<'a> Undname<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Fetches a cached demangled symbol string for `decorated`.
    pub fn get(&self, decorated: &str) -> Result<Option<String>> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("SELECT undecorated FROM cache.undname WHERE decorated = ?1")?;
        stmt.query_row(params![decorated], |r| r.get(0))
            .optional()
            .map_err(Error::from)
    }

    /// Inserts or updates one `decorated -> undecorated` symbol mapping in `cache.undname`.
    pub fn upsert(&self, decorated: &str, undecorated: &str) -> Result<()> {
        let mut stmt = self.db.conn.prepare_cached(UPSERT_UNDNAME_SQL)?;
        stmt.execute(params![decorated, undecorated])?;
        Ok(())
    }

    /// Loads every cached `decorated -> undecorated` mapping from `cache.undname`.
    pub fn load_all(&self) -> Result<HashMap<String, String>> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("SELECT decorated, undecorated FROM cache.undname")?;
        let mut rows = stmt.query([])?;
        let mut out = HashMap::new();
        while let Some(r) = rows.next()? {
            out.insert(r.get(0)?, r.get(1)?);
        }
        Ok(out)
    }

    /// Upserts a batch of `decorated -> undecorated` mappings in one transaction using a single
    /// cached statement.
    pub fn upsert_batch(&self, entries: &[(String, String)]) -> Result<usize> {
        if entries.is_empty() {
            return Ok(0);
        }
        self.db.with_transaction(|db| {
            let mut stmt = db.conn.prepare_cached(UPSERT_UNDNAME_SQL)?;
            for (decorated, undecorated) in entries {
                stmt.execute(params![decorated, undecorated])?;
            }
            Ok(entries.len())
        })
    }
}
