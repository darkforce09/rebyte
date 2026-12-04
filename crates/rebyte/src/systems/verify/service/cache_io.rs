//! Verdict serialization, COFF header validation, and atomic blob I/O helpers for
//! [`super::CachedPeerVerifier`].

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use rebyte_core::units as recipe;
use serde::{Deserialize, Serialize};

use crate::systems::verify::emulation_check;
use crate::systems::verify::unit_check::FunctionCheck;

/// Maximum cached `.obj` blob accepted (16 MiB, matching `rebyte_peer::MAX_CACHE_BLOB_BYTES`).
const MAX_CACHED_OBJ_BYTES: usize = 16 << 20;

/// AMD64 COFF header magic (`IMAGE_FILE_MACHINE_AMD64`).
const IMAGE_FILE_MACHINE_AMD64: u16 = 0x8664;

/// Serializable subset of [`FunctionCheck`] cached inside `cache.obj_cache_index::verdict_json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedFunctionVerdict {
    verdict: String,
    same: Option<usize>,
    bytes: Option<usize>,
    #[serde(default)]
    notes: Vec<String>,
    #[serde(default)]
    report: Option<emulation_check::Report>,
    #[serde(default)]
    waived_by: Option<String>,
    #[serde(default)]
    waived_count: usize,
    #[serde(default)]
    unsigned_waiver: bool,
}

impl CachedFunctionVerdict {
    fn from_check(c: &FunctionCheck) -> Self {
        Self {
            verdict: c.verdict.clone(),
            same: c.same,
            bytes: c.bytes,
            notes: c.notes.clone(),
            report: c.report.clone(),
            waived_by: c.waived_by.clone(),
            waived_count: c.waived_count,
            unsigned_waiver: c.unsigned_waiver,
        }
    }

    fn into_check(self) -> FunctionCheck {
        FunctionCheck {
            verdict: self.verdict,
            same: self.same,
            bytes: self.bytes,
            notes: self.notes,
            diff: Vec::new(),
            diff_metrics: None,
            report: self.report,
            text: None,
            waived_by: self.waived_by,
            waived_count: self.waived_count,
            unsigned_waiver: self.unsigned_waiver,
            // Read from the object only where unreached code is looked into.
            handed: Default::default(),
        }
    }
}

pub(super) fn is_valid_amd64_coff_bytes(bytes: &[u8]) -> bool {
    bytes.len() >= 20
        && bytes.len() <= MAX_CACHED_OBJ_BYTES
        && u16::from_le_bytes([bytes[0], bytes[1]]) == IMAGE_FILE_MACHINE_AMD64
}

pub(super) fn wanted_addresses(unit: &recipe::UnitFile, addresses: Option<&[u64]>) -> Vec<u64> {
    let relative = format!("src/{}/{}.cpp", unit.area, unit.stem);
    unit.rows
        .iter()
        .filter(|row| match addresses {
            Some(wanted) => wanted.contains(&row.address),
            None => row.source == relative,
        })
        .map(|row| row.address)
        .collect()
}

pub(super) fn encode_verdict_map(checks: &HashMap<u64, FunctionCheck>) -> Option<String> {
    if checks.is_empty() {
        return None;
    }
    let map: BTreeMap<String, CachedFunctionVerdict> = checks
        .iter()
        .filter(|(_, c)| c.verdict != "no-build" && !c.timed_out())
        .map(|(addr, c)| (format!("{addr:x}"), CachedFunctionVerdict::from_check(c)))
        .collect();
    if map.is_empty() {
        return None;
    }
    serde_json::to_string(&map).ok()
}

pub(super) fn decode_verdict_map_covering(
    json: &str,
    wanted: &[u64],
) -> Option<HashMap<u64, FunctionCheck>> {
    if wanted.is_empty() {
        return None;
    }
    let mut parsed: BTreeMap<String, CachedFunctionVerdict> = serde_json::from_str(json).ok()?;
    let mut out = HashMap::with_capacity(wanted.len());
    for &addr in wanted {
        let key = format!("{addr:x}");
        let entry = parsed.remove(&key)?;
        out.insert(addr, entry.into_check());
    }
    Some(out)
}

pub(super) fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub(super) fn write_blob_atomic(dest: &Path, bytes: &[u8]) -> std::io::Result<()> {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = dest.with_extension(format!("obj.{}.{}.tmp", std::process::id(), seq));
    std::fs::write(&tmp, bytes)?;
    if let Err(err) = std::fs::rename(&tmp, dest) {
        let _ = std::fs::remove_file(&tmp);
        return Err(err);
    }
    Ok(())
}
