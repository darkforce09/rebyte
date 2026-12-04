//! `OpLog` handle: append local operations, accept remote ones, and read the derived state.

use std::collections::BTreeMap;

use rusqlite::{Row, params};

use super::apply::{self, state_id};
use super::keys::{PeerId, PeerKey};
use super::op::{Hlc, Op, OpBody, decode, encode};
use crate::core::Database;
use crate::error::{Error, Result, from_sql_u64, to_sql_i64};

/// Highest `seq` seen per author. Two peers with equal vectors hold the same operations.
pub type VersionVector = BTreeMap<PeerId, u64>;

/// Result of [`OpLog::insert_remote`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RemoteSummary {
    /// Operations that were new to this peer.
    pub inserted: usize,
    /// True when a late operation forced a full replay of the state.
    pub rebuilt: bool,
}

/// An operation the rules rejected, with the reason every peer computes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RejectedOp {
    pub author: PeerId,
    pub seq: u64,
    pub kind: String,
    pub reason: String,
}

/// Scoped handle over the `ops` table and the `log_*` state it derives.
#[derive(Clone, Copy)]
pub struct OpLog<'a> {
    pub(super) db: &'a Database,
}

impl<'a> OpLog<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Signs `body` as the next operation of `key` and applies it.
    ///
    /// An operation the rules reject is not stored; the reason comes back as `Error::OpLog`.
    pub fn append(&self, key: &PeerKey, now_ms: u64, body: OpBody) -> Result<Op> {
        self.db.with_transaction(|db| {
            let conn = &db.conn;
            let author = key.id();
            let seq = max_seq(db, &author)?.map_or(1, |s| s + 1);
            let last: i64 =
                conn.query_row("SELECT COALESCE(MAX(hlc), 0) FROM ops", [], |r| r.get(0))?;
            let hlc = Hlc::next(now_ms, Hlc(from_sql_u64(last, "ops.hlc")?));
            let op = Op::sign(key, seq, hlc, body)?;
            insert_row(db, &op)?;
            match apply::apply(conn, &op)? {
                Ok(()) => Ok(op),
                Err(reason) => Err(Error::OpLog(format!(
                    "{} rejected: {reason}",
                    op.body.kind()
                ))),
            }
        })
    }

    /// Stores operations received from another peer and applies them.
    ///
    /// Each author's operations must continue its sequence without gaps. A forged signature or a
    /// different operation under an existing `(author, seq)` fails the whole batch.
    pub fn insert_remote(&self, ops: &[Op]) -> Result<RemoteSummary> {
        let mut sorted: Vec<&Op> = ops.iter().collect();
        sorted.sort_by_key(|op| (op.author, op.seq));
        self.db.with_transaction(|db| {
            let mut next: BTreeMap<PeerId, u64> = BTreeMap::new();
            let mut fresh = Vec::new();
            for op in sorted {
                if !op.verify() {
                    return Err(Error::OpLog(format!(
                        "bad signature on {:?} seq {}",
                        op.author, op.seq
                    )));
                }
                if let Some(existing) = load_op(db, &op.author, op.seq)? {
                    if existing != *op {
                        return Err(Error::OpLog(format!(
                            "{:?} signed two different operations as seq {}",
                            op.author, op.seq
                        )));
                    }
                    continue;
                }
                let expected = match next.get(&op.author) {
                    Some(n) => *n,
                    None => max_seq(db, &op.author)?.map_or(1, |s| s + 1),
                };
                if op.seq != expected {
                    return Err(Error::OpLog(format!(
                        "{:?} seq {} arrived before seq {expected}",
                        op.author, op.seq
                    )));
                }
                next.insert(op.author, expected + 1);
                fresh.push(op);
            }
            if fresh.is_empty() {
                return Ok(RemoteSummary::default());
            }
            let newest = newest_key(db)?;
            fresh.sort_by_key(|op| op.order_key());
            let late = newest.is_some_and(|key| fresh[0].order_key() < key);
            for op in &fresh {
                insert_row(db, op)?;
            }
            if late {
                apply::rebuild(&db.conn)?;
            } else {
                for op in &fresh {
                    let outcome = apply::apply(&db.conn, op)?;
                    set_outcome(db, op, &outcome)?;
                }
            }
            Ok(RemoteSummary {
                inserted: fresh.len(),
                rebuilt: late,
            })
        })
    }

    /// Clears and replays the whole state from `ops`.
    pub fn rebuild(&self) -> Result<()> {
        self.db.with_transaction(|db| apply::rebuild(&db.conn))
    }

    /// Highest `seq` held per author.
    pub fn version_vector(&self) -> Result<VersionVector> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("SELECT author, MAX(seq) FROM ops GROUP BY author")?;
        let mut rows = stmt.query([])?;
        let mut out = VersionVector::new();
        while let Some(row) = rows.next()? {
            out.insert(
                peer_from_row(row, 0)?,
                from_sql_u64(row.get(1)?, "ops.seq")?,
            );
        }
        Ok(out)
    }

    /// Operations this peer holds that a peer at `known` lacks, per author in `seq` order.
    pub fn ops_after(&self, known: &VersionVector) -> Result<Vec<Op>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT author, seq, hlc, body, signature FROM ops WHERE author = ?1 AND seq > ?2
             ORDER BY seq",
        )?;
        let mut out = Vec::new();
        for (author, held) in self.version_vector()? {
            let seen = known.get(&author).copied().unwrap_or(0);
            if seen >= held {
                continue;
            }
            let mut rows =
                stmt.query(params![author.0.as_slice(), to_sql_i64(seen, "ops.seq")?])?;
            while let Some(row) = rows.next()? {
                out.push(row_to_op(row)?);
            }
        }
        Ok(out)
    }

    /// Number of operations held.
    pub fn op_count(&self) -> Result<u64> {
        let count: i64 = self
            .db
            .conn
            .query_row("SELECT COUNT(*) FROM ops", [], |r| r.get(0))?;
        from_sql_u64(count, "ops count")
    }

    /// Id of the current data state (SHA-256 of the version vector).
    pub fn state_id(&self) -> Result<String> {
        let vector: Vec<_> = self.version_vector()?.into_iter().collect();
        state_id(&vector)
    }

    /// Changes whenever an operation is added: the operation count and the data state id.
    pub fn stamp(&self) -> Result<String> {
        let count: i64 = self
            .db
            .conn
            .query_row("SELECT COUNT(*) FROM ops", [], |r| r.get(0))?;
        Ok(format!("{count}:{}", self.state_id()?))
    }

    /// The version vector without each author's trailing `state.mark` operations: marking a
    /// state does not change the data, so it does not change the data state either.
    pub fn data_vector(&self) -> Result<VersionVector> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("SELECT kind FROM ops WHERE author = ?1 AND seq = ?2")?;
        let mut out = VersionVector::new();
        for (author, mut seq) in self.version_vector()? {
            while seq > 0 {
                let kind: String = stmt.query_row(
                    params![author.0.as_slice(), to_sql_i64(seq, "ops.seq")?],
                    |r| r.get(0),
                )?;
                if kind != "state.mark" {
                    break;
                }
                seq -= 1;
            }
            if seq > 0 {
                out.insert(author, seq);
            }
        }
        Ok(out)
    }

    /// Id of the current data state: the id a commit trailer gets now.
    pub fn data_state_id(&self) -> Result<String> {
        let vector: Vec<_> = self.data_vector()?.into_iter().collect();
        state_id(&vector)
    }

    /// Makes the current data state resolvable by every peer and returns its id. Appends a
    /// `state.mark` only when no peer has marked this state yet.
    pub fn mark_state(&self, key: &PeerKey, now_ms: u64) -> Result<String> {
        let vector: Vec<_> = self.data_vector()?.into_iter().collect();
        let id = state_id(&vector)?;
        if self.resolve_state(&id)?.is_none() {
            self.append(key, now_ms, OpBody::StateMark { vector })?;
        }
        Ok(id)
    }

    /// Version vector of a data state recorded by `state.mark`.
    pub fn resolve_state(&self, id: &str) -> Result<Option<VersionVector>> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("SELECT vector FROM log_data_states WHERE id = ?1")?;
        let mut rows = stmt.query(params![id])?;
        match rows.next()? {
            Some(row) => {
                let bytes: Vec<u8> = row.get(0)?;
                let vector: Vec<(PeerId, u64)> = decode(&bytes)?;
                Ok(Some(vector.into_iter().collect()))
            }
            None => Ok(None),
        }
    }

    /// An in-memory database holding only the operations inside `vector`, with state rebuilt.
    pub fn snapshot_at(&self, vector: &VersionVector) -> Result<Database> {
        let snapshot = Database::open_in_memory()?;
        self.copy_into(&snapshot, vector)?;
        Ok(snapshot)
    }

    /// Writes a new `rebyte.db` at `path` holding only the operations inside `vector`, with
    /// state rebuilt. Fails when `path` already exists.
    pub fn snapshot_to(&self, vector: &VersionVector, path: &std::path::Path) -> Result<()> {
        if path.exists() {
            return Err(Error::OpLog(format!("{} already exists", path.display())));
        }
        let snapshot = Database::open_rw(path)?;
        self.copy_into(&snapshot, vector)
    }

    fn copy_into(&self, target: &Database, vector: &VersionVector) -> Result<()> {
        let ops: Vec<Op> = self
            .ops_after(&VersionVector::new())?
            .into_iter()
            .filter(|op| vector.get(&op.author).is_some_and(|max| op.seq <= *max))
            .collect();
        target.with_transaction(|db| {
            for op in &ops {
                insert_row(db, op)?;
            }
            apply::rebuild(&db.conn)
        })
    }

    /// Operations the rules rejected, in apply order.
    pub fn rejected(&self) -> Result<Vec<RejectedOp>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT author, seq, kind, reason FROM ops WHERE accepted = 0 ORDER BY hlc, author, seq",
        )?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            out.push(RejectedOp {
                author: peer_from_row(row, 0)?,
                seq: from_sql_u64(row.get(1)?, "ops.seq")?,
                kind: row.get(2)?,
                reason: row.get(3)?,
            });
        }
        Ok(out)
    }
}

pub(crate) fn row_to_op(row: &Row<'_>) -> Result<Op> {
    let body: Vec<u8> = row.get(3)?;
    let signature: Vec<u8> = row.get(4)?;
    Ok(Op {
        author: peer_from_row(row, 0)?,
        seq: from_sql_u64(row.get(1)?, "ops.seq")?,
        hlc: Hlc(from_sql_u64(row.get(2)?, "ops.hlc")?),
        body: decode(&body)?,
        signature: signature
            .try_into()
            .map_err(|_| Error::OpLog("stored signature is not 64 bytes".to_string()))?,
    })
}

pub(super) fn peer_from_row(row: &Row<'_>, index: usize) -> Result<PeerId> {
    let bytes: Vec<u8> = row.get(index)?;
    bytes
        .try_into()
        .map(PeerId)
        .map_err(|_| Error::OpLog("stored peer id is not 32 bytes".to_string()))
}

fn insert_row(db: &Database, op: &Op) -> Result<()> {
    db.conn.execute(
        "INSERT INTO ops (author, seq, hlc, kind, body, signature) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            op.author.0.as_slice(),
            to_sql_i64(op.seq, "ops.seq")?,
            to_sql_i64(op.hlc.0, "ops.hlc")?,
            op.body.kind(),
            encode(&op.body)?,
            op.signature.as_slice()
        ],
    )?;
    Ok(())
}

fn set_outcome(db: &Database, op: &Op, outcome: &apply::Outcome) -> Result<()> {
    let (accepted, reason) = match outcome {
        Ok(()) => (1, ""),
        Err(reason) => (0, reason.as_str()),
    };
    db.conn.execute(
        "UPDATE ops SET accepted = ?3, reason = ?4 WHERE author = ?1 AND seq = ?2",
        params![
            op.author.0.as_slice(),
            to_sql_i64(op.seq, "ops.seq")?,
            accepted,
            reason
        ],
    )?;
    Ok(())
}

fn max_seq(db: &Database, author: &PeerId) -> Result<Option<u64>> {
    let max: Option<i64> = db.conn.query_row(
        "SELECT MAX(seq) FROM ops WHERE author = ?1",
        params![author.0.as_slice()],
        |r| r.get(0),
    )?;
    max.map(|v| from_sql_u64(v, "ops.seq")).transpose()
}

fn load_op(db: &Database, author: &PeerId, seq: u64) -> Result<Option<Op>> {
    let mut stmt = db.conn.prepare_cached(
        "SELECT author, seq, hlc, body, signature FROM ops WHERE author = ?1 AND seq = ?2",
    )?;
    let mut rows = stmt.query(params![author.0.as_slice(), to_sql_i64(seq, "ops.seq")?])?;
    rows.next()?.map(row_to_op).transpose()
}

fn newest_key(db: &Database) -> Result<Option<(Hlc, PeerId, u64)>> {
    let mut stmt = db.conn.prepare_cached(
        "SELECT author, seq, hlc, body, signature FROM ops ORDER BY hlc DESC, author DESC, seq DESC
         LIMIT 1",
    )?;
    let mut rows = stmt.query([])?;
    Ok(rows
        .next()?
        .map(row_to_op)
        .transpose()?
        .map(|op| op.order_key()))
}
