//! Reads of the state the operation log derives: members, claims, waivers, classes, verdicts,
//! configuration, pins and planted bugs.

use rusqlite::params;

use super::keys::PeerId;
use super::op::{Hlc, PlantedBug, Role, decode};
use super::store::{OpLog, peer_from_row};
use crate::error::{Result, from_sql_u64, to_sql_i64};

/// Peer membership row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerRecord {
    pub peer: PeerId,
    pub name: String,
    pub role: Role,
    pub active: bool,
}

/// Claim row derived from the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogClaim {
    pub area: String,
    pub min_bytes: u64,
    pub max_bytes: u64,
    pub owner: String,
    pub status: String,
    pub note: String,
}

/// Waiver row derived from the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogWaiver {
    pub address: u64,
    pub unit: String,
    pub instructions: Vec<u64>,
    pub signer: String,
    pub signed: Hlc,
    pub reason: String,
}

/// A declared class: `stem` names its source file, `class` is the class name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogClass {
    pub area: String,
    pub stem: String,
    pub class: String,
}

/// A function's class placement and size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogFunction {
    pub address: u64,
    pub area: String,
    pub stem: String,
    pub bytes: u64,
}

/// Verdict recorded for a function at one source hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogVerdict {
    pub state: String,
    pub source: String,
    pub symbol: String,
    pub flags: String,
}

impl OpLog<'_> {
    /// Every peer ever added, active or not.
    pub fn peers(&self) -> Result<Vec<PeerRecord>> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("SELECT peer, name, role, active FROM log_peers ORDER BY name, peer")?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            let role: String = row.get(2)?;
            out.push(PeerRecord {
                peer: peer_from_row(row, 0)?,
                name: row.get(1)?,
                role: Role::parse(&role)?,
                active: row.get::<_, i64>(3)? != 0,
            });
        }
        Ok(out)
    }

    /// All claims, ordered by area then range.
    pub fn claims(&self) -> Result<Vec<LogClaim>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT area, min_bytes, max_bytes, owner, status, note FROM log_claims
             ORDER BY area, min_bytes, max_bytes, owner",
        )?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            out.push(LogClaim {
                area: row.get(0)?,
                min_bytes: from_sql_u64(row.get(1)?, "log_claims.min_bytes")?,
                max_bytes: from_sql_u64(row.get(2)?, "log_claims.max_bytes")?,
                owner: row.get(3)?,
                status: row.get(4)?,
                note: row.get(5)?,
            });
        }
        Ok(out)
    }

    /// All waivers, ordered by address.
    pub fn waivers(&self) -> Result<Vec<LogWaiver>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT address, unit, instructions, signer, signed_hlc, reason FROM log_waivers
             ORDER BY address",
        )?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            let instructions: Vec<u8> = row.get(2)?;
            out.push(LogWaiver {
                address: from_sql_u64(row.get(0)?, "log_waivers.address")?,
                unit: row.get(1)?,
                instructions: decode(&instructions)?,
                signer: row.get(3)?,
                signed: Hlc(from_sql_u64(row.get(4)?, "log_waivers.signed_hlc")?),
                reason: row.get(5)?,
            });
        }
        Ok(out)
    }

    /// Every class in the log, sorted by area then stem.
    pub fn classes(&self) -> Result<Vec<LogClass>> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("SELECT area, stem, class FROM log_units ORDER BY area, stem")?;
        let rows = stmt.query_map([], |r| {
            Ok(LogClass {
                area: r.get(0)?,
                stem: r.get(1)?,
                class: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Every function's class placement and size, sorted by address.
    pub fn functions(&self) -> Result<Vec<LogFunction>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT address, area, stem, bytes FROM log_functions ORDER BY address",
        )?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            out.push(LogFunction {
                address: from_sql_u64(row.get(0)?, "log_functions.address")?,
                area: row.get(1)?,
                stem: row.get(2)?,
                bytes: from_sql_u64(row.get(3)?, "log_functions.bytes")?,
            });
        }
        Ok(out)
    }

    /// Every recorded verdict as `(address, source hash, verdict)`, oldest first per address.
    pub fn verdicts(&self) -> Result<Vec<(u64, [u8; 32], LogVerdict)>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT address, source_hash, state, source, symbol, flags FROM log_verdicts
             ORDER BY address, hlc",
        )?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            let hash: Vec<u8> = row.get(1)?;
            let hash: [u8; 32] = hash.try_into().map_err(|_| {
                crate::Error::OpLog("stored source hash is not 32 bytes".to_string())
            })?;
            out.push((
                from_sql_u64(row.get(0)?, "log_verdicts.address")?,
                hash,
                LogVerdict {
                    state: row.get(2)?,
                    source: row.get(3)?,
                    symbol: row.get(4)?,
                    flags: row.get(5)?,
                },
            ));
        }
        Ok(out)
    }

    /// Verdict recorded for `address` at `source_hash`.
    pub fn verdict(&self, address: u64, source_hash: &[u8; 32]) -> Result<Option<LogVerdict>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT state, source, symbol, flags FROM log_verdicts
             WHERE address = ?1 AND source_hash = ?2",
        )?;
        let mut rows = stmt.query(params![
            to_sql_i64(address, "address")?,
            source_hash.as_slice()
        ])?;
        match rows.next()? {
            Some(row) => Ok(Some(LogVerdict {
                state: row.get(0)?,
                source: row.get(1)?,
                symbol: row.get(2)?,
                flags: row.get(3)?,
            })),
            None => Ok(None),
        }
    }

    /// Raw encoded value of a project configuration key.
    pub fn config(&self, key: &str) -> Result<Option<Vec<u8>>> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("SELECT value FROM log_config WHERE key = ?1")?;
        let mut rows = stmt.query(params![key])?;
        Ok(match rows.next()? {
            Some(row) => Some(row.get(0)?),
            None => None,
        })
    }

    /// Every project configuration key with its raw encoded value, sorted by key.
    pub fn configs(&self) -> Result<Vec<(String, Vec<u8>)>> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("SELECT key, value FROM log_config ORDER BY key")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// All pins as `(name, digest)`, sorted by name.
    pub fn pins(&self) -> Result<Vec<(String, String)>> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("SELECT name, digest FROM log_pins ORDER BY name")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// All planted bugs, in the order they were added.
    pub fn planted_bugs(&self) -> Result<Vec<PlantedBug>> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("SELECT class, address, old, new FROM log_bugs ORDER BY rowid")?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            out.push(PlantedBug {
                class: row.get(0)?,
                address: from_sql_u64(row.get(1)?, "log_bugs.address")?,
                old: row.get(2)?,
                new: row.get(3)?,
            });
        }
        Ok(out)
    }
}
