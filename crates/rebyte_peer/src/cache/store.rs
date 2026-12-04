//! `CacheStore` boundary, filesystem + `cache.obj_cache_index` store implementation,
//! incoming `CACHE_ALPN` responder, and peer pull helpers.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use iroh::Endpoint;
use iroh::endpoint::Connection;
use rebyte_storage::{ObjCacheEntry, PeerId};

use super::protocol::{
    CACHE_ALPN, CacheBlobPayload, CacheOffer, CacheRequest, CacheResponse, MAX_CACHE_BLOB_BYTES,
    MAX_HAVE_KEYS, recv_request, recv_response, send_request, send_response, sha256_hex,
    verify_blob_payload,
};
use crate::core::access::{LogAccess, other_members};
use crate::core::config::PeerConfig;
use crate::error::{Error, Result, net};
use crate::transport::endpoint::{bind, peer_addr, peer_id};
use crate::transport::relay::runtime;

/// Storage boundary for serving and receiving portable `.obj` / verdict cache entries.
///
/// Implementations live strictly over `rebyte_storage` + local cache blob files so `rebyte_peer`
/// never depends on `rebyte_core` or `rebyte`.
pub trait CacheStore: Clone + Send + Sync + 'static {
    /// Returns metadata offers for whichever keys in `requested` exist locally with a readable blob.
    fn available_keys(&self, requested: &[String]) -> Result<Vec<CacheOffer>>;

    /// Returns metadata offers for up to `limit` most recently updated local cache entries.
    fn list_recent(&self, limit: usize) -> Result<Vec<CacheOffer>>;

    /// Reads the raw `.obj` bytes and optional verdict JSON for `portable_key`, if present and
    /// within [`MAX_CACHE_BLOB_BYTES`].
    fn read_blob(&self, portable_key: &str) -> Result<Option<CacheBlobPayload>>;

    /// Stores a SHA-256-verified `.obj` blob and optional verdict received from `from_peer` into
    /// disposable local cache storage (never writing to `state.db::ops`).
    fn put_blob(&self, payload: &CacheBlobPayload, from_peer: PeerId) -> Result<()>;
}

/// No-op [`CacheStore`] used when a node is started without portable cache storage.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopCacheStore;

impl CacheStore for NoopCacheStore {
    fn available_keys(&self, _requested: &[String]) -> Result<Vec<CacheOffer>> {
        Ok(Vec::new())
    }

    fn list_recent(&self, _limit: usize) -> Result<Vec<CacheOffer>> {
        Ok(Vec::new())
    }

    fn read_blob(&self, _portable_key: &str) -> Result<Option<CacheBlobPayload>> {
        Ok(None)
    }

    fn put_blob(&self, _payload: &CacheBlobPayload, _from_peer: PeerId) -> Result<()> {
        Ok(())
    }
}

/// Returns the sharded on-disk path `<blob_dir>/<key[..2]>/<key>.obj` for a portable cache key.
/// Rejects keys that contain path separators or are shorter than 2 ASCII hex/alphanumeric bytes.
pub fn blob_path_in_dir(blob_dir: &Path, portable_key: &str) -> Result<PathBuf> {
    if portable_key.len() < 2
        || !portable_key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(Error::Net(format!(
            "invalid portable cache key `{portable_key}`"
        )));
    }
    Ok(blob_dir
        .join(&portable_key[..2])
        .join(format!("{portable_key}.obj")))
}

/// Atomically writes `bytes` to `dest` via a sibling temporary file + rename.
pub fn write_blob_atomic(dest: &Path, bytes: &[u8]) -> Result<()> {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(net)?;
    }
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = dest.with_extension(format!("obj.{}.{}.tmp", std::process::id(), seq));
    std::fs::write(&tmp, bytes).map_err(net)?;
    if let Err(err) = std::fs::rename(&tmp, dest) {
        let _ = std::fs::remove_file(&tmp);
        return Err(net(err));
    }
    Ok(())
}

/// Filesystem + `cache.obj_cache_index`-backed [`CacheStore`] implementation.
#[derive(Clone)]
pub struct FsCacheStore<S: LogAccess> {
    log: S,
    blob_dir: PathBuf,
}

impl<S: LogAccess> FsCacheStore<S> {
    /// Creates a cache store backed by `log` (`cache.obj_cache_index`) and `blob_dir`
    /// (typically `.rebyte/cache/peer_objs/`).
    pub fn new(log: S, blob_dir: PathBuf) -> Self {
        Self { log, blob_dir }
    }

    /// Returns the root directory where `.obj` blobs are stored.
    pub fn blob_dir(&self) -> &Path {
        &self.blob_dir
    }

    fn to_offers(&self, entries: Vec<ObjCacheEntry>) -> Vec<CacheOffer> {
        entries
            .into_iter()
            .filter(|e| {
                e.size_bytes as usize <= MAX_CACHE_BLOB_BYTES
                    && blob_path_in_dir(&self.blob_dir, &e.portable_key).is_ok_and(|p| p.is_file())
            })
            .map(|e| CacheOffer {
                portable_key: e.portable_key,
                obj_sha256: e.obj_sha256,
                size_bytes: e.size_bytes,
                checker_digest: e.checker_digest,
                has_verdict: e.verdict_json.as_deref().is_some_and(|v| !v.is_empty()),
            })
            .collect()
    }
}

impl<S: LogAccess> CacheStore for FsCacheStore<S> {
    fn available_keys(&self, requested: &[String]) -> Result<Vec<CacheOffer>> {
        let keys = requested.to_vec();
        let entries = self
            .log
            .run(move |db| db.obj_cache().filter_existing(&keys))?;
        Ok(self.to_offers(entries))
    }

    fn list_recent(&self, limit: usize) -> Result<Vec<CacheOffer>> {
        let cap = limit.min(MAX_HAVE_KEYS);
        let entries = self.log.run(move |db| db.obj_cache().list_recent(cap))?;
        Ok(self.to_offers(entries))
    }

    fn read_blob(&self, portable_key: &str) -> Result<Option<CacheBlobPayload>> {
        let key_owned = portable_key.to_string();
        let Some(entry) = self.log.run(move |db| db.obj_cache().get(&key_owned))? else {
            return Ok(None);
        };
        let path = blob_path_in_dir(&self.blob_dir, portable_key)?;
        if !path.is_file() {
            return Ok(None);
        }
        let obj_bytes = std::fs::read(&path).map_err(net)?;
        if obj_bytes.is_empty() || obj_bytes.len() > MAX_CACHE_BLOB_BYTES {
            return Ok(None);
        }
        let actual_sha = sha256_hex(&obj_bytes);
        if !actual_sha.eq_ignore_ascii_case(&entry.obj_sha256) {
            return Ok(None);
        }
        Ok(Some(CacheBlobPayload {
            portable_key: entry.portable_key,
            obj_sha256: entry.obj_sha256,
            checker_digest: entry.checker_digest,
            verdict_json: entry.verdict_json,
            obj_bytes,
        }))
    }

    fn put_blob(&self, payload: &CacheBlobPayload, from_peer: PeerId) -> Result<()> {
        verify_blob_payload(&payload.portable_key, payload)?;
        let dest = blob_path_in_dir(&self.blob_dir, &payload.portable_key)?;
        write_blob_atomic(&dest, &payload.obj_bytes)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let entry = ObjCacheEntry {
            portable_key: payload.portable_key.clone(),
            obj_sha256: payload.obj_sha256.to_ascii_lowercase(),
            size_bytes: payload.obj_bytes.len() as u64,
            checker_digest: payload.checker_digest.clone(),
            verdict_json: payload.verdict_json.clone(),
            peer_id: Some(from_peer.to_hex()),
            updated_at: now,
        };
        self.log.run(move |db| db.obj_cache().upsert(&entry))?;
        Ok(())
    }
}

/// Summary of one peer cache pull exchange.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheSyncReport {
    /// Peer contacted.
    pub peer: PeerId,
    /// Number of candidate cache offers advertised by the peer.
    pub offered: usize,
    /// Number of `.obj` blobs newly downloaded, verified, and stored.
    pub fetched: usize,
    /// Number of offered keys already held locally.
    pub skipped: usize,
    /// Total verified `.obj` bytes downloaded from this peer.
    pub bytes_received: u64,
}

/// Result of pulling cache entries from one target peer.
#[derive(Debug, Clone)]
pub struct CacheSyncOutcome {
    /// Target peer id.
    pub peer: PeerId,
    /// Pull report or error description if unreachable / rejected.
    pub result: std::result::Result<CacheSyncReport, String>,
}

/// Serves incoming requests on one authenticated `CACHE_ALPN` connection until the remote closes.
pub(crate) async fn serve_cache_connection<C: CacheStore>(
    store: &C,
    conn: &Connection,
) -> Result<()> {
    let (mut send, mut recv) = conn.accept_bi().await.map_err(net)?;
    while let Some(req) = recv_request(&mut recv).await? {
        let store_clone = store.clone();
        let response = tokio::task::spawn_blocking(move || handle_request(&store_clone, req))
            .await
            .map_err(|e| Error::Access(e.to_string()))?;
        send_response(&mut send, &response).await?;
    }
    let _ = send.finish();
    Ok(())
}

fn handle_request<C: CacheStore>(store: &C, req: CacheRequest) -> CacheResponse {
    match req {
        CacheRequest::HaveKeys(keys) => {
            if keys.len() > MAX_HAVE_KEYS {
                return CacheResponse::Rejected(format!(
                    "HaveKeys batch of {} exceeds limit {MAX_HAVE_KEYS}",
                    keys.len()
                ));
            }
            match store.available_keys(&keys) {
                Ok(offers) => CacheResponse::AvailableKeys(offers),
                Err(e) => CacheResponse::Rejected(e.to_string()),
            }
        }
        CacheRequest::ListRecent { limit } => {
            let cap = (limit as usize).min(MAX_HAVE_KEYS);
            match store.list_recent(cap) {
                Ok(offers) => CacheResponse::AvailableKeys(offers),
                Err(e) => CacheResponse::Rejected(e.to_string()),
            }
        }
        CacheRequest::FetchBlob(key) => match store.read_blob(&key) {
            Ok(blob) => CacheResponse::BlobBytes(blob),
            Err(e) => CacheResponse::Rejected(e.to_string()),
        },
    }
}

/// Queries `peer` over `CACHE_ALPN` for whichever keys in `keys` it holds.
pub(crate) async fn query_peer_keys(
    endpoint: &Endpoint,
    config: &PeerConfig,
    peer: PeerId,
    keys: &[String],
    timeout: Duration,
) -> Result<Vec<CacheOffer>> {
    if keys.is_empty() {
        return Ok(Vec::new());
    }
    let fut = async {
        let addr = peer_addr(config, peer)?;
        let conn = endpoint.connect(addr, CACHE_ALPN).await.map_err(net)?;
        let (mut send, mut recv) = conn.open_bi().await.map_err(net)?;
        send_request(&mut send, &CacheRequest::HaveKeys(keys.to_vec())).await?;
        let resp = recv_response(&mut recv).await?;
        let _ = send.finish();
        conn.close(0u32.into(), b"done");
        match resp {
            Some(CacheResponse::AvailableKeys(offers)) => Ok(offers),
            Some(CacheResponse::Rejected(reason)) => Err(Error::Net(reason)),
            other => Err(Error::Net(format!("unexpected cache response: {other:?}"))),
        }
    };
    tokio::time::timeout(timeout, fut).await.map_err(|_| {
        Error::Net(format!(
            "cache query timed out after {}ms",
            timeout.as_millis()
        ))
    })?
}

/// Fetches and SHA-256-verifies one `.obj` blob from `peer` over `CACHE_ALPN`.
pub(crate) async fn fetch_peer_blob(
    endpoint: &Endpoint,
    config: &PeerConfig,
    peer: PeerId,
    portable_key: &str,
    timeout: Duration,
) -> Result<Option<CacheBlobPayload>> {
    let key = portable_key.to_string();
    let fut = async {
        let addr = peer_addr(config, peer)?;
        let conn = endpoint.connect(addr, CACHE_ALPN).await.map_err(net)?;
        let (mut send, mut recv) = conn.open_bi().await.map_err(net)?;
        send_request(&mut send, &CacheRequest::FetchBlob(key.clone())).await?;
        let resp = recv_response(&mut recv).await?;
        let _ = send.finish();
        conn.close(0u32.into(), b"done");
        match resp {
            Some(CacheResponse::BlobBytes(Some(payload))) => {
                verify_blob_payload(&key, &payload)?;
                Ok(Some(payload))
            }
            Some(CacheResponse::BlobBytes(None)) => Ok(None),
            Some(CacheResponse::Rejected(reason)) => Err(Error::Net(reason)),
            other => Err(Error::Net(format!("unexpected cache response: {other:?}"))),
        }
    };
    tokio::time::timeout(timeout, fut).await.map_err(|_| {
        Error::Net(format!(
            "cache fetch timed out after {}ms",
            timeout.as_millis()
        ))
    })?
}

/// Connects to `peer` over `CACHE_ALPN`, discovers missing portable keys (either from
/// `wanted_keys` or the peer's recent `limit` offers), fetches each missing `.obj` blob with
/// strict SHA-256 verification, and stores verified entries in `store`.
pub async fn pull_cache_from_peer_async<C: CacheStore>(
    endpoint: &Endpoint,
    config: &PeerConfig,
    store: &C,
    peer: PeerId,
    wanted_keys: Option<&[String]>,
    limit: usize,
    timeout: Duration,
) -> Result<CacheSyncReport> {
    let fut = async {
        let addr = peer_addr(config, peer)?;
        let conn = endpoint.connect(addr, CACHE_ALPN).await.map_err(net)?;
        let (mut send, mut recv) = conn.open_bi().await.map_err(net)?;
        let req = match wanted_keys {
            Some(keys) => CacheRequest::HaveKeys(keys.to_vec()),
            None => CacheRequest::ListRecent {
                limit: u32::try_from(limit.min(MAX_HAVE_KEYS)).unwrap_or(MAX_HAVE_KEYS as u32),
            },
        };
        send_request(&mut send, &req).await?;
        let offers = match recv_response(&mut recv).await? {
            Some(CacheResponse::AvailableKeys(offers)) => offers,
            Some(CacheResponse::Rejected(reason)) => {
                let _ = send.finish();
                conn.close(0u32.into(), b"rejected");
                return Err(Error::Net(reason));
            }
            other => {
                let _ = send.finish();
                conn.close(0u32.into(), b"protocol");
                return Err(Error::Net(format!("unexpected cache response: {other:?}")));
            }
        };

        let offered = offers.len();
        let candidate_keys: Vec<String> = offers.iter().map(|o| o.portable_key.clone()).collect();
        let store_check = store.clone();
        let local_existing =
            tokio::task::spawn_blocking(move || store_check.available_keys(&candidate_keys))
                .await
                .map_err(|e| Error::Access(e.to_string()))??;
        let have_set: std::collections::HashSet<String> =
            local_existing.into_iter().map(|o| o.portable_key).collect();

        let mut fetched = 0usize;
        let mut skipped = 0usize;
        let mut bytes_received = 0u64;

        for offer in offers {
            if have_set.contains(&offer.portable_key) {
                skipped += 1;
                continue;
            }
            if offer.size_bytes as usize > MAX_CACHE_BLOB_BYTES {
                skipped += 1;
                continue;
            }
            send_request(
                &mut send,
                &CacheRequest::FetchBlob(offer.portable_key.clone()),
            )
            .await?;
            match recv_response(&mut recv).await? {
                Some(CacheResponse::BlobBytes(Some(payload))) => {
                    verify_blob_payload(&offer.portable_key, &payload)?;
                    let byte_len = payload.obj_bytes.len() as u64;
                    let store_put = store.clone();
                    tokio::task::spawn_blocking(move || store_put.put_blob(&payload, peer))
                        .await
                        .map_err(|e| Error::Access(e.to_string()))??;
                    fetched += 1;
                    bytes_received += byte_len;
                }
                Some(CacheResponse::BlobBytes(None)) => {
                    skipped += 1;
                }
                Some(CacheResponse::Rejected(reason)) => {
                    let _ = send.finish();
                    conn.close(0u32.into(), b"rejected");
                    return Err(Error::Net(reason));
                }
                other => {
                    let _ = send.finish();
                    conn.close(0u32.into(), b"protocol");
                    return Err(Error::Net(format!("unexpected blob response: {other:?}")));
                }
            }
        }
        let _ = send.finish();
        conn.close(0u32.into(), b"done");
        Ok(CacheSyncReport {
            peer,
            offered,
            fetched,
            skipped,
            bytes_received,
        })
    };
    tokio::time::timeout(timeout, fut)
        .await
        .map_err(|_| Error::Net(format!("no cache answer within {}s", timeout.as_secs())))?
}

/// Dials `targets` (or every active member other than `me`) over `CACHE_ALPN` and pulls missing
/// `.obj` / verdict cache entries into `store`.
#[allow(clippy::too_many_arguments)]
pub fn pull_cache_from_peer_blocking<S: LogAccess, C: CacheStore>(
    log: S,
    store: C,
    seed: [u8; 32],
    config: &PeerConfig,
    targets: Option<Vec<PeerId>>,
    wanted_keys: Option<Vec<String>>,
    limit: usize,
    timeout: Duration,
) -> Result<Vec<CacheSyncOutcome>> {
    let rt = runtime()?;
    rt.block_on(async {
        let endpoint = bind(seed, config, 0).await?;
        let me = peer_id(endpoint.id());
        let peers = match targets {
            Some(list) => list,
            None => other_members(&log, me).await?,
        };
        let config = Arc::new(config.clone());
        let wanted = wanted_keys.map(Arc::new);
        let mut handles = Vec::new();
        for peer in peers {
            let endpoint = endpoint.clone();
            let config = Arc::clone(&config);
            let store = store.clone();
            let wanted = wanted.clone();
            handles.push(tokio::spawn(async move {
                let res = pull_cache_from_peer_async(
                    &endpoint,
                    &config,
                    &store,
                    peer,
                    wanted.as_deref().map(Vec::as_slice),
                    limit,
                    timeout,
                )
                .await
                .map_err(|e| e.to_string());
                CacheSyncOutcome { peer, result: res }
            }));
        }
        let mut out = Vec::new();
        for h in handles {
            out.push(h.await.map_err(net)?);
        }
        endpoint.close().await;
        Ok(out)
    })
}
