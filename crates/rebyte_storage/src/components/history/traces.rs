//! Call texts in the attached `trace` schema (`trace.db`): `trace_blobs` holds each distinct
//! text once under its SHA-256, `call_trace` links a `calls` row to its texts by kind.

use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};

use crate::core::Database;
use crate::error::{Error, Result};

/// What a stored call text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TraceKind {
    /// Profile plus argv or URL and body, with secrets replaced.
    Request,
    /// System prompt sent.
    System,
    /// Prompt text sent in this turn.
    Prompt,
    /// Raw reply as the backend returned it.
    ReplyRaw,
    /// Reply text the harness parsed.
    ReplyText,
    /// Compile errors or divergence text sent back after the try.
    Feedback,
    /// `// UNIT` block the reply proposed.
    CandidateSource,
    /// Class header the reply's header edit produced.
    CandidateHeader,
}

impl TraceKind {
    /// Every kind, in storage order.
    pub const ALL: [Self; 8] = [
        Self::Request,
        Self::System,
        Self::Prompt,
        Self::ReplyRaw,
        Self::ReplyText,
        Self::Feedback,
        Self::CandidateSource,
        Self::CandidateHeader,
    ];

    /// Stored `call_trace.kind` string.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Request => "request",
            Self::System => "system",
            Self::Prompt => "prompt",
            Self::ReplyRaw => "reply_raw",
            Self::ReplyText => "reply_text",
            Self::Feedback => "feedback",
            Self::CandidateSource => "candidate_source",
            Self::CandidateHeader => "candidate_header",
        }
    }

    /// Parses a stored kind string.
    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == raw)
    }
}

/// One text of a call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceText {
    pub kind: TraceKind,
    pub bytes: Vec<u8>,
}

impl TraceText {
    /// A text of `kind`.
    pub fn new(kind: TraceKind, text: impl Into<Vec<u8>>) -> Self {
        Self {
            kind,
            bytes: text.into(),
        }
    }
}

/// Lowercase hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Rows of the `trace` schema.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TraceCounts {
    pub links: u64,
    pub blobs: u64,
}

/// Writes `traces` for call `call_id`; a text already stored is linked, not stored again.
pub(crate) fn write_traces(db: &Database, call_id: i64, traces: &[TraceText]) -> Result<()> {
    if traces.is_empty() {
        return Ok(());
    }
    if !db.has_trace()? {
        return Err(Error::InvalidArgument(
            "telemetry.db is not attached to this connection".into(),
        ));
    }
    let mut blob = db.conn.prepare_cached(
        "INSERT INTO telemetry.trace_blobs (sha256, bytes) VALUES (?1, ?2) ON CONFLICT(sha256) DO NOTHING",
    )?;
    let mut link = db.conn.prepare_cached(
        "INSERT OR REPLACE INTO telemetry.call_trace (call_id, kind, sha256) VALUES (?1, ?2, ?3)",
    )?;
    for trace in traces {
        let sha = sha256_hex(&trace.bytes);
        blob.execute(params![sha, trace.bytes])?;
        link.execute(params![call_id, trace.kind.as_str(), sha])?;
    }
    Ok(())
}

/// Scoped handle for reading and pruning call texts in `telemetry.db`.
#[derive(Clone, Copy)]
pub struct Traces<'a> {
    db: &'a Database,
}

impl<'a> Traces<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Every stored text of call `call_id`, in kind order.
    pub fn for_call(&self, call_id: i64) -> Result<Vec<TraceText>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT t.kind, b.bytes FROM telemetry.call_trace t
             JOIN telemetry.trace_blobs b ON b.sha256 = t.sha256
             WHERE t.call_id = ?1",
        )?;
        let mut rows = stmt.query(params![call_id])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            let kind: String = r.get(0)?;
            if let Some(kind) = TraceKind::parse(&kind) {
                out.push(TraceText {
                    kind,
                    bytes: r.get(1)?,
                });
            }
        }
        out.sort_by_key(|t| t.kind);
        Ok(out)
    }

    /// The text of `kind` of call `call_id`, if stored.
    pub fn text(&self, call_id: i64, kind: TraceKind) -> Result<Option<Vec<u8>>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT b.bytes FROM telemetry.call_trace t
             JOIN telemetry.trace_blobs b ON b.sha256 = t.sha256
             WHERE t.call_id = ?1 AND t.kind = ?2",
        )?;
        Ok(stmt
            .query_row(params![call_id, kind.as_str()], |r| r.get(0))
            .optional()?)
    }

    /// Row counts of `telemetry.call_trace` and `telemetry.trace_blobs`.
    pub fn counts(&self) -> Result<TraceCounts> {
        let links: i64 =
            self.db
                .conn
                .query_row("SELECT COUNT(*) FROM telemetry.call_trace", [], |r| {
                    r.get(0)
                })?;
        let blobs: i64 =
            self.db
                .conn
                .query_row("SELECT COUNT(*) FROM telemetry.trace_blobs", [], |r| {
                    r.get(0)
                })?;
        Ok(TraceCounts {
            links: links.max(0) as u64,
            blobs: blobs.max(0) as u64,
        })
    }

    /// Deletes the texts of calls logged before `cutoff` (Unix seconds) and every blob no
    /// remaining call refers to; returns the rows removed.
    pub fn prune_before(&self, cutoff: i64) -> Result<TraceCounts> {
        self.db.with_transaction(|db| {
            let links = db.conn.execute(
                "DELETE FROM telemetry.call_trace
                 WHERE call_id IN (SELECT id FROM telemetry.calls WHERE logged_at < ?1)",
                params![cutoff],
            )?;
            let blobs = db.conn.execute(
                "DELETE FROM telemetry.trace_blobs
                 WHERE sha256 NOT IN (SELECT sha256 FROM telemetry.call_trace)",
                [],
            )?;
            Ok(TraceCounts {
                links: links as u64,
                blobs: blobs as u64,
            })
        })
    }
}
