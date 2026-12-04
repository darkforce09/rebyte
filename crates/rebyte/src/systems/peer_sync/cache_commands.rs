//! Workflows for `rebyte peer cache status` and `rebyte peer cache sync [peer]`, plus the
//! live daemon [`NodePeerBlobFetcher`] adapter bridging `rebyte_peer::PeerCacheClient` into
//! [`crate::systems::verify::service::CachedPeerVerifier`].

use std::path::Path;
use std::time::Duration;

use rebyte_core::{db_access as store, job_context, workspace};
use rebyte_peer::{FsCacheStore, PeerCacheClient, pull_cache_from_peer_blocking};
use serde_json::json;

use super::node::{CheckoutLog, PeerSetup};
use super::peer_commands::{label, names, resolve};
use crate::Error;
use crate::systems::verify::service::{PeerBlobFetcher, PeerFetchedBlob};

/// How long `rebyte peer cache sync` waits per peer.
const CACHE_SYNC_TIMEOUT: Duration = Duration::from_secs(30);

/// Bridges a live daemon [`PeerCacheClient`] into [`PeerBlobFetcher`] for `CachedPeerVerifier`.
pub(super) struct NodePeerBlobFetcher {
    client: PeerCacheClient,
}

impl NodePeerBlobFetcher {
    pub(super) fn new(client: PeerCacheClient) -> Self {
        Self { client }
    }
}

impl PeerBlobFetcher for NodePeerBlobFetcher {
    fn fetch_blob(&self, portable_key: &str, timeout: Duration) -> Option<PeerFetchedBlob> {
        let (peer, payload) = self.client.fetch_blob_blocking(portable_key, timeout)?;
        Some(PeerFetchedBlob {
            peer_id: peer.to_hex(),
            portable_key: payload.portable_key,
            obj_sha256: payload.obj_sha256,
            checker_digest: payload.checker_digest,
            verdict_json: payload.verdict_json,
            obj_bytes: payload.obj_bytes,
        })
    }
}

/// Counts `.obj` files and total bytes currently stored under `blob_dir` (2-level `<xx>/<key>.obj`).
fn scan_blob_dir(blob_dir: &Path) -> (u64, u64) {
    let Ok(shards) = std::fs::read_dir(blob_dir) else {
        return (0, 0);
    };
    let mut files = 0u64;
    let mut bytes = 0u64;
    for shard in shards.filter_map(Result::ok) {
        let Ok(ft) = shard.file_type() else { continue };
        if !ft.is_dir() {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(shard.path()) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            if entry.file_type().is_ok_and(|t| t.is_file())
                && entry.path().extension().and_then(|e| e.to_str()) == Some("obj")
                && let Ok(meta) = entry.metadata()
            {
                files += 1;
                bytes = bytes.saturating_add(meta.len());
            }
        }
    }
    (files, bytes)
}

/// `rebyte peer cache status [--json]`: prints local portable `.obj` / verdict cache statistics.
pub fn peer_cache_status(as_json: bool) -> Result<i32, Error> {
    let root = workspace::root()?;
    let blob_dir = workspace::peer_obj_cache_dir_for(&root);
    let stats = store::write_db(&root, |db, _| db.obj_cache().stats())?;
    let (disk_files, disk_bytes) = scan_blob_dir(&blob_dir);
    if as_json {
        let body = json!({
            "blob_dir": blob_dir.display().to_string(),
            "indexed_entries": stats.total_entries,
            "indexed_bytes": stats.total_bytes,
            "peer_entries": stats.peer_entries,
            "with_verdict": stats.with_verdict,
            "disk_obj_files": disk_files,
            "disk_obj_bytes": disk_bytes,
        });
        job_context::emit_stdout(serde_json::to_string_pretty(&body).unwrap_or_default());
    } else {
        let out = job_context::emit_stdout;
        out(format!("blob dir:     {}", blob_dir.display()));
        out(format!(
            "indexed:      {} entries ({} bytes; {} from peers, {} with cached verdict)",
            stats.total_entries, stats.total_bytes, stats.peer_entries, stats.with_verdict
        ));
        out(format!(
            "on disk:      {disk_files} .obj files ({disk_bytes} bytes)"
        ));
    }
    Ok(0)
}

/// `rebyte peer cache sync [peer] [--limit N]`: pulls missing portable `.obj` and verdict entries
/// over `b"rebyte/cache-blobs/1"` from one named peer or all active members.
pub fn peer_cache_sync(peer: Option<&str>, limit: usize) -> Result<i32, Error> {
    let root = workspace::root()?;
    let setup = PeerSetup::load(&root)?;
    let targets = match peer {
        Some(target) => Some(vec![resolve(&root, target)?]),
        None => None,
    };
    let log = CheckoutLog::for_root(&root);
    let blob_dir = workspace::peer_obj_cache_dir_for(&root);
    let cache_store = FsCacheStore::new(log.clone(), blob_dir);
    let outcomes = pull_cache_from_peer_blocking(
        log,
        cache_store,
        setup.key.seed(),
        &setup.config,
        targets,
        None,
        limit,
        CACHE_SYNC_TIMEOUT,
    )?;
    let peer_names = names(&root)?;
    if outcomes.is_empty() {
        job_context::emit_stdout("no other active members to sync cache with");
        return Ok(0);
    }
    for outcome in outcomes {
        let who = label(&peer_names, &outcome.peer);
        match outcome.result {
            Ok(report) => job_context::emit_stdout(format!(
                "{who}: {} fetched ({} bytes), {} already cached ({} offered)",
                report.fetched, report.bytes_received, report.skipped, report.offered
            )),
            Err(err) => job_context::emit_stdout(format!("{who}: cache sync failed ({err})")),
        }
    }
    Ok(0)
}
