//! Workflow implementations for `rebyte data <id|mark|at|export|import>`: commit-trailer data
//! states, historical snapshot extraction, and the operation log carried in JSON files.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rebyte_core::{db_access as store, job_context, workspace};
use rebyte_peer::OneShot;
use rebyte_storage::{PeerId, PeerKey, VersionVector};

use super::data_file::{LogFile, export_files, import_file, parse_vector, short};
use super::node::{PeerSetup, daemon_running, sync_now};
use super::peer_commands::names;
use crate::Error;

/// How long each one-shot sync waits for a member while `data at --wait` looks for a state.
const PEER_TIMEOUT: Duration = Duration::from_secs(15);
/// Pause between lookups while `data at --wait` runs.
const RETRY_EVERY: Duration = Duration::from_secs(3);
/// GitHub warns about a file above this size and refuses one twice as large.
const LARGE_FILE_BYTES: u64 = 50 * 1024 * 1024;

/// `rebyte data export`: writes the operations a machine at `have` lacks (all of them without
/// `have`) to `path`, or to numbered files beside it when `max_ops` splits the export.
pub fn data_export(path: &Path, have: Option<&Path>, max_ops: Option<usize>) -> Result<i32, Error> {
    let root = workspace::root()?;
    let exporter = PeerSetup::load(&root)?.key.id();
    let known = match have {
        Some(other) => parse_vector(&read_log_file(other)?.holds)?,
        None => VersionVector::new(),
    };
    let files = store::write_db(&root, move |db, _| {
        export_files(db, exporter, &known, max_ops)
    })?;
    let who = names(&root)?;
    for file in &files {
        let target = part_path(path, file.part, file.parts);
        write_log_file(&target, file)?;
        let bytes = std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0);
        job_context::emit_stdout(format!(
            "wrote {} operations to {} ({:.1} MB)",
            file.ops.len(),
            target.display(),
            bytes as f64 / 1_048_576.0
        ));
        if bytes > LARGE_FILE_BYTES {
            job_context::emit_stderr(format!(
                "warning: {} is above 50 MB and GitHub refuses files above 100 MB; export again with `--max-ops N` to split it",
                target.display()
            ));
        }
    }
    if let Some(file) = files.first() {
        for (author, seq) in &file.holds {
            job_context::emit_stdout(format!(
                "  this machine holds {} up to operation {seq}",
                display_name(&who, author)
            ));
        }
    }
    Ok(0)
}

/// `rebyte data import`: applies export files written on another machine, in part order.
pub fn data_import(paths: &[PathBuf]) -> Result<i32, Error> {
    let root = workspace::root()?;
    let setup = PeerSetup::load(&root)?;
    let inviter = setup
        .config
        .inviter
        .as_deref()
        .map(PeerId::from_hex)
        .transpose()?;
    let mut files = paths
        .iter()
        .map(|path| Ok((path, read_log_file(path)?)))
        .collect::<Result<Vec<_>, Error>>()?;
    files.sort_by_key(|(_, file)| file.part);
    let mut exporter_holds = BTreeMap::new();
    for (path, file) in files {
        exporter_holds = file.holds.clone();
        let summary = store::write_db(&root, move |db, _| import_file(db, &file, inviter))?;
        job_context::emit_stdout(format!(
            "{}: {} operations new, {} already held",
            path.display(),
            summary.inserted,
            summary.held
        ));
    }
    let me = setup.key.id();
    let (vector, ops, state, members, rejected) = store::write_db(&root, |db, _| {
        let log = db.oplog();
        Ok((
            log.version_vector()?,
            log.op_count()?,
            log.data_state_id()?,
            log.peers()?,
            log.rejected()?.len(),
        ))
    })?;
    let role = members
        .iter()
        .find(|m| m.peer == me && m.active)
        .map_or("not a member yet".to_string(), |m| {
            format!("{} ({})", m.name, m.role.as_str())
        });
    job_context::emit_stdout(format!("this machine is {role}"));
    job_context::emit_stdout(format!(
        "data state {state} ({ops} operations, {rejected} rejected)"
    ));
    let who: BTreeMap<PeerId, String> = members.into_iter().map(|m| (m.peer, m.name)).collect();
    let mut complete = true;
    for (author, seq) in &exporter_holds {
        let held = PeerId::from_hex(author)
            .ok()
            .and_then(|id| vector.get(&id).copied())
            .unwrap_or(0);
        if held < *seq {
            complete = false;
            job_context::emit_stdout(format!(
                "  still missing operations {}..={seq} of {}",
                held + 1,
                display_name(&who, author)
            ));
        }
    }
    if complete {
        job_context::emit_stdout("this machine holds everything the exporter held");
    }
    Ok(0)
}

/// The member's name for a hex peer id, or the id's first 16 characters.
fn display_name(who: &BTreeMap<PeerId, String>, author: &str) -> String {
    PeerId::from_hex(author)
        .ok()
        .and_then(|id| who.get(&id).cloned())
        .unwrap_or_else(|| short(author).to_string())
}

/// `path` for a one-file export; `name.N.ext` beside it for part `N` of several.
fn part_path(path: &Path, part: usize, parts: usize) -> PathBuf {
    if parts <= 1 {
        return path.to_path_buf();
    }
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("export");
    let name = match path.extension().and_then(|e| e.to_str()) {
        Some(ext) => format!("{stem}.{part}.{ext}"),
        None => format!("{stem}.{part}"),
    };
    path.with_file_name(name)
}

fn read_log_file(path: &Path) -> Result<LogFile, Error> {
    let text = std::fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.to_path_buf(),
        source,
    })?;
    serde_json::from_str(&text).map_err(|e| {
        Error::Service(format!(
            "{} is not a rebyte export file: {e}",
            path.display()
        ))
    })
}

/// One operation per line, so two exports differ only where their operations do.
fn write_log_file(path: &Path, file: &LogFile) -> Result<(), Error> {
    let mut text = serde_json::to_string_pretty(file)
        .map_err(|e| Error::Service(format!("encoding the export: {e}")))?;
    text.push('\n');
    std::fs::write(path, text).map_err(|source| Error::Io {
        op: "writing",
        path: path.to_path_buf(),
        source,
    })
}

/// `rebyte data id`: prints the id of the current data state.
pub fn data_id() -> Result<i32, Error> {
    let root = workspace::root()?;
    let id = store::write_db(&root, |db, _| db.oplog().data_state_id())?;
    job_context::emit_stdout(id);
    Ok(0)
}

/// `rebyte data mark`: records the current data state in the operation log and prints its id.
pub fn data_mark() -> Result<i32, Error> {
    let root = workspace::root()?;
    let key = PeerKey::load_or_create(&workspace::peer_key_path_for(&root))?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let id = store::write_db(&root, move |db, _| db.oplog().mark_state(&key, now))?;
    job_context::emit_stdout(id);
    Ok(0)
}

/// `rebyte data at`: inspects a historical data state or exports it as a standalone `rebyte.db`.
pub fn data_at(id: &str, out: Option<PathBuf>, wait: Duration) -> Result<i32, Error> {
    let root = workspace::root()?;
    let Some(vector) = resolve(&root, id, wait)? else {
        job_context::emit_stderr(format!(
            "unknown data state {id}: no `state.mark` for it has reached this machine"
        ));
        return Ok(1);
    };
    if let Some(path) = out {
        let target = path.clone();
        let wanted = vector.clone();
        store::write_db(&root, move |db, _| db.oplog().snapshot_to(&wanted, &target))?;
        job_context::emit_stdout(format!("wrote data state {id} to {}", path.display()));
        return Ok(0);
    }
    let names: BTreeMap<PeerId, String> = store::write_db(&root, |db, _| db.oplog().peers())?
        .into_iter()
        .map(|p| (p.peer, p.name))
        .collect();
    let snapshot = store::write_db(&root, move |db, _| {
        let snap = db.oplog().snapshot_at(&vector)?;
        let log = snap.oplog();
        Ok((
            log.version_vector()?,
            log.op_count()?,
            log.classes()?.len(),
            log.functions()?.len(),
            log.claims()?.len(),
            log.waivers()?.len(),
        ))
    })?;
    let (vector, ops, classes, functions, claims, waivers) = snapshot;
    job_context::emit_stdout(format!("data state {id}"));
    job_context::emit_stdout(format!(
        "  {ops} operations: {classes} classes, {functions} functions, {claims} claims, {waivers} waivers"
    ));
    for (author, seq) in vector {
        let who = names
            .get(&author)
            .cloned()
            .unwrap_or_else(|| author.to_hex()[..16].to_string());
        job_context::emit_stdout(format!("  {who}: up to operation {seq}"));
    }
    Ok(0)
}

/// The state's version vector, syncing with members until it arrives or `wait` runs out.
fn resolve(root: &Path, id: &str, wait: Duration) -> Result<Option<VersionVector>, Error> {
    let start = Instant::now();
    loop {
        let wanted = id.to_string();
        if let Some(vector) = store::write_db(root, move |db, _| db.oplog().resolve_state(&wanted))?
        {
            return Ok(Some(vector));
        }
        if start.elapsed() >= wait {
            return Ok(None);
        }
        if !daemon_running(root) {
            let setup = PeerSetup::load(root)?;
            for o in sync_now(root, &setup, None, OneShot::Sync, PEER_TIMEOUT)? {
                if let Err(e) = o.result {
                    job_context::emit_stderr(format!(
                        "{}: unreachable ({e})",
                        &o.peer.to_hex()[..16]
                    ));
                }
            }
        }
        std::thread::sleep(RETRY_EVERY);
    }
}
