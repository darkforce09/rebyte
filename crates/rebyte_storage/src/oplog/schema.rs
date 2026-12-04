//! Tables of the operation log: `ops` is kept forever, the `log_*` state tables are rebuilt from it.

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

use crate::error::Result;

/// Bump when a `log_*` table or an apply rule changes; the state is then rebuilt from `ops`.
pub(crate) const OPLOG_STATE_VERSION: u32 = 2;
pub(crate) const META_KEY_OPLOG_STATE_VERSION: &str = "oplog_state_version";

const OPS_DDL: &str = "
CREATE TABLE IF NOT EXISTS ops (
    author    BLOB    NOT NULL,
    seq       INTEGER NOT NULL,
    hlc       INTEGER NOT NULL,
    kind      TEXT    NOT NULL,
    body      BLOB    NOT NULL,
    signature BLOB    NOT NULL,
    accepted  INTEGER NOT NULL DEFAULT 1,
    reason    TEXT    NOT NULL DEFAULT '',
    PRIMARY KEY (author, seq)
);
CREATE INDEX IF NOT EXISTS ops_order ON ops (hlc, author, seq);
";

const STATE_DDL: &str = "
CREATE TABLE IF NOT EXISTS log_peers (
    peer   BLOB    PRIMARY KEY,
    name   TEXT    NOT NULL,
    role   TEXT    NOT NULL,
    active INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS log_claims (
    area      TEXT    NOT NULL,
    min_bytes INTEGER NOT NULL,
    max_bytes INTEGER NOT NULL,
    owner     TEXT    NOT NULL,
    status    TEXT    NOT NULL,
    note      TEXT    NOT NULL,
    PRIMARY KEY (area, min_bytes, max_bytes, owner)
);
CREATE TABLE IF NOT EXISTS log_waivers (
    address      INTEGER PRIMARY KEY,
    unit         TEXT    NOT NULL,
    instructions BLOB    NOT NULL,
    signer       TEXT    NOT NULL,
    signed_hlc   INTEGER NOT NULL,
    reason       TEXT    NOT NULL
);
CREATE TABLE IF NOT EXISTS log_units (
    area  TEXT NOT NULL,
    stem  TEXT NOT NULL,
    class TEXT NOT NULL,
    PRIMARY KEY (area, stem)
);
CREATE TABLE IF NOT EXISTS log_functions (
    address INTEGER PRIMARY KEY,
    area    TEXT    NOT NULL,
    stem    TEXT    NOT NULL,
    bytes   INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS log_functions_class ON log_functions (area, stem);
CREATE TABLE IF NOT EXISTS log_verdicts (
    address     INTEGER NOT NULL,
    source_hash BLOB    NOT NULL,
    state       TEXT    NOT NULL,
    source      TEXT    NOT NULL,
    symbol      TEXT    NOT NULL,
    flags       TEXT    NOT NULL,
    hlc         INTEGER NOT NULL,
    PRIMARY KEY (address, source_hash)
);
CREATE TABLE IF NOT EXISTS log_config (
    key   TEXT PRIMARY KEY,
    value BLOB NOT NULL
);
CREATE TABLE IF NOT EXISTS log_pins (
    name   TEXT PRIMARY KEY,
    digest TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS log_bugs (
    class   TEXT    NOT NULL,
    address INTEGER NOT NULL,
    old     TEXT    NOT NULL,
    new     TEXT    NOT NULL
);
CREATE TABLE IF NOT EXISTS log_data_states (
    id     TEXT PRIMARY KEY,
    vector BLOB NOT NULL
);
";

const STATE_TABLES: [&str; 10] = [
    "log_peers",
    "log_claims",
    "log_waivers",
    "log_units",
    "log_functions",
    "log_verdicts",
    "log_config",
    "log_pins",
    "log_bugs",
    "log_data_states",
];

/// True when the stored state version matches, so schema setup can take its fast path.
pub(crate) fn is_current(conn: &Connection) -> Result<bool> {
    Ok(stored_state_version(conn)? == Some(OPLOG_STATE_VERSION))
}

/// Creates `ops` and the state tables; drops and rebuilds the state when its version changed.
pub(crate) fn ensure(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute_batch(OPS_DDL)?;
    if stored_state_version(&tx)? == Some(OPLOG_STATE_VERSION) {
        tx.execute_batch(STATE_DDL)?;
    } else {
        for table in STATE_TABLES {
            tx.execute_batch(&format!("DROP TABLE IF EXISTS {table};"))?;
        }
        tx.execute_batch(STATE_DDL)?;
        super::apply::rebuild(&tx)?;
        tx.execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![
                META_KEY_OPLOG_STATE_VERSION,
                OPLOG_STATE_VERSION.to_string()
            ],
        )?;
    }
    tx.commit()?;
    Ok(())
}

/// Empties every state table before a full replay.
pub(crate) fn clear_state(conn: &Connection) -> Result<()> {
    for table in STATE_TABLES {
        conn.execute_batch(&format!("DELETE FROM {table};"))?;
    }
    Ok(())
}

fn stored_state_version(conn: &Connection) -> Result<Option<u32>> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT value FROM meta WHERE key = ?1",
            params![META_KEY_OPLOG_STATE_VERSION],
            |r| r.get(0),
        )
        .optional()?;
    Ok(raw.and_then(|text| text.trim().parse().ok()))
}
