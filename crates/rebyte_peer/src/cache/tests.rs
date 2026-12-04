//! Unit and two-node loopback E2E tests for `b"rebyte/cache-blobs/1"` alongside untouched
//! `b"rebyte/oplog-sync/1"`.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use rebyte_storage::{Database, ObjCacheEntry, OpBody, PeerId, PeerKey, Role};

use super::protocol::{
    CACHE_ALPN, CacheBlobPayload, CacheOffer, MAX_CACHE_BLOB_BYTES, is_amd64_coff, sha256_hex,
    verify_blob_payload,
};
use super::store::{
    CacheStore, FsCacheStore, blob_path_in_dir, pull_cache_from_peer_blocking, write_blob_atomic,
};
use crate::{LogAccess, Node, NodeOptions, OneShot, PeerConfig, RelayServer, run_blocking};

#[derive(Clone)]
struct MemLog(Arc<Mutex<Database>>);

impl MemLog {
    fn new() -> Self {
        Self(Arc::new(Mutex::new(Database::open_in_memory().unwrap())))
    }

    fn append(&self, key: &PeerKey, body: OpBody) -> rebyte_storage::Result<()> {
        let db = self.0.lock().unwrap();
        let now = db.oplog().version_vector()?.values().sum::<u64>() + 1_000;
        db.oplog().append(key, now, body).map(|_| ())
    }

    fn op_count(&self) -> u64 {
        self.0.lock().unwrap().oplog().op_count().unwrap()
    }
}

impl LogAccess for MemLog {
    fn run<T, F>(&self, f: F) -> crate::Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&Database) -> rebyte_storage::Result<T> + Send + 'static,
    {
        let db = self.0.lock().unwrap();
        Ok(f(&db)?)
    }
}

/// Minimal valid 20-byte Win64 AMD64 COFF header + payload tag.
fn synthetic_amd64_coff(tag: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0u8; 20];
    bytes[0..2].copy_from_slice(&0x8664u16.to_le_bytes());
    bytes.extend_from_slice(tag);
    bytes
}

/// Malicious / corrupted responder store that returns tampered bytes whose SHA-256 does not
/// match the advertised digest.
#[derive(Clone)]
struct TamperedCacheStore {
    key: String,
    good_sha: String,
    tampered_bytes: Vec<u8>,
}

impl CacheStore for TamperedCacheStore {
    fn available_keys(&self, _requested: &[String]) -> crate::Result<Vec<CacheOffer>> {
        Ok(vec![CacheOffer {
            portable_key: self.key.clone(),
            obj_sha256: self.good_sha.clone(),
            size_bytes: self.tampered_bytes.len() as u64,
            checker_digest: "chk-1".to_string(),
            has_verdict: false,
        }])
    }

    fn list_recent(&self, _limit: usize) -> crate::Result<Vec<CacheOffer>> {
        self.available_keys(&[])
    }

    fn read_blob(&self, portable_key: &str) -> crate::Result<Option<CacheBlobPayload>> {
        if portable_key != self.key {
            return Ok(None);
        }
        Ok(Some(CacheBlobPayload {
            portable_key: self.key.clone(),
            obj_sha256: self.good_sha.clone(),
            checker_digest: "chk-1".to_string(),
            verdict_json: None,
            obj_bytes: self.tampered_bytes.clone(),
        }))
    }

    fn put_blob(&self, _payload: &CacheBlobPayload, _from_peer: PeerId) -> crate::Result<()> {
        Ok(())
    }
}

#[test]
fn verify_blob_payload_enforces_key_sha256_and_size_cap() {
    let bytes = synthetic_amd64_coff(b"valid-obj-data");
    assert!(is_amd64_coff(&bytes));
    assert!(!is_amd64_coff(b"short"));
    assert!(!is_amd64_coff(&[0u8; 20]));

    let good = CacheBlobPayload {
        portable_key: "abcd1234".to_string(),
        obj_sha256: sha256_hex(&bytes),
        checker_digest: "chk-a".to_string(),
        verdict_json: Some(r#"{"verdict":"identical"}"#.to_string()),
        obj_bytes: bytes.clone(),
    };
    assert!(verify_blob_payload("abcd1234", &good).is_ok());

    // Wrong key rejected.
    assert!(verify_blob_payload("otherkey", &good).is_err());

    // Tampered bytes rejected.
    let mut tampered = good.clone();
    tampered.obj_bytes[20] ^= 0xff;
    let err = verify_blob_payload("abcd1234", &tampered).unwrap_err();
    assert!(err.to_string().contains("SHA-256 mismatch"), "{err}");

    // Oversized blob rejected.
    let mut huge = good;
    huge.obj_bytes = vec![0u8; MAX_CACHE_BLOB_BYTES + 1];
    let err = verify_blob_payload("abcd1234", &huge).unwrap_err();
    assert!(err.to_string().contains("exceeds"), "{err}");

    // Path traversal key rejected.
    let dir = tempfile::tempdir().unwrap();
    assert!(blob_path_in_dir(dir.path(), "../evil").is_err());
    assert!(blob_path_in_dir(dir.path(), "a").is_err());
    assert!(blob_path_in_dir(dir.path(), "ab12cd").is_ok());
}

#[test]
fn two_node_loopback_preserves_oplog_sync_and_transfers_verified_cache_blobs() {
    assert_eq!(CACHE_ALPN, b"rebyte/cache-blobs/1");
    let rt = crate::transport::relay::runtime().unwrap();
    let relay = rt
        .block_on(RelayServer::start("127.0.0.1:0".parse().unwrap()))
        .unwrap();
    let config = PeerConfig {
        relay_url: Some(format!("http://{}", relay.addr().unwrap())),
        ..PeerConfig::default()
    };

    let (sam, david, mallory) = (
        PeerKey::from_seed([41; 32]),
        PeerKey::from_seed([42; 32]),
        PeerKey::from_seed([43; 32]),
    );
    let sam_log = MemLog::new();
    sam_log
        .append(&sam, OpBody::PeerGenesis { name: "Sam".into() })
        .unwrap();
    sam_log
        .append(
            &sam,
            OpBody::PeerAdd {
                peer: david.id(),
                name: "David".into(),
                role: Role::Member,
            },
        )
        .unwrap();

    // Seed Sam's portable .obj + verdict cache.
    let tmp = tempfile::tempdir().unwrap();
    let sam_blobs = tmp.path().join("sam_blobs");
    let david_blobs = tmp.path().join("david_blobs");
    let sam_store = FsCacheStore::new(sam_log.clone(), sam_blobs.clone());

    let key = "0123456789abcdef0123456789abcdef";
    let obj_bytes = synthetic_amd64_coff(b"compiled-unit-body-v1");
    let obj_sha = sha256_hex(&obj_bytes);
    let verdict_json = r#"{"140001000":{"verdict":"identical","same":16,"bytes":16}}"#.to_string();
    write_blob_atomic(&blob_path_in_dir(&sam_blobs, key).unwrap(), &obj_bytes).unwrap();
    sam_log
        .run({
            let key = key.to_string();
            let obj_sha = obj_sha.clone();
            let verdict_json = verdict_json.clone();
            let size_bytes = obj_bytes.len() as u64;
            move |db| {
                db.obj_cache().upsert(&ObjCacheEntry {
                    portable_key: key,
                    obj_sha256: obj_sha,
                    size_bytes,
                    checker_digest: "chk-e2e-v1".to_string(),
                    verdict_json: Some(verdict_json),
                    peer_id: None,
                    updated_at: 1000,
                })
            }
        })
        .unwrap();

    let node = rt
        .block_on(Node::start_with_cache(
            sam_log.clone(),
            sam_store,
            NodeOptions {
                seed: sam.seed(),
                config: config.clone(),
                status_path: None,
            },
        ))
        .unwrap();

    // (a) Existing `b"rebyte/oplog-sync/1"` still syncs Sam -> David unchanged.
    let david_log = MemLog::new();
    let david_config = PeerConfig {
        inviter: Some(sam.id().to_hex()),
        ..config.clone()
    };
    let oplog_outcomes = run_blocking(
        david_log.clone(),
        david.seed(),
        &david_config,
        None,
        OneShot::Sync,
        Duration::from_secs(20),
    )
    .unwrap();
    assert_eq!(oplog_outcomes[0].result.as_ref().unwrap().received, 2);
    let david_ops_before_cache = david_log.op_count();
    let sam_ops_before_cache = sam_log.op_count();

    // (b) Non-member Mallory is refused `b"rebyte/cache-blobs/1"`.
    let mallory_log = MemLog::new();
    let mallory_store = FsCacheStore::new(mallory_log.clone(), tmp.path().join("mallory_blobs"));
    let mallory_res = pull_cache_from_peer_blocking(
        mallory_log,
        mallory_store,
        mallory.seed(),
        &config,
        Some(vec![sam.id()]),
        None,
        32,
        Duration::from_secs(10),
    )
    .unwrap();
    assert!(
        mallory_res[0].result.is_err(),
        "non-member Mallory must be rejected: {:?}",
        mallory_res[0].result
    );

    // (c) Authenticated member David pulls the `.obj` blob + verdict payload over `CACHE_ALPN`.
    let david_store = FsCacheStore::new(david_log.clone(), david_blobs.clone());
    let cache_outcomes = pull_cache_from_peer_blocking(
        david_log.clone(),
        david_store.clone(),
        david.seed(),
        &david_config,
        Some(vec![sam.id()]),
        None,
        32,
        Duration::from_secs(20),
    )
    .unwrap();
    let report = cache_outcomes[0].result.as_ref().unwrap();
    assert_eq!(report.offered, 1);
    assert_eq!(report.fetched, 1);
    assert_eq!(report.skipped, 0);
    assert_eq!(report.bytes_received, obj_bytes.len() as u64);

    // Verify downloaded blob bytes, index row, and ZERO writes to `state.db::ops`.
    let downloaded_path = blob_path_in_dir(&david_blobs, key).unwrap();
    assert_eq!(std::fs::read(&downloaded_path).unwrap(), obj_bytes);
    let entry = david_log
        .run({
            let key = key.to_string();
            move |db| db.obj_cache().get(&key)
        })
        .unwrap()
        .expect("indexed in David cache.obj_cache_index");
    assert_eq!(entry.obj_sha256, obj_sha);
    assert_eq!(entry.checker_digest, "chk-e2e-v1");
    assert_eq!(entry.verdict_json.as_deref(), Some(verdict_json.as_str()));
    assert_eq!(entry.peer_id.as_deref(), Some(sam.id().to_hex().as_str()));
    assert_eq!(david_log.op_count(), david_ops_before_cache);
    assert_eq!(sam_log.op_count(), sam_ops_before_cache);

    // Second pull skips already-cached key cleanly.
    let second = pull_cache_from_peer_blocking(
        david_log.clone(),
        david_store.clone(),
        david.seed(),
        &david_config,
        Some(vec![sam.id()]),
        None,
        32,
        Duration::from_secs(20),
    )
    .unwrap();
    let second_report = second[0].result.as_ref().unwrap();
    assert_eq!(second_report.fetched, 0);
    assert_eq!(second_report.skipped, 1);

    rt.block_on(node.shutdown());

    // (d) Tampered bytes returned by a peer fail SHA-256 integrity verification and are NOT stored.
    let bad_key = "deadbeefcafebabe0000111122223333";
    let good_bytes = synthetic_amd64_coff(b"expected-clean-bytes");
    let mut corrupted = good_bytes.clone();
    corrupted[21] ^= 0x55;
    let bad_store = TamperedCacheStore {
        key: bad_key.to_string(),
        good_sha: sha256_hex(&good_bytes),
        tampered_bytes: corrupted,
    };
    let bad_node = rt
        .block_on(Node::start_with_cache(
            sam_log.clone(),
            bad_store,
            NodeOptions {
                seed: sam.seed(),
                config: config.clone(),
                status_path: None,
            },
        ))
        .unwrap();
    let bad_outcomes = pull_cache_from_peer_blocking(
        david_log.clone(),
        david_store,
        david.seed(),
        &david_config,
        Some(vec![sam.id()]),
        Some(vec![bad_key.to_string()]),
        32,
        Duration::from_secs(20),
    )
    .unwrap();
    let err = bad_outcomes[0]
        .result
        .as_ref()
        .expect_err("tampered blob must be rejected");
    assert!(err.contains("SHA-256 mismatch"), "got: {err}");
    assert!(!blob_path_in_dir(&david_blobs, bad_key).unwrap().exists());

    rt.block_on(bad_node.shutdown());
    rt.block_on(relay.shutdown());
}
