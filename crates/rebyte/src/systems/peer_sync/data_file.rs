//! The operation log as a JSON file, for two machines that cannot reach each other over the
//! network: `rebyte data export` writes it, `rebyte data import` applies it.
//!
//! Each operation travels as the bytes the peer protocol sends ([`Op::encode`]), so an import
//! checks every signature and lets the log's rules judge every operation exactly as a network
//! sync does. The JSON around the operations only says who wrote the file and where it starts.

use std::collections::BTreeMap;

use rebyte_storage::{Database, Error, Op, OpBody, PeerId, Result, VersionVector};
use serde::{Deserialize, Serialize};

/// Value of [`LogFile::format`].
pub(super) const FORMAT: &str = "rebyte-oplog";
/// Value of [`LogFile::version`] this build writes and reads.
pub(super) const VERSION: u32 = 1;

/// One export file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct LogFile {
    pub(super) format: String,
    pub(super) version: u32,
    /// Peer id (hex) of the machine that wrote the file.
    pub(super) exporter: String,
    /// Position of this file among the `parts` files of one export, counted from 1.
    pub(super) part: usize,
    pub(super) parts: usize,
    /// Highest sequence number per author (hex) the exporter held when it wrote the export.
    pub(super) holds: BTreeMap<String, u64>,
    /// Highest sequence number per author (hex) a machine must hold before it imports this file.
    pub(super) assumes: BTreeMap<String, u64>,
    /// How many operations of each kind `ops` holds.
    pub(super) kinds: BTreeMap<String, usize>,
    /// The operations in apply order, each the base64 of its wire encoding.
    pub(super) ops: Vec<String>,
}

/// What [`import_file`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct ImportSummary {
    /// Operations that were new to this machine.
    pub(super) inserted: usize,
    /// Operations of the file this machine already held.
    pub(super) held: usize,
}

/// The operations of `db` that a machine at `known` lacks, in files of at most `max_ops`
/// operations. Without `max_ops` it is one file, which holds no operations when `known` already
/// covers the log; that file still tells the other machine what this one holds.
pub(super) fn export_files(
    db: &Database,
    exporter: PeerId,
    known: &VersionVector,
    max_ops: Option<usize>,
) -> Result<Vec<LogFile>> {
    let log = db.oplog();
    let holds = text_vector(&log.version_vector()?);
    let mut ops = log.ops_after(known)?;
    ops.sort_by_key(Op::order_key);
    let size = max_ops.filter(|n| *n > 0).unwrap_or(usize::MAX);
    let chunks: Vec<&[Op]> = if ops.is_empty() {
        vec![ops.as_slice()]
    } else {
        ops.chunks(size).collect()
    };
    let parts = chunks.len();
    chunks
        .into_iter()
        .enumerate()
        .map(|(index, chunk)| {
            let mut assumes: BTreeMap<String, u64> = BTreeMap::new();
            let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
            let mut encoded = Vec::with_capacity(chunk.len());
            for op in chunk {
                let before = op.seq.saturating_sub(1);
                let first = assumes.entry(op.author.to_hex()).or_insert(before);
                *first = (*first).min(before);
                *kinds.entry(op.body.kind().to_string()).or_default() += 1;
                encoded.push(base64_encode(&op.encode()?));
            }
            assumes.retain(|_, seq| *seq > 0);
            Ok(LogFile {
                format: FORMAT.to_string(),
                version: VERSION,
                exporter: exporter.to_hex(),
                part: index + 1,
                parts,
                holds: holds.clone(),
                assumes,
                kinds,
                ops: encoded,
            })
        })
        .collect()
}

/// Applies `file` to `db`, all of it or nothing. It fails on a forged or damaged operation, on a
/// file that continues after operations this machine does not hold, and, while this machine has
/// no member list, on a project that `inviter` did not start.
pub(super) fn import_file(
    db: &Database,
    file: &LogFile,
    inviter: Option<PeerId>,
) -> Result<ImportSummary> {
    if file.format != FORMAT {
        return Err(refused(format!(
            "not a rebyte export file (format `{}`)",
            file.format
        )));
    }
    if file.version != VERSION {
        return Err(refused(format!(
            "export file version {} (this build reads version {VERSION}): build `rebyte` from the same `main` as the exporter",
            file.version
        )));
    }
    let ops = file
        .ops
        .iter()
        .map(|text| Op::decode(&base64_decode(text)?))
        .collect::<Result<Vec<_>>>()?;
    let log = db.oplog();
    let ours = log.version_vector()?;
    for (author, needed) in &file.assumes {
        let held = PeerId::from_hex(author)
            .ok()
            .and_then(|id| ours.get(&id).copied())
            .unwrap_or(0);
        if held < *needed {
            return Err(refused(format!(
                "this file continues after operation {needed} of {}, but this machine holds {held} of them: import the earlier file first, or ask for an export made without `--have`",
                short(author)
            )));
        }
    }
    if log.peers()?.is_empty() {
        check_genesis(&ops, inviter)?;
    }
    let summary = log.insert_remote(&ops)?;
    Ok(ImportSummary {
        inserted: summary.inserted,
        held: ops.len() - summary.inserted,
    })
}

/// A machine without a member list takes a project only from the owner whose ticket it joined
/// with, as a network join does: the genesis in the file must carry `inviter`'s signature.
fn check_genesis(ops: &[Op], inviter: Option<PeerId>) -> Result<()> {
    let Some(inviter) = inviter else {
        return Err(refused(
            "this machine has no member list and no inviter: run `rebyte peer join <ticket>` first (it records the owner's key even when the owner cannot be reached)".to_string(),
        ));
    };
    let genesis = ops
        .iter()
        .find(|op| matches!(op.body, OpBody::PeerGenesis { .. }));
    match genesis {
        None => Err(refused(
            "this machine has no member list and the file does not start one: import a full export (made without `--have`) first".to_string(),
        )),
        Some(op) if op.author != inviter => Err(refused(format!(
            "the project in this file was started by {}, but this machine's ticket names {}",
            op.author.to_hex(),
            inviter.to_hex()
        ))),
        Some(_) => Ok(()),
    }
}

/// `vector` with hex author ids, as the file stores it.
pub(super) fn text_vector(vector: &VersionVector) -> BTreeMap<String, u64> {
    vector
        .iter()
        .map(|(author, seq)| (author.to_hex(), *seq))
        .collect()
}

/// A version vector read from a file's `holds` or `assumes`.
pub(super) fn parse_vector(text: &BTreeMap<String, u64>) -> Result<VersionVector> {
    text.iter()
        .map(|(author, seq)| Ok((PeerId::from_hex(author)?, *seq)))
        .collect()
}

/// The first 16 characters of a hex peer id, as `rebyte peer status` prints it.
pub(super) fn short(author: &str) -> &str {
    author.get(..16).unwrap_or(author)
}

fn refused(message: String) -> Error {
    Error::OpLog(message)
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64 with padding (RFC 4648).
pub(super) fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let group = (u32::from(chunk[0]) << 16)
            | (u32::from(chunk.get(1).copied().unwrap_or(0)) << 8)
            | u32::from(chunk.get(2).copied().unwrap_or(0));
        for position in 0..4 {
            if position <= chunk.len() {
                let sextet = (group >> (18 - 6 * position)) & 63;
                out.push(char::from(BASE64[sextet as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Decodes [`base64_encode`] output; anything else is an error.
pub(super) fn base64_decode(text: &str) -> Result<Vec<u8>> {
    let invalid = || refused("an operation in the file is not valid base64".to_string());
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return Err(invalid());
    }
    let groups = bytes.len() / 4;
    let mut out = Vec::with_capacity(groups * 3);
    for (index, quad) in bytes.chunks(4).enumerate() {
        let padding = quad.iter().rev().take_while(|c| **c == b'=').count();
        if padding > 2 || (padding > 0 && index + 1 != groups) {
            return Err(invalid());
        }
        let mut group = 0u32;
        for c in &quad[..4 - padding] {
            group = (group << 6) | sextet(*c).ok_or_else(invalid)?;
        }
        group <<= 6 * padding;
        out.extend_from_slice(&group.to_be_bytes()[1..4 - padding]);
    }
    Ok(out)
}

fn sextet(c: u8) -> Option<u32> {
    let value = match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    };
    Some(u32::from(value))
}
