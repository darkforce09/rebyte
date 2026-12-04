//! Trace caching in `cache.db`: keys, records, and stored reports.

use std::path::{Path, PathBuf};

use rebyte_core::db_access as store;
use rebyte_storage::{C2TraceRecord, Database};
use sha2::{Digest, Sha256};

use super::TraceRun;
use crate::Error;
use crate::engines::c2trace::run::CompileInput;
use crate::engines::c2trace::staging::toolchain_id;
use crate::engines::msvc;
use crate::systems::c2_tools::target::TraceTarget;

/// SHA-256 of the source and every header it includes, or `None` when the include set cannot be
/// determined statically (such traces are not cached).
pub fn source_hash(input: &CompileInput) -> Option<String> {
    let mut files = vec![input.source.clone()];
    files.extend(msvc::transitive_includes(&input.source, &input.includes)?);
    let mut hasher = Sha256::new();
    for file in files {
        let bytes = std::fs::read(&file).ok()?;
        hasher.update(file.to_string_lossy().as_bytes());
        hasher.update((bytes.len() as u64).to_le_bytes());
        hasher.update(&bytes);
    }
    Some(rebyte_core::workspace::hex_bytes(&hasher.finalize()))
}

/// Cache key of a traced (or, with an empty config, stock) compile.
pub fn trace_key(source_hash: &str, flags: &str, functions: &[String], config: &str) -> String {
    let mut hasher = Sha256::new();
    for part in [
        toolchain_id(),
        source_hash,
        flags,
        &functions.join(","),
        config,
    ] {
        hasher.update(part.as_bytes());
        hasher.update([0u8]);
    }
    rebyte_core::workspace::hex_bytes(&hasher.finalize())
}

pub(super) fn cached_trace(root: &Path, key: &str) -> Option<C2TraceRecord> {
    Database::open_ro(&store::db_path_for(root))
        .ok()
        .and_then(|db| db.c2_cache().trace(key).ok().flatten())
}

pub(super) fn store_trace(root: &Path, record: C2TraceRecord) -> Result<(), Error> {
    store::write_db_at(&store::db_path_for(root), move |db| {
        db.c2_cache().put_trace(&record)
    })?;
    Ok(())
}

pub(super) fn work_dir(root: &Path, key: &str) -> PathBuf {
    rebyte_core::workspace::tmp_for(root)
        .join("c2trace")
        .join(&key[..16.min(key.len())])
}

pub(super) struct Captured<'a> {
    pub(super) probe_kind: &'a str,
    pub(super) config: &'a str,
    pub(super) log: &'a str,
    pub(super) obj: &'a [u8],
    pub(super) seconds: f64,
}

pub(super) fn record(
    key: &str,
    target: &TraceTarget,
    source_hash: &str,
    captured: Captured<'_>,
) -> C2TraceRecord {
    let Captured {
        probe_kind,
        config,
        log,
        obj,
        seconds,
    } = captured;
    C2TraceRecord {
        trace_key: key.to_string(),
        toolchain: toolchain_id().to_string(),
        source: target.input.source.display().to_string(),
        source_hash: source_hash.to_string(),
        flags: target.input.flags.clone(),
        function: target.functions.join(","),
        probe_kind: probe_kind.to_string(),
        config: config.to_string(),
        log: log.as_bytes().to_vec(),
        obj: obj.to_vec(),
        obj_sha256: rebyte_core::workspace::hex_bytes(&Sha256::digest(obj)),
        seconds,
        updated_at: store::unix_now(),
    }
}

/// Stores a rendered report and its model in `cache.db` beside the trace it came from.
pub fn store_report(
    root: &Path,
    run: &TraceRun,
    kind: &str,
    rendered: &str,
    model: &impl serde::Serialize,
) -> Result<(), Error> {
    let Some(key) = run.key.clone() else {
        return Ok(());
    };
    let record = rebyte_storage::C2ReportRecord {
        trace_key: key,
        probe_kind: kind.to_string(),
        rendered: rendered.to_string(),
        model_json: serde_json::to_string(model)?,
        updated_at: store::unix_now(),
    };
    store::write_db_at(&store::db_path_for(root), move |db| {
        db.c2_cache().put_report(&record)
    })?;
    Ok(())
}
