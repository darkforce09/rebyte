//! Portable `.obj` + verdict cache decorator [`CachedPeerVerifier`] over any inner [`Verifier`].
//!
//! Lookup order on [`Verifier::compile_and_check`]:
//! 1. Local portable index (`cache.obj_cache_index`) + `.rebyte/cache/peer_objs/<k[..2]>/<k>.obj`.
//! 2. Optional live peer fetch over `b"rebyte/cache-blobs/1"` (1.5 s timeout, zero stall offline).
//! 3. Inner [`Verifier`] local compilation + verification, indexing the newly produced `.obj` blob
//!    and verdict payload in strictly disposable `cache.obj_cache_index` (ZERO writes to `state.db`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::Duration;

use rebyte_core::{db_access as store, units as recipe, workspace};
use rebyte_storage::{Database, ObjCacheEntry, sha256_hex};

use super::cache_io::{
    decode_verdict_map_covering, encode_verdict_map, is_valid_amd64_coff_bytes, now_unix_secs,
    wanted_addresses, write_blob_atomic,
};
use super::{Verifier, VerifyCacheHit, VerifyRequest, VerifyResponse};
use crate::engines::binary::object_file::ObjectFile;
use crate::engines::msvc;
use crate::systems::verify::emulation_check;
use crate::systems::verify::unit_check::{FunctionCheck, RetainedObj, SiblingCheckResult};

/// Default per-key timeout when querying connected P2P cache peers.
pub const DEFAULT_PEER_FETCH_TIMEOUT: Duration = Duration::from_millis(1_500);

/// Remote `.obj` + optional verdict payload returned by a [`PeerBlobFetcher`].
#[derive(Debug, Clone)]
pub struct PeerFetchedBlob {
    /// Hex peer id that supplied the blob.
    pub peer_id: String,
    /// Portable `.obj` key requested.
    pub portable_key: String,
    /// Claimed lowercase hex SHA-256 of `obj_bytes`.
    pub obj_sha256: String,
    /// Checker digest that produced `verdict_json` (empty when only `.obj` is attached).
    pub checker_digest: String,
    /// Optional serialized per-address verdicts.
    pub verdict_json: Option<String>,
    /// Raw `.obj` file bytes.
    pub obj_bytes: Vec<u8>,
}

/// Decoupled network hook allowing `systems/peer_sync` to supply live P2P cache lookups to
/// [`CachedPeerVerifier`] without introducing a reverse dependency from `verify` to `peer_sync`.
pub trait PeerBlobFetcher: Send + Sync {
    /// Queries connected peers for `portable_key`, returning `None` on miss, timeout, or offline.
    fn fetch_blob(&self, portable_key: &str, timeout: Duration) -> Option<PeerFetchedBlob>;
}

static GLOBAL_PEER_FETCHER: OnceLock<RwLock<Option<Arc<dyn PeerBlobFetcher>>>> = OnceLock::new();

/// Installs or clears the process-wide live P2P cache fetcher (used by daemon startup/shutdown).
pub fn install_peer_blob_fetcher(fetcher: Option<Arc<dyn PeerBlobFetcher>>) {
    let slot = GLOBAL_PEER_FETCHER.get_or_init(|| RwLock::new(None));
    *slot.write().unwrap_or_else(|e| e.into_inner()) = fetcher;
}

/// Returns the currently installed process-wide P2P cache fetcher, if any.
pub fn active_peer_blob_fetcher() -> Option<Arc<dyn PeerBlobFetcher>> {
    GLOBAL_PEER_FETCHER
        .get()
        .and_then(|slot| slot.read().unwrap_or_else(|e| e.into_inner()).clone())
}

/// Configuration for [`CachedPeerVerifier`].
#[derive(Debug, Clone)]
pub struct PeerCacheConfig {
    /// Explicit `state.db` path (sibling `cache.db` holds `cache.obj_cache_index`).
    pub db_path: PathBuf,
    /// Local sharded directory storing portable `.obj` blobs (`.rebyte/cache/peer_objs/`).
    pub blob_dir: PathBuf,
    /// Current checker digest required to trust cached `verdict_json` payloads.
    pub checker_digest: String,
    /// Timeout for remote peer blob fetches.
    pub remote_timeout: Duration,
    /// Optional `(toolset_version, cl_exe_sha256)` override for tests without `cl.exe` on disk.
    pub toolset_override: Option<(String, String)>,
}

impl PeerCacheConfig {
    /// Builds a workspace configuration pointing at `<main>/.rebyte/db/state.db` and
    /// `<main>/.rebyte/cache/peer_objs/`.
    pub fn for_workspace() -> Result<Self, crate::Error> {
        let root = workspace::root()?;
        Ok(Self {
            db_path: store::db_path_for(&root),
            blob_dir: workspace::peer_obj_cache_dir_for(&root),
            checker_digest: emulation_check::checker_digest_hex().to_string(),
            remote_timeout: DEFAULT_PEER_FETCH_TIMEOUT,
            toolset_override: None,
        })
    }
}

/// [`Verifier`] decorator adding portable cross-OS `.obj` / verdict cache lookup and recording
/// backed by `cache.obj_cache_index` + `.rebyte/cache/peer_objs/` + optional live P2P peers.
pub struct CachedPeerVerifier<V: Verifier> {
    inner: V,
    config: PeerCacheConfig,
    remote: Option<Arc<dyn PeerBlobFetcher>>,
}

impl<V: Verifier> CachedPeerVerifier<V> {
    /// Wraps `inner` with portable cache storage configured by `config`.
    pub fn new(inner: V, config: PeerCacheConfig) -> Self {
        Self {
            inner,
            config,
            remote: None,
        }
    }

    /// Wraps `inner` with explicit `remote` peer blob fetcher (overrides process-wide hook).
    pub fn with_remote(
        inner: V,
        config: PeerCacheConfig,
        remote: Arc<dyn PeerBlobFetcher>,
    ) -> Self {
        Self {
            inner,
            config,
            remote: Some(remote),
        }
    }

    /// Wraps `inner` using the active workspace's database and `.rebyte/cache/peer_objs/`.
    pub fn for_workspace(inner: V) -> Result<Self, crate::Error> {
        Ok(Self::new(inner, PeerCacheConfig::for_workspace()?))
    }

    /// Borrows the inner [`Verifier`].
    pub fn inner(&self) -> &V {
        &self.inner
    }

    fn portable_key_for(&self, source: &Path, includes: &[PathBuf], flags: &str) -> Option<String> {
        match &self.config.toolset_override {
            Some((toolset, cl_sha)) => {
                msvc::compute_portable_obj_cache_key_with(source, includes, flags, toolset, cl_sha)
            }
            None => msvc::compute_portable_obj_cache_key(source, includes, flags),
        }
    }

    fn effective_remote(&self) -> Option<Arc<dyn PeerBlobFetcher>> {
        self.remote.clone().or_else(active_peer_blob_fetcher)
    }

    fn read_index(&self, portable_key: &str) -> Option<ObjCacheEntry> {
        let key = portable_key.to_string();
        if let Ok(entry) =
            store::write_db_at(&self.config.db_path, move |db| db.obj_cache().get(&key))
        {
            return entry;
        }
        let db = Database::open_rw(&self.config.db_path).ok()?;
        db.obj_cache().get(portable_key).ok().flatten()
    }

    fn write_index(&self, entry: ObjCacheEntry) {
        let entry_clone = entry.clone();
        if store::write_db_at(&self.config.db_path, move |db| {
            db.obj_cache().upsert(&entry_clone)
        })
        .is_ok()
        {
            return;
        }
        if let Ok(db) = Database::open_rw(&self.config.db_path) {
            let _ = db.obj_cache().upsert(&entry);
        }
    }

    fn blob_path(&self, portable_key: &str) -> Option<PathBuf> {
        if portable_key.len() < 2
            || !portable_key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return None;
        }
        Some(
            self.config
                .blob_dir
                .join(&portable_key[..2])
                .join(format!("{portable_key}.obj")),
        )
    }

    fn load_verified_local_blob(
        &self,
        portable_key: &str,
    ) -> Option<(ObjCacheEntry, PathBuf, ObjectFile)> {
        let entry = self.read_index(portable_key)?;
        let path = self.blob_path(portable_key)?;
        if !path.is_file() {
            return None;
        }
        let bytes = std::fs::read(&path).ok()?;
        if !is_valid_amd64_coff_bytes(&bytes) {
            return None;
        }
        if !sha256_hex(&bytes).eq_ignore_ascii_case(&entry.obj_sha256) {
            return None;
        }
        let coff = ObjectFile::load(&path).ok()?;
        Some((entry, path, coff))
    }

    fn try_fetch_remote_blob(
        &self,
        portable_key: &str,
    ) -> Option<(ObjCacheEntry, PathBuf, ObjectFile)> {
        let fetcher = self.effective_remote()?;
        let fetched = fetcher.fetch_blob(portable_key, self.config.remote_timeout)?;
        if fetched.portable_key != portable_key || !is_valid_amd64_coff_bytes(&fetched.obj_bytes) {
            return None;
        }
        let actual_sha = sha256_hex(&fetched.obj_bytes);
        if !actual_sha.eq_ignore_ascii_case(&fetched.obj_sha256) {
            return None;
        }
        let dest = self.blob_path(portable_key)?;
        write_blob_atomic(&dest, &fetched.obj_bytes).ok()?;
        let coff = ObjectFile::load(&dest).ok()?;
        let entry = ObjCacheEntry {
            portable_key: portable_key.to_string(),
            obj_sha256: actual_sha,
            size_bytes: fetched.obj_bytes.len() as u64,
            checker_digest: fetched.checker_digest,
            verdict_json: fetched.verdict_json,
            peer_id: Some(fetched.peer_id),
            updated_at: now_unix_secs(),
        };
        self.write_index(entry.clone());
        Some((entry, dest, coff))
    }

    fn record_local_compile(
        &self,
        portable_key: &str,
        obj_path: &Path,
        checks: &HashMap<u64, FunctionCheck>,
    ) {
        let Ok(bytes) = std::fs::read(obj_path) else {
            return;
        };
        if !is_valid_amd64_coff_bytes(&bytes) {
            return;
        }
        let Some(dest) = self.blob_path(portable_key) else {
            return;
        };
        if write_blob_atomic(&dest, &bytes).is_err() {
            return;
        }
        let verdict_json = encode_verdict_map(checks);
        let entry = ObjCacheEntry {
            portable_key: portable_key.to_string(),
            obj_sha256: sha256_hex(&bytes),
            size_bytes: bytes.len() as u64,
            checker_digest: self.config.checker_digest.clone(),
            verdict_json,
            peer_id: None,
            updated_at: now_unix_secs(),
        };
        self.write_index(entry);
    }
}

impl<V: Verifier> Verifier for CachedPeerVerifier<V> {
    fn compile_and_check(&self, req: &VerifyRequest<'_>) -> Result<VerifyResponse, crate::Error> {
        let portable_key = self.portable_key_for(req.source, req.includes, req.flags);
        if let Some(ref key) = portable_key {
            let cached = self
                .load_verified_local_blob(key)
                .map(|hit| (VerifyCacheHit::LocalPeerCache, hit))
                .or_else(|| {
                    self.try_fetch_remote_blob(key)
                        .map(|hit| (VerifyCacheHit::RemotePeerCache, hit))
                });
            if let Some((hit_kind, (entry, path, coff))) = cached {
                let wanted = wanted_addresses(req.unit, req.addresses);
                if entry.checker_digest == self.config.checker_digest
                    && let Some(verdict_json) = entry.verdict_json.as_deref()
                    && let Some(checks) = decode_verdict_map_covering(verdict_json, &wanted)
                {
                    return Ok(VerifyResponse {
                        retained: Some(RetainedObj { coff, path }),
                        build_error: None,
                        checks,
                        cache_hit: hit_kind,
                        portable_key: Some(key.clone()),
                    });
                }
                let checks = self.inner.check_object(
                    &coff,
                    req.unit,
                    req.addresses,
                    req.runs,
                    req.seconds,
                )?;
                if let Some(encoded) = encode_verdict_map(&checks) {
                    let updated = ObjCacheEntry {
                        checker_digest: self.config.checker_digest.clone(),
                        verdict_json: Some(encoded),
                        updated_at: now_unix_secs(),
                        ..entry
                    };
                    self.write_index(updated);
                }
                return Ok(VerifyResponse {
                    retained: Some(RetainedObj { coff, path }),
                    build_error: None,
                    checks,
                    cache_hit: hit_kind,
                    portable_key: Some(key.clone()),
                });
            }
        }

        let mut resp = self.inner.compile_and_check(req)?;
        resp.portable_key = portable_key.clone();
        if resp.build_error.is_none()
            && let Some(ref key) = portable_key
            && let Some(obj_path) = resp.obj_path()
        {
            self.record_local_compile(key, obj_path, &resp.checks);
        }
        Ok(resp)
    }

    fn compile_only(
        &self,
        unit: &recipe::UnitFile,
        source: &Path,
        includes: &[PathBuf],
        flags: &str,
        name: Option<&str>,
    ) -> Result<Result<RetainedObj, String>, crate::Error> {
        let portable_key = self.portable_key_for(source, includes, flags);
        if let Some(ref key) = portable_key
            && let Some((_, path, coff)) = self
                .load_verified_local_blob(key)
                .or_else(|| self.try_fetch_remote_blob(key))
        {
            return Ok(Ok(RetainedObj { coff, path }));
        }
        let compiled = self
            .inner
            .compile_only(unit, source, includes, flags, name)?;
        if let Ok(ref retained) = compiled
            && let Some(ref key) = portable_key
        {
            self.record_local_compile(key, &retained.path, &HashMap::new());
        }
        Ok(compiled)
    }

    fn check_object(
        &self,
        coff: &ObjectFile,
        unit: &recipe::UnitFile,
        addresses: Option<&[u64]>,
        runs: u64,
        seconds: Option<u64>,
    ) -> Result<HashMap<u64, FunctionCheck>, crate::Error> {
        self.inner
            .check_object(coff, unit, addresses, runs, seconds)
    }

    fn check_siblings(
        &self,
        coff: &ObjectFile,
        unit: &recipe::UnitFile,
        source_path: &Path,
        settled: &[u64],
        baseline_identities: &mut HashMap<u64, String>,
        target: Option<(u64, &str)>,
    ) -> Result<SiblingCheckResult, crate::Error> {
        self.inner.check_siblings(
            coff,
            unit,
            source_path,
            settled,
            baseline_identities,
            target,
        )
    }

    fn diagnose_seed(
        &self,
        coff: &ObjectFile,
        unit: &recipe::UnitFile,
        address: u64,
        seed: u64,
    ) -> Result<(bool, emulation_check::Divergence), crate::Error> {
        self.inner.diagnose_seed(coff, unit, address, seed)
    }
}
