//! Unit tests for `systems/verify/service/`: `LocalVerifier`, `CachedPeerVerifier` hit/miss &
//! remote peer fetch/tamper rejection, and portable cross-OS `.obj` key determinism.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use rebyte_core::units::{FunctionState, UnitFile, UnitFunction};
use rebyte_storage::{Database, sha256_hex};

use super::*;
use crate::engines::binary::object_file::{CODE, ObjectFile, Section, Symbol, write_coff};
use crate::engines::msvc::{
    compute_portable_obj_cache_key_with, normalize_portable_flags, normalize_portable_rel_include,
    portable_obj_cache_key,
};
use crate::systems::verify::emulation_check;
use crate::systems::verify::unit_check::{FunctionCheck, RetainedObj, SiblingCheckResult};

fn sample_unit() -> UnitFile {
    UnitFile {
        area: "shared".to_string(),
        stem: "Sample".to_string(),
        name: "Sample".to_string(),
        rows: vec![UnitFunction {
            address: 0x140001000,
            bytes: 6,
            state: FunctionState::Open,
            source: "src/shared/Sample.cpp".to_string(),
            symbol: "FUN_140001000".to_string(),
            flags: String::new(),
            waiver: Vec::new(),
        }],
    }
}

fn synthetic_coff_bytes() -> Vec<u8> {
    let sections = vec![Section {
        name: ".text".to_string(),
        data: vec![0xb8, 0x2a, 0x00, 0x00, 0x00, 0xc3],
        flags: CODE | 0x6050_0000,
        relocs: Vec::new(),
    }];
    let symbols = vec![Symbol {
        name: "FUN_140001000".to_string(),
        value: 0,
        section: 1,
        kind: 0x20,
        storage: 2,
    }];
    write_coff(&sections, &symbols)
}

struct MockVerifier {
    compile_calls: Arc<AtomicUsize>,
    check_calls: Arc<AtomicUsize>,
    scratch_obj: PathBuf,
}

impl Verifier for MockVerifier {
    fn compile_and_check(&self, req: &VerifyRequest<'_>) -> Result<VerifyResponse, crate::Error> {
        self.compile_calls.fetch_add(1, Ordering::SeqCst);
        self.check_calls.fetch_add(1, Ordering::SeqCst);
        let coff = ObjectFile::load(&self.scratch_obj)?;
        let mut checks = HashMap::new();
        for &addr in req.addresses.unwrap_or(&[0x140001000]) {
            checks.insert(
                addr,
                FunctionCheck {
                    verdict: "identical".to_string(),
                    same: Some(6),
                    bytes: Some(6),
                    ..FunctionCheck::default()
                },
            );
        }
        Ok(VerifyResponse {
            retained: Some(RetainedObj {
                coff,
                path: self.scratch_obj.clone(),
            }),
            build_error: None,
            checks,
            cache_hit: VerifyCacheHit::LocalCompile,
            portable_key: None,
        })
    }

    fn compile_only(
        &self,
        _unit: &UnitFile,
        _source: &Path,
        _includes: &[PathBuf],
        _flags: &str,
        _name: Option<&str>,
    ) -> Result<Result<RetainedObj, String>, crate::Error> {
        self.compile_calls.fetch_add(1, Ordering::SeqCst);
        let coff = ObjectFile::load(&self.scratch_obj)?;
        Ok(Ok(RetainedObj {
            coff,
            path: self.scratch_obj.clone(),
        }))
    }

    fn check_object(
        &self,
        _coff: &ObjectFile,
        _unit: &UnitFile,
        addresses: Option<&[u64]>,
        _runs: u64,
        _seconds: Option<u64>,
    ) -> Result<HashMap<u64, FunctionCheck>, crate::Error> {
        self.check_calls.fetch_add(1, Ordering::SeqCst);
        let mut checks = HashMap::new();
        for &addr in addresses.unwrap_or(&[0x140001000]) {
            checks.insert(
                addr,
                FunctionCheck {
                    verdict: "equivalent".to_string(),
                    same: Some(5),
                    bytes: Some(6),
                    ..FunctionCheck::default()
                },
            );
        }
        Ok(checks)
    }

    fn check_siblings(
        &self,
        _coff: &ObjectFile,
        _unit: &UnitFile,
        _source_path: &Path,
        _settled: &[u64],
        _baseline_identities: &mut HashMap<u64, String>,
        _target: Option<(u64, &str)>,
    ) -> Result<SiblingCheckResult, crate::Error> {
        Ok(SiblingCheckResult::default())
    }

    fn diagnose_seed(
        &self,
        _coff: &ObjectFile,
        _unit: &UnitFile,
        _address: u64,
        _seed: u64,
    ) -> Result<(bool, emulation_check::Divergence), crate::Error> {
        Err(crate::Error::Service("not used in mock".into()))
    }
}

struct MockRemoteFetcher {
    blob: Option<PeerFetchedBlob>,
    calls: Arc<AtomicUsize>,
}

impl PeerBlobFetcher for MockRemoteFetcher {
    fn fetch_blob(&self, portable_key: &str, _timeout: Duration) -> Option<PeerFetchedBlob> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.blob.clone().filter(|b| b.portable_key == portable_key)
    }
}

#[test]
fn portable_obj_cache_key_is_deterministic_across_os_paths_and_flags() {
    assert_eq!(
        normalize_portable_rel_include(r"Z:\a\b\Include\Foo.h"),
        normalize_portable_rel_include(r"C:\a\b\include\foo.h")
    );
    assert_eq!(
        normalize_portable_rel_include(r"Z:\a\b"),
        normalize_portable_rel_include(r"C:\a\b")
    );
    assert_eq!(normalize_portable_rel_include(r"Z:\a\b"), "a/b");

    // Wine-only `/cgthreads1`, `/MP4`, `/I...`, and flag ordering differences normalize identically.
    let linux_flags = normalize_portable_flags("/O2 /GS- /fp:fast /cgthreads1 /I/work/inc");
    let win_flags = normalize_portable_flags("-fp:fast /GS- /O2 /MP8 /IC:\\work\\inc");
    assert_eq!(linux_flags, win_flags);
    assert!(linux_flags.contains(&"/Z7".to_string()));
    assert!(!linux_flags.iter().any(|f| f.contains("cgthreads")));

    let k_linux = portable_obj_cache_key(
        "14.43.34808",
        "deadbeef",
        &["/O2 /GS- /cgthreads1".to_string()],
        &[
            r"Z:\a\b\engine.h".to_string(),
            r"Z:\a\b\Types.h".to_string(),
        ],
        "0123456789abcdef",
    );
    let k_win = portable_obj_cache_key(
        "14.43.34808",
        "DEADBEEF",
        &["-GS- /O2".to_string()],
        &[r"C:\a\b\types.h".to_string(), "c:/a/b/engine.h".to_string()],
        "0123456789ABCDEF",
    );
    assert_eq!(k_linux, k_win);

    // Changing toolset, cl.exe SHA-256, flag, include, or source digest invalidates the key.
    let k_diff_cl = portable_obj_cache_key(
        "14.43.34808",
        "cafebabe",
        &["/O2 /GS-".to_string()],
        &[r"C:\a\b\types.h".to_string(), "c:/a/b/engine.h".to_string()],
        "0123456789abcdef",
    );
    assert_ne!(k_linux, k_diff_cl);

    // Real directory test: same source & header under two different root folders (Linux LF vs
    // Windows CRLF + Wine `/cgthreads1` vs native flags) hash identically.
    let dir_a = tempfile::tempdir().unwrap();
    let dir_b = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir_a.path().join("inc/sub")).unwrap();
    std::fs::create_dir_all(dir_b.path().join("inc/sub")).unwrap();
    std::fs::write(dir_a.path().join("inc/sub/hdr.h"), "struct S { int x; };\n").unwrap();
    std::fs::write(
        dir_b.path().join("inc/sub/hdr.h"),
        "struct S { int x; };\r\n",
    )
    .unwrap();
    let src_a = dir_a.path().join("unit.cpp");
    let src_b = dir_b.path().join("unit.cpp");
    std::fs::write(&src_a, "#include \"sub/hdr.h\"\nint f() { return 42; }\n").unwrap();
    std::fs::write(
        &src_b,
        "#include \"sub/hdr.h\"\r\nint f() { return 42; }\r\n",
    )
    .unwrap();

    let ka = compute_portable_obj_cache_key_with(
        &src_a,
        &[dir_a.path().join("inc")],
        "/O2 /GS- /cgthreads1",
        "14.43.34808",
        "clsha256",
    )
    .unwrap();
    let kb = compute_portable_obj_cache_key_with(
        &src_b,
        &[dir_b.path().join("inc")],
        "-GS- /O2",
        "14.43.34808",
        "clsha256",
    )
    .unwrap();
    assert_eq!(ka, kb);
}

#[test]
fn cached_peer_verifier_handles_miss_local_hit_remote_hit_and_tamper_rejection() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("state.db");
    let blob_dir = dir.path().join("peer_objs");
    let _ = Database::open_rw(&db_path).unwrap();

    let src = dir.path().join("Sample.cpp");
    std::fs::write(&src, "int FUN_140001000() { return 42; }\n").unwrap();
    let coff_bytes = synthetic_coff_bytes();
    let scratch_obj = dir.path().join("mock.obj");
    std::fs::write(&scratch_obj, &coff_bytes).unwrap();

    let unit = sample_unit();
    let compile_calls = Arc::new(AtomicUsize::new(0));
    let check_calls = Arc::new(AtomicUsize::new(0));
    let config = PeerCacheConfig {
        db_path: db_path.clone(),
        blob_dir: blob_dir.clone(),
        checker_digest: "chk-test-v1".to_string(),
        remote_timeout: Duration::from_millis(500),
        toolset_override: Some(("14.43.34808".to_string(), "clsha".to_string())),
    };
    let verifier = CachedPeerVerifier::new(
        MockVerifier {
            compile_calls: Arc::clone(&compile_calls),
            check_calls: Arc::clone(&check_calls),
            scratch_obj: scratch_obj.clone(),
        },
        config.clone(),
    );

    let addrs = [0x140001000u64];
    let req = VerifyRequest::new(&unit, &src, &[], Some(&addrs));

    // 1. Cold miss delegates to inner verifier and records `.obj` + verdict in cache.obj_cache_index.
    let first = verifier.compile_and_check(&req).unwrap();
    assert_eq!(first.cache_hit, VerifyCacheHit::LocalCompile);
    assert_eq!(first.checks[&0x140001000].verdict, "identical");
    assert_eq!(compile_calls.load(Ordering::SeqCst), 1);
    assert_eq!(check_calls.load(Ordering::SeqCst), 1);
    let key = first.portable_key.clone().expect("portable key computed");

    // Verify ZERO writes to permanent signed `state.db::ops`.
    let db = Database::open_ro(&db_path).unwrap();
    assert_eq!(db.oplog().op_count().unwrap(), 0);
    assert_eq!(db.obj_cache().count().unwrap(), 1);
    drop(db);

    // 2. Second call hits local portable cache (0 extra compiles, 0 extra emulator checks!).
    let second = verifier.compile_and_check(&req).unwrap();
    assert_eq!(second.cache_hit, VerifyCacheHit::LocalPeerCache);
    assert_eq!(second.checks[&0x140001000].verdict, "identical");
    assert_eq!(compile_calls.load(Ordering::SeqCst), 1);
    assert_eq!(check_calls.load(Ordering::SeqCst), 1);

    // 3. Checker digest bump reuses cached `.obj` (0 extra compiles!) but re-checks object locally.
    let newer_cfg = PeerCacheConfig {
        checker_digest: "chk-test-v2".to_string(),
        ..config.clone()
    };
    let newer = CachedPeerVerifier::new(
        MockVerifier {
            compile_calls: Arc::clone(&compile_calls),
            check_calls: Arc::clone(&check_calls),
            scratch_obj: scratch_obj.clone(),
        },
        newer_cfg,
    );
    let rechecked = newer.compile_and_check(&req).unwrap();
    assert_eq!(rechecked.cache_hit, VerifyCacheHit::LocalPeerCache);
    assert_eq!(rechecked.checks[&0x140001000].verdict, "equivalent");
    assert_eq!(compile_calls.load(Ordering::SeqCst), 1);
    assert_eq!(check_calls.load(Ordering::SeqCst), 2);

    // 4. Remote peer hit on a clean workstation avoids local compile completely.
    let dir2 = tempfile::tempdir().unwrap();
    let db2_path = dir2.path().join("state.db");
    let _ = Database::open_rw(&db2_path).unwrap();
    let remote_calls = Arc::new(AtomicUsize::new(0));
    let remote_compile_calls = Arc::new(AtomicUsize::new(0));
    let remote_check_calls = Arc::new(AtomicUsize::new(0));
    let verdict_json =
        r#"{"140001000":{"verdict":"identical","same":6,"bytes":6,"notes":[]}}"#.to_string();
    let fetcher = Arc::new(MockRemoteFetcher {
        blob: Some(PeerFetchedBlob {
            peer_id: "aa".repeat(32),
            portable_key: key.clone(),
            obj_sha256: sha256_hex(&coff_bytes),
            checker_digest: "chk-test-v1".to_string(),
            verdict_json: Some(verdict_json),
            obj_bytes: coff_bytes.clone(),
        }),
        calls: Arc::clone(&remote_calls),
    });
    let peer_verifier = CachedPeerVerifier::with_remote(
        MockVerifier {
            compile_calls: Arc::clone(&remote_compile_calls),
            check_calls: Arc::clone(&remote_check_calls),
            scratch_obj: scratch_obj.clone(),
        },
        PeerCacheConfig {
            db_path: db2_path.clone(),
            blob_dir: dir2.path().join("peer_objs"),
            checker_digest: "chk-test-v1".to_string(),
            remote_timeout: Duration::from_millis(500),
            toolset_override: Some(("14.43.34808".to_string(), "clsha".to_string())),
        },
        fetcher,
    );
    let remote_hit = peer_verifier.compile_and_check(&req).unwrap();
    assert_eq!(remote_hit.cache_hit, VerifyCacheHit::RemotePeerCache);
    assert_eq!(remote_hit.checks[&0x140001000].verdict, "identical");
    assert_eq!(remote_calls.load(Ordering::SeqCst), 1);
    assert_eq!(remote_compile_calls.load(Ordering::SeqCst), 0);
    assert_eq!(remote_check_calls.load(Ordering::SeqCst), 0);

    // 5. Tampered remote blob is rejected and falls back cleanly to local inner verifier.
    let dir3 = tempfile::tempdir().unwrap();
    let db3_path = dir3.path().join("state.db");
    let _ = Database::open_rw(&db3_path).unwrap();
    let mut tampered_bytes = coff_bytes;
    tampered_bytes[20] ^= 0xff;
    let bad_compile_calls = Arc::new(AtomicUsize::new(0));
    let bad_verifier = CachedPeerVerifier::with_remote(
        MockVerifier {
            compile_calls: Arc::clone(&bad_compile_calls),
            check_calls: Arc::new(AtomicUsize::new(0)),
            scratch_obj,
        },
        PeerCacheConfig {
            db_path: db3_path,
            blob_dir: dir3.path().join("peer_objs"),
            checker_digest: "chk-test-v1".to_string(),
            remote_timeout: Duration::from_millis(500),
            toolset_override: Some(("14.43.34808".to_string(), "clsha".to_string())),
        },
        Arc::new(MockRemoteFetcher {
            blob: Some(PeerFetchedBlob {
                peer_id: "bb".repeat(32),
                portable_key: key,
                obj_sha256: "00".repeat(32),
                checker_digest: "chk-test-v1".to_string(),
                verdict_json: None,
                obj_bytes: tampered_bytes,
            }),
            calls: Arc::new(AtomicUsize::new(0)),
        }),
    );
    let fallback = bad_verifier.compile_and_check(&req).unwrap();
    assert_eq!(fallback.cache_hit, VerifyCacheHit::LocalCompile);
    assert_eq!(bad_compile_calls.load(Ordering::SeqCst), 1);

    // Verify `LocalVerifier` implements `Verifier` and is Send + Sync.
    fn assert_verifier<T: Verifier + Send + Sync>() {}
    assert_verifier::<LocalVerifier>();
    assert_verifier::<CachedPeerVerifier<LocalVerifier>>();
}
