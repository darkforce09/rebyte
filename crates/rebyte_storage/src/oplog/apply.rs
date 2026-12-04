//! Deterministic apply rules: every peer applies the same operations in the same order and
//! reaches the same state, including the same rejections.

use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};

use super::keys::PeerId;
use super::op::{Op, OpBody, Role, encode};
use super::store::row_to_op;
use crate::components::FunctionState;
use crate::error::{Result, to_sql_i64};

/// `Ok(())` when the operation took effect, `Err(reason)` when the rules reject it.
pub(crate) type Outcome = std::result::Result<(), String>;

/// Clears the state tables and replays every stored operation in apply order.
pub(crate) fn rebuild(conn: &Connection) -> Result<()> {
    super::schema::clear_state(conn)?;
    let ops = {
        let mut stmt = conn.prepare(
            "SELECT author, seq, hlc, body, signature FROM ops ORDER BY hlc, author, seq",
        )?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            out.push(row_to_op(row)?);
        }
        out
    };
    let mut update = conn.prepare_cached(
        "UPDATE ops SET accepted = ?3, reason = ?4 WHERE author = ?1 AND seq = ?2",
    )?;
    for op in &ops {
        let outcome = apply(conn, op)?;
        let (accepted, reason) = match &outcome {
            Ok(()) => (1, String::new()),
            Err(reason) => (0, reason.clone()),
        };
        update.execute(params![
            op.author.0.as_slice(),
            to_sql_i64(op.seq, "ops.seq")?,
            accepted,
            reason
        ])?;
    }
    Ok(())
}

/// Applies one operation on top of the current state.
pub(crate) fn apply(conn: &Connection, op: &Op) -> Result<Outcome> {
    if let OpBody::PeerGenesis { name } = &op.body {
        let any: Option<i64> = conn
            .query_row("SELECT 1 FROM log_peers LIMIT 1", [], |r| r.get(0))
            .optional()?;
        if any.is_some() {
            return Ok(Err("the project already has a genesis".to_string()));
        }
        upsert_peer(conn, &op.author, name, Role::Owner)?;
        return Ok(Ok(()));
    }
    let Some((name, role)) = member(conn, &op.author)? else {
        return Ok(Err("author is not a member".to_string()));
    };
    let owner_only = |what: &str| -> Outcome {
        if role == Role::Owner {
            Ok(())
        } else {
            Err(format!("{what} needs the owner role"))
        }
    };
    match &op.body {
        OpBody::PeerGenesis { .. } => unreachable!("handled above"),
        OpBody::PeerAdd {
            peer,
            name,
            role: new_role,
        } => {
            if let Err(reason) = owner_only("adding a peer") {
                return Ok(Err(reason));
            }
            upsert_peer(conn, peer, name, *new_role)?;
        }
        OpBody::PeerRemove { peer } => {
            if let Err(reason) = owner_only("removing a peer") {
                return Ok(Err(reason));
            }
            if owner_count(conn)? == 1 && member(conn, peer)?.is_some_and(|(_, r)| r == Role::Owner)
            {
                return Ok(Err("cannot remove the last owner".to_string()));
            }
            let changed = conn.execute(
                "UPDATE log_peers SET active = 0 WHERE peer = ?1 AND active = 1",
                params![peer.0.as_slice()],
            )?;
            if changed == 0 {
                return Ok(Err("peer is not a member".to_string()));
            }
        }
        OpBody::PeerRole {
            peer,
            role: new_role,
        } => {
            if let Err(reason) = owner_only("changing a role") {
                return Ok(Err(reason));
            }
            let Some((_, current)) = member(conn, peer)? else {
                return Ok(Err("peer is not a member".to_string()));
            };
            if current == Role::Owner && *new_role != Role::Owner && owner_count(conn)? == 1 {
                return Ok(Err("cannot demote the last owner".to_string()));
            }
            conn.execute(
                "UPDATE log_peers SET role = ?2 WHERE peer = ?1",
                params![peer.0.as_slice(), new_role.as_str()],
            )?;
        }
        OpBody::ClaimAdd {
            owner,
            area,
            min_bytes,
            max_bytes,
            status,
            note,
        } => {
            if *owner != name && role != Role::Owner {
                return Ok(Err(
                    "claiming for someone else needs the owner role".to_string()
                ));
            }
            if min_bytes >= max_bytes {
                return Ok(Err("claim range is empty".to_string()));
            }
            if let Some(clash) = claim_clash(conn, area, *min_bytes, *max_bytes, owner)? {
                return Ok(Err(clash));
            }
            conn.execute(
                "INSERT INTO log_claims (area, min_bytes, max_bytes, owner, status, note)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(area, min_bytes, max_bytes, owner)
                 DO UPDATE SET status = excluded.status, note = excluded.note",
                params![
                    area,
                    to_sql_i64(*min_bytes, "claim.min_bytes")?,
                    to_sql_i64(*max_bytes, "claim.max_bytes")?,
                    owner,
                    status,
                    note
                ],
            )?;
        }
        OpBody::ClaimDrop {
            owner,
            area,
            min_bytes,
            max_bytes,
        } => {
            if *owner != name && role != Role::Owner {
                return Ok(Err(
                    "dropping someone else's claim needs the owner role".to_string()
                ));
            }
            let removed = conn.execute(
                "DELETE FROM log_claims
                 WHERE area = ?1 AND min_bytes = ?2 AND max_bytes = ?3 AND owner = ?4",
                params![
                    area,
                    to_sql_i64(*min_bytes, "claim.min_bytes")?,
                    to_sql_i64(*max_bytes, "claim.max_bytes")?,
                    owner
                ],
            )?;
            if removed == 0 {
                return Ok(Err("no such claim".to_string()));
            }
        }
        OpBody::WaiverSign {
            address,
            unit,
            instructions,
            reason,
        } => {
            if instructions.is_empty() {
                return Ok(Err(
                    "a waiver must name at least one instruction".to_string()
                ));
            }
            if reason.trim().is_empty() {
                return Ok(Err("a waiver needs a reason".to_string()));
            }
            conn.execute(
                "INSERT INTO log_waivers (address, unit, instructions, signer, signed_hlc, reason)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(address) DO UPDATE SET unit = excluded.unit,
                    instructions = excluded.instructions, signer = excluded.signer,
                    signed_hlc = excluded.signed_hlc, reason = excluded.reason",
                params![
                    to_sql_i64(*address, "waiver.address")?,
                    unit,
                    encode(instructions)?,
                    name,
                    to_sql_i64(op.hlc.0, "waiver.hlc")?,
                    reason
                ],
            )?;
        }
        OpBody::WaiverRevoke { address } => {
            let removed = conn.execute(
                "DELETE FROM log_waivers WHERE address = ?1",
                params![to_sql_i64(*address, "waiver.address")?],
            )?;
            if removed == 0 {
                return Ok(Err("no waiver at that address".to_string()));
            }
        }
        OpBody::UnitCreate { area, stem, class } => {
            conn.execute(
                "INSERT INTO log_units (area, stem, class) VALUES (?1, ?2, ?3)
                 ON CONFLICT(area, stem) DO UPDATE SET class = excluded.class",
                params![area, stem, class],
            )?;
        }
        OpBody::UnitRemove { area, stem } => {
            let used: Option<i64> = conn
                .query_row(
                    "SELECT 1 FROM log_functions WHERE area = ?1 AND stem = ?2 LIMIT 1",
                    params![area, stem],
                    |r| r.get(0),
                )
                .optional()?;
            if used.is_some() {
                return Ok(Err("class still has functions".to_string()));
            }
            let removed = conn.execute(
                "DELETE FROM log_units WHERE area = ?1 AND stem = ?2",
                params![area, stem],
            )?;
            if removed == 0 {
                return Ok(Err("no such class".to_string()));
            }
        }
        OpBody::UnitState {
            address,
            area,
            stem,
            bytes,
            state,
            source,
            symbol,
            flags,
            source_hash,
        } => {
            if FunctionState::parse(state).is_err() {
                return Ok(Err(format!("unknown function state `{state}`")));
            }
            let declared: Option<i64> = conn
                .query_row(
                    "SELECT 1 FROM log_units WHERE area = ?1 AND stem = ?2",
                    params![area, stem],
                    |r| r.get(0),
                )
                .optional()?;
            if declared.is_none() {
                return Ok(Err(format!("class {area}/{stem} is not declared")));
            }
            let address = to_sql_i64(*address, "unit.address")?;
            conn.execute(
                "INSERT INTO log_functions (address, area, stem, bytes) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(address) DO UPDATE SET area = excluded.area,
                    stem = excluded.stem, bytes = excluded.bytes",
                params![address, area, stem, to_sql_i64(*bytes, "unit.bytes")?],
            )?;
            conn.execute(
                "INSERT INTO log_verdicts (address, source_hash, state, source, symbol, flags, hlc)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(address, source_hash) DO UPDATE SET state = excluded.state,
                    source = excluded.source, symbol = excluded.symbol,
                    flags = excluded.flags, hlc = excluded.hlc",
                params![
                    address,
                    source_hash.as_slice(),
                    state,
                    source,
                    symbol,
                    flags,
                    to_sql_i64(op.hlc.0, "unit.hlc")?
                ],
            )?;
        }
        OpBody::ConfigSet { key, value } => {
            if let Err(reason) = owner_only("changing project configuration") {
                return Ok(Err(reason));
            }
            conn.execute(
                "INSERT INTO log_config (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )?;
        }
        OpBody::PinSet { name: pin, digest } => {
            if let Err(reason) = owner_only("changing a pin") {
                return Ok(Err(reason));
            }
            conn.execute(
                "INSERT INTO log_pins (name, digest) VALUES (?1, ?2)
                 ON CONFLICT(name) DO UPDATE SET digest = excluded.digest",
                params![pin, digest],
            )?;
        }
        OpBody::BugAdd(bug) => {
            let present: Option<i64> = conn
                .query_row(
                    "SELECT 1 FROM log_bugs WHERE class = ?1 AND address = ?2 AND old = ?3 AND new = ?4",
                    params![
                        bug.class,
                        to_sql_i64(bug.address, "bug.address")?,
                        bug.old,
                        bug.new
                    ],
                    |r| r.get(0),
                )
                .optional()?;
            if present.is_some() {
                return Ok(Err("planted bug already present".to_string()));
            }
            conn.execute(
                "INSERT INTO log_bugs (class, address, old, new) VALUES (?1, ?2, ?3, ?4)",
                params![
                    bug.class,
                    to_sql_i64(bug.address, "bug.address")?,
                    bug.old,
                    bug.new
                ],
            )?;
        }
        OpBody::BugRemove(bug) => {
            if let Err(reason) = owner_only("removing a planted bug") {
                return Ok(Err(reason));
            }
            let removed = conn.execute(
                "DELETE FROM log_bugs WHERE class = ?1 AND address = ?2 AND old = ?3 AND new = ?4",
                params![
                    bug.class,
                    to_sql_i64(bug.address, "bug.address")?,
                    bug.old,
                    bug.new
                ],
            )?;
            if removed == 0 {
                return Ok(Err("no such planted bug".to_string()));
            }
        }
        OpBody::StateMark { vector } => {
            conn.execute(
                "INSERT OR IGNORE INTO log_data_states (id, vector) VALUES (?1, ?2)",
                params![state_id(vector)?, encode(vector)?],
            )?;
        }
    }
    Ok(Ok(()))
}

/// Id of a data state: SHA-256 hex of its sorted version vector.
pub(crate) fn state_id(vector: &[(PeerId, u64)]) -> Result<String> {
    let mut sorted = vector.to_vec();
    sorted.sort();
    let digest = Sha256::digest(encode(&sorted)?);
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

fn member(conn: &Connection, peer: &PeerId) -> Result<Option<(String, Role)>> {
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT name, role FROM log_peers WHERE peer = ?1 AND active = 1",
            params![peer.0.as_slice()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    row.map(|(name, role)| Ok((name, Role::parse(&role)?)))
        .transpose()
}

fn owner_count(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM log_peers WHERE role = 'owner' AND active = 1",
        [],
        |r| r.get(0),
    )?)
}

fn upsert_peer(conn: &Connection, peer: &PeerId, name: &str, role: Role) -> Result<()> {
    conn.execute(
        "INSERT INTO log_peers (peer, name, role, active) VALUES (?1, ?2, ?3, 1)
         ON CONFLICT(peer) DO UPDATE SET name = excluded.name, role = excluded.role, active = 1",
        params![peer.0.as_slice(), name, role.as_str()],
    )?;
    Ok(())
}

/// Another owner's claim on an overlapping range of the same area. A wildcard claim
/// (`all-engine`, `*`) is its own area here: how it meets the engine areas is decided by
/// `rebyte claim`, which knows the area list.
fn claim_clash(
    conn: &Connection,
    area: &str,
    min_bytes: u64,
    max_bytes: u64,
    owner: &str,
) -> Result<Option<String>> {
    let mut stmt = conn.prepare_cached(
        "SELECT min_bytes, max_bytes, owner FROM log_claims WHERE area = ?1 AND owner != ?2",
    )?;
    let mut rows = stmt.query(params![area, owner])?;
    while let Some(row) = rows.next()? {
        let lo: i64 = row.get(0)?;
        let hi: i64 = row.get(1)?;
        let other_owner: String = row.get(2)?;
        let (lo, hi) = (lo.max(0) as u64, hi.max(0) as u64);
        if min_bytes.max(lo) < max_bytes.min(hi) {
            return Ok(Some(format!(
                "overlaps {other_owner}'s claim on {area} {lo}-{hi}"
            )));
        }
    }
    Ok(None)
}
