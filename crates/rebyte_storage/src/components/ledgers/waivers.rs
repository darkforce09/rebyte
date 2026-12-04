//! Scoped handle (`Waivers`) for branch-scoped `waivers` table operations.

use std::borrow::Cow;

use rusqlite::params;

use crate::core::Database;
use crate::core::hex::{decode_hex_list_json, encode_hex_list_json};
use crate::error::{Error, Result, from_sql_u64, to_sql_i64};

/// Signed unreachable-instruction waiver (`waivers`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaiverRecord {
    pub address: u64,
    pub unit: String,
    pub instructions: Vec<u64>,
    pub signer: String,
    pub date: String,
    pub reason: String,
}

/// Scoped handle for branch-scoped signed `waivers` rows.
#[derive(Clone, Copy)]
pub struct Waivers<'a> {
    db: &'a Database,
}

impl<'a> Waivers<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Replaces all `waivers` rows for `worktree` inside an active transaction.
    pub(crate) fn replace_in_tx(&self, worktree: &str, waivers: &[WaiverRecord]) -> Result<()> {
        {
            let mut del = self
                .db
                .conn
                .prepare_cached("DELETE FROM cache.waivers WHERE worktree = ?1")?;
            del.execute(params![worktree])?;
        }
        if !waivers.is_empty() {
            let mut stmt = self.db.conn.prepare_cached(
                "INSERT INTO cache.waivers (worktree, address, unit, instructions_json, signer, date, reason)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for w in waivers {
                let instructions_json: Cow<'static, str> = if w.instructions.is_empty() {
                    Cow::Borrowed("[]")
                } else {
                    Cow::Owned(encode_hex_list_json(&w.instructions))
                };
                stmt.execute(params![
                    worktree,
                    to_sql_i64(w.address, "waivers.address")?,
                    w.unit,
                    instructions_json.as_ref(),
                    w.signer,
                    w.date,
                    w.reason,
                ])?;
            }
        }
        Ok(())
    }

    /// Atomically replaces all `waivers` rows for `worktree`.
    pub fn replace(&self, worktree: &str, waivers: &[WaiverRecord]) -> Result<()> {
        self.db
            .with_transaction(|db| Waivers::new(db).replace_in_tx(worktree, waivers))
    }

    /// Lists all signed `waivers` rows for `worktree`, ordered by `(address ASC, unit ASC)`.
    pub fn list(&self, worktree: &str) -> Result<Vec<WaiverRecord>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT address, unit, instructions_json, signer, date, reason
             FROM cache.waivers
             WHERE worktree = ?1
             ORDER BY address ASC, unit ASC",
        )?;
        let mut rows = stmt.query(params![worktree])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            let instructions_raw = r.get_ref(2)?.as_str().map_err(|e| {
                Error::from(rusqlite::Error::FromSqlConversionFailure(
                    2,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                ))
            })?;
            let instructions = if instructions_raw == "[]" || instructions_raw.is_empty() {
                Vec::new()
            } else {
                decode_hex_list_json(instructions_raw)?
            };
            out.push(WaiverRecord {
                address: from_sql_u64(r.get(0)?, "waivers.address")?,
                unit: r.get(1)?,
                instructions,
                signer: r.get(3)?,
                date: r.get(4)?,
                reason: r.get(5)?,
            });
        }
        Ok(out)
    }
}
