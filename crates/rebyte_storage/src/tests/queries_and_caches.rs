//! Tests for bulk unit queries, UI projections, cached ledgers, workstation caches,
//! `verdicts` bit-63 seeds, `units_revision`, `data_version`, and standalone Ghidra reads.

use std::collections::{BTreeMap, HashSet};

use super::fixtures::{build_synthetic_export_dir, sample_unit};
use crate::*;

const TEST_IMAGE_BASE: u64 = 0x1_4000_0000;

#[test]
fn bulk_queries_ledgers_and_caches_work() {
    let db = Database::open_in_memory().unwrap();

    // Units + bulk load + areas + find + state summary
    let u1 = sample_unit();
    let u2 = UnitDoc {
        area: "uav".to_string(),
        stem: "Drone".to_string(),
        class_name: "UavDrone".to_string(),
        rows: vec![FunctionRow {
            address: 0x140001000,
            bytes: 32,
            state: FunctionState::Open,
            source: String::new(),
            symbol: String::new(),
            flags: String::new(),
            waiver: Vec::new(),
            updated_at: 1,
        }],
    };
    db.units().upsert_doc("main", &u1, false, 1).unwrap();
    db.units().upsert_doc("main", &u2, false, 1).unwrap();
    assert_eq!(
        db.units().list_areas("main").unwrap(),
        vec!["ai-brain".to_string(), "uav".to_string()]
    );
    assert_eq!(db.units().load_all_docs("main", None).unwrap().len(), 2);
    assert_eq!(db.units().find("main", "uav").unwrap().len(), 1);
    assert_eq!(db.units().find("main", "UavDrone").unwrap().len(), 1);
    assert_eq!(db.units().find("main", "Drone").unwrap().len(), 1);
    assert_eq!(
        db.units().count_units_and_functions("main").unwrap(),
        (2, 3)
    );
    assert!(
        !db.units()
            .function_state_summary("main")
            .unwrap()
            .is_empty()
    );

    // Cached claims and waivers
    db.claims()
        .replace(
            "main",
            &[ClaimRecord {
                owner: "Sam".to_string(),
                area: "all-engine".to_string(),
                min_bytes: 0,
                max_bytes: 25,
                status: "active".to_string(),
                note: "test".to_string(),
            }],
        )
        .unwrap();
    assert_eq!(db.claims().list("main").unwrap().len(), 1);

    db.waivers()
        .replace(
            "main",
            &[WaiverRecord {
                address: 0x1413ac8e0,
                unit: "ai-brain/SuppressCache".to_string(),
                instructions: vec![0x1413aca67],
                signer: "Sam".to_string(),
                date: "2026-11-24".to_string(),
                reason: "dead".to_string(),
            }],
        )
        .unwrap();
    assert_eq!(db.waivers().list("main").unwrap().len(), 1);

    // Undname batch, skipped_addrs replace + populated flag + load_set
    db.undname()
        .upsert_batch(&[("?foo@@YAXXZ".to_string(), "void foo(void)".to_string())])
        .unwrap();
    assert_eq!(
        db.undname()
            .load_all()
            .unwrap()
            .get("?foo@@YAXXZ")
            .map(String::as_str),
        Some("void foo(void)")
    );
    assert!(!db.skipped_addrs().has_populated().unwrap());
    db.skipped_addrs()
        .replace(&[(0x140001000, "import thunk".to_string())])
        .unwrap();
    assert!(db.skipped_addrs().has_populated().unwrap());
    assert_eq!(db.skipped_addrs().list().unwrap().len(), 1);
    assert_eq!(
        db.skipped_addrs().load_set().unwrap(),
        HashSet::from([0x140001000])
    );

    // Calls batch, filtering across all 4 (worktree, address) branches, token sums & tailing
    let c1 = db
        .calls()
        .insert(&CallRecord {
            logged_at: 0,
            worktree: String::new(),
            job_id: None,
            class: "A".to_string(),
            address: Some(0x140001000),
            address_text: "0x140001000".to_string(),
            bytes: Some(32),
            level: "L1".to_string(),
            try_no: Some(1),
            model: "sonnet".to_string(),
            output_tokens: Some(100),
            outcome: "identical".to_string(),
            ..CallRecord::default()
        })
        .unwrap();
    let c2 = db
        .calls()
        .insert(&CallRecord {
            logged_at: 10,
            worktree: "main".to_string(),
            job_id: None,
            class: "B".to_string(),
            address: Some(0x140002000),
            address_text: "0x140002000".to_string(),
            bytes: Some(40),
            level: "L1".to_string(),
            try_no: Some(1),
            model: "sonnet".to_string(),
            output_tokens: Some(250),
            outcome: "equivalent".to_string(),
            ..CallRecord::default()
        })
        .unwrap();
    assert_eq!(db.calls().max_id().unwrap(), c2);
    assert_eq!(db.calls().sum_output_tokens_since(c1).unwrap(), 250);
    assert_eq!(db.calls().list_after_id(c1).unwrap().len(), 1);
    assert_eq!(db.calls().list_legacy().unwrap().len(), 1);
    assert_eq!(db.calls().list(None, None, None).unwrap().len(), 2);
    assert_eq!(db.calls().list(None, None, Some(1)).unwrap().len(), 1);
    assert_eq!(
        db.calls().list(Some("main"), None, Some(10)).unwrap().len(),
        1
    );
    assert_eq!(
        db.calls()
            .list(None, Some(0x140001000), Some(10))
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        db.calls()
            .list(Some("main"), Some(0x140002000), Some(10))
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        db.calls()
            .insert_batch(&[CallRecord {
                logged_at: 20,
                worktree: "main".to_string(),
                class: "C".to_string(),
                level: "L2".to_string(),
                model: "opus".to_string(),
                outcome: "open".to_string(),
                ..CallRecord::default()
            }])
            .unwrap(),
        1
    );
    assert_eq!(db.calls().count().unwrap(), 3);

    // Embeddings filtered by (model, dim) & load_hashes_for_model_dim
    db.embeddings()
        .upsert_batch(&[
            EmbeddingRecord {
                model: "gemini-embedding-001".to_string(),
                address: 0x140001000,
                dim: 4,
                text_sha256: "a".to_string(),
                vector: vec![1.0, 0.0, 0.0, 0.0],
                updated_at: 1,
            },
            EmbeddingRecord {
                model: "gemini-embedding-001".to_string(),
                address: 0x140002000,
                dim: 2,
                text_sha256: "b".to_string(),
                vector: vec![1.0, 0.0],
                updated_at: 1,
            },
        ])
        .unwrap();
    assert_eq!(
        db.embeddings()
            .load_for_model_dim("gemini-embedding-001", 4)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        db.embeddings()
            .count(Some("gemini-embedding-001"), Some(4))
            .unwrap(),
        1
    );
    let emb_hashes = db
        .embeddings()
        .load_hashes_for_model_dim("gemini-embedding-001", 4)
        .unwrap();
    assert_eq!(emb_hashes.get(&0x140001000).map(String::as_str), Some("a"));
    assert!(!emb_hashes.contains_key(&0x140002000));

    // Corpus features batch + load_hashes + load_all + delete
    db.corpus_features()
        .upsert_batch(&[
            CorpusFeatureRecord {
                address: 0x140001000,
                area: "uav".to_string(),
                unit_name: "Drone".to_string(),
                size: 32,
                source_sha256: "sha-1".to_string(),
                cpp_code: "void a() {}".to_string(),
                is_ctor_vftable: false,
                is_multi_vftable: false,
                has_virtual_call: false,
                has_float_sse: false,
                has_interlocked: false,
                has_string_or_alloc: false,
                has_autoarray: false,
                has_global_dat: false,
                has_dllimport: false,
                returns_this_or_ptr: false,
                callees: vec![],
                field_offsets: vec![],
            },
            CorpusFeatureRecord {
                address: 0x140002000,
                area: "uav".to_string(),
                unit_name: "Drone".to_string(),
                size: 48,
                source_sha256: "sha-2".to_string(),
                cpp_code: "void b() {}".to_string(),
                is_ctor_vftable: true,
                is_multi_vftable: false,
                has_virtual_call: false,
                has_float_sse: false,
                has_interlocked: false,
                has_string_or_alloc: false,
                has_autoarray: false,
                has_global_dat: false,
                has_dllimport: false,
                returns_this_or_ptr: true,
                callees: vec![0x140001000],
                field_offsets: vec![0x8],
            },
        ])
        .unwrap();
    let corpus_hashes = db.corpus_features().load_hashes().unwrap();
    assert_eq!(corpus_hashes.len(), 2);
    assert_eq!(
        corpus_hashes.get(&0x140001000).map(String::as_str),
        Some("sha-1")
    );
    assert_eq!(
        corpus_hashes.get(&0x140002000).map(String::as_str),
        Some("sha-2")
    );
    assert_eq!(db.corpus_features().load_all().unwrap().len(), 2);
    assert!(db.corpus_features().delete(0x140001000).unwrap());
    assert_eq!(db.corpus_features().load_hashes().unwrap().len(), 1);

    // Standalone ghidra.db queries
    let fixture = build_synthetic_export_dir();
    let export_path = fixture.path().join("ghidra.db");
    build_ghidra_db(fixture.path(), &export_path, "pin", TEST_IMAGE_BASE).unwrap();
    let exp_db = Database::open_ghidra_ro(&export_path).unwrap();
    assert_eq!(exp_db.ghidra().all_function_meta().unwrap().len(), 3);
    assert!(
        exp_db
            .ghidra()
            .pseudo_c(0x14022e9e0)
            .unwrap()
            .unwrap()
            .contains("return p2")
    );
    assert_eq!(exp_db.ghidra().all_callees().unwrap().len(), 3);
    assert_eq!(exp_db.ghidra().all_vtables().unwrap().len(), 2);
    assert_eq!(
        exp_db
            .ghidra()
            .vtable_map_by_va()
            .unwrap()
            .get(&(TEST_IMAGE_BASE + 0x1ba5cb0))
            .map(String::as_str),
        Some("ObjectColored")
    );
}

#[test]
fn verdicts_bit63_u64_seed_roundtrip_and_batch_upsert() {
    let db = Database::open_in_memory().unwrap();
    let seeds = [0u64, 1u64 << 63, 0xdead_beef_cafe_babe, u64::MAX];
    let records: Vec<VerdictRecord> = seeds
        .iter()
        .enumerate()
        .map(|(idx, &seed)| VerdictRecord {
            fingerprint: format!("fp-seed-{idx}"),
            address: 0x140500000,
            checker_digest: "chk-v2".to_string(),
            verdict: "equivalent".to_string(),
            seed,
            runs: 100,
            skipped: 0,
            coverage: 1.0,
            missed_total: 0,
            stopped: "done".to_string(),
            seconds: 0.25,
            signature: "int()".to_string(),
            detail: Vec::new(),
            missed: Vec::new(),
            statuses: BTreeMap::new(),
            divergence_json: None,
            created_at: 100 + idx as i64,
        })
        .collect();

    assert_eq!(db.verdicts().upsert_batch(&records).unwrap(), seeds.len());
    assert_eq!(db.verdicts().count().unwrap(), seeds.len() as u64);

    for (idx, &expected_seed) in seeds.iter().enumerate() {
        let got = db
            .verdicts()
            .get(&format!("fp-seed-{idx}"))
            .unwrap()
            .unwrap();
        assert_eq!(got.seed, expected_seed);
    }

    let by_addr = db.verdicts().list_by_address(0x140500000).unwrap();
    let returned_seeds: Vec<u64> = by_addr.into_iter().map(|v| v.seed).collect();
    // Ordered newest-first (`created_at DESC`).
    assert_eq!(
        returned_seeds,
        vec![u64::MAX, 0xdead_beef_cafe_babe, 1u64 << 63, 0]
    );
}

#[test]
fn units_area_projection_ui_index_revision_and_data_version() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("rebyte.db");
    let rw = Database::open_rw(&db_path).unwrap();
    let ro = Database::open_ro(&db_path).unwrap();

    assert_eq!(rw.meta().units_revision().unwrap(), 0);
    let dv0 = ro.data_version().unwrap();

    let empty_unit = UnitDoc {
        area: "empty-area".to_string(),
        stem: "EmptyHeader".to_string(),
        class_name: "EmptyHeader".to_string(),
        rows: Vec::new(),
    };
    let uav_unit = UnitDoc {
        area: "uav".to_string(),
        stem: "Drone".to_string(),
        class_name: "UavDrone".to_string(),
        rows: vec![FunctionRow {
            address: 0x140001000,
            bytes: 32,
            state: FunctionState::Open,
            source: String::new(),
            symbol: String::new(),
            flags: String::new(),
            waiver: Vec::new(),
            updated_at: 1,
        }],
    };
    let sound_unit = UnitDoc {
        area: "sound".to_string(),
        stem: "Mixer".to_string(),
        class_name: "SoundMixer".to_string(),
        rows: vec![FunctionRow {
            address: 0x140002000,
            bytes: 64,
            state: FunctionState::Identical,
            source: String::new(),
            symbol: String::new(),
            flags: String::new(),
            waiver: Vec::new(),
            updated_at: 1,
        }],
    };

    rw.units().upsert_doc("main", &uav_unit, false, 1).unwrap();
    let rev1 = rw.meta().units_revision().unwrap();
    assert!(rev1 > 0);
    // Separate RO connection observes data_version change after RW commit.
    assert_ne!(ro.data_version().unwrap(), dv0);

    rw.units()
        .upsert_doc("main", &sample_unit(), false, 1)
        .unwrap();
    rw.units()
        .upsert_doc("main", &empty_unit, false, 1)
        .unwrap();
    rw.units()
        .upsert_doc("main", &sound_unit, false, 1)
        .unwrap();

    // `load_docs_for_areas` deduplicates, ignores missing areas, excludes unselected areas, and sorts.
    let subset = rw
        .units()
        .load_docs_for_areas("main", &["uav", "ai-brain", "uav", "nonexistent"])
        .unwrap();
    let subset_keys: Vec<(&str, &str)> = subset
        .iter()
        .map(|d| (d.area.as_str(), d.stem.as_str()))
        .collect();
    assert_eq!(
        subset_keys,
        vec![("ai-brain", "SuppressCache"), ("uav", "Drone")]
    );
    assert!(
        rw.units()
            .load_docs_for_areas("main", &[])
            .unwrap()
            .is_empty()
    );

    // Mark one address skipped -> bumps units_revision and sets `skipped = true` in UI projection.
    let rev_before_skip = rw.meta().units_revision().unwrap();
    rw.skipped_addrs().upsert(0x140001000, "thunk").unwrap();
    let rev_after_skip = rw.meta().units_revision().unwrap();
    assert!(rev_after_skip > rev_before_skip);

    let ui = ro.units().load_ui_index_rows("main").unwrap();
    let ui_units: Vec<(&str, &str)> = ui
        .units
        .iter()
        .map(|u| (u.area.as_str(), u.stem.as_str()))
        .collect();
    assert_eq!(
        ui_units,
        vec![
            ("ai-brain", "SuppressCache"),
            ("empty-area", "EmptyHeader"),
            ("sound", "Mixer"),
            ("uav", "Drone"),
        ]
    );
    assert_eq!(ui.rows.len(), 4);
    // Rows align with their unit_idx even across the empty unit ("empty-area").
    assert_eq!(ui.rows[0].unit_idx, 0);
    assert_eq!(ui.rows[0].address, 0x1413ab8ac);
    assert!(!ui.rows[0].skipped);
    assert_eq!(ui.rows[1].unit_idx, 0);
    assert_eq!(ui.rows[1].address, 0x1413ac8e0);
    assert_eq!(ui.rows[2].unit_idx, 2);
    assert_eq!(ui.rows[2].address, 0x140002000);
    assert!(!ui.rows[2].skipped);
    assert_eq!(ui.rows[3].unit_idx, 3);
    assert_eq!(ui.rows[3].address, 0x140001000);
    assert!(ui.rows[3].skipped);

    // State update and delete both bump `units_revision`.
    assert!(
        rw.units()
            .update_function_state(
                "main",
                0x140001000,
                FunctionState::Review,
                "",
                "",
                "",
                &[],
                2
            )
            .unwrap()
    );
    let rev_after_update = rw.meta().units_revision().unwrap();
    assert!(rev_after_update > rev_after_skip);

    rw.units().delete("main", "sound", "Mixer").unwrap();
    assert!(rw.meta().units_revision().unwrap() > rev_after_update);
}

#[test]
fn gemini_quota_upsert_replace_and_prune_roundtrip() {
    let db = Database::open_in_memory().unwrap();
    assert!(db.gemini_quota().load_active(1000).unwrap().is_empty());

    db.gemini_quota()
        .upsert(0, "gemini-2.5-pro", 2000, 1000)
        .unwrap();
    db.gemini_quota()
        .upsert(1, "gemini-2.5-flash", 1500, 1000)
        .unwrap();
    db.gemini_quota()
        .upsert(2, "gemini-2.5-flash", 900, 1000)
        .unwrap();

    // `load_active(1000)` skips expired entry (key 2 at 900) and orders by (key_index, model).
    let active = db.gemini_quota().load_active(1000).unwrap();
    assert_eq!(
        active,
        vec![
            crate::GeminiQuotaRecord {
                key_index: 0,
                model: "gemini-2.5-pro".to_string(),
                exhausted_until_epoch: 2000,
                updated_at: 1000,
            },
            crate::GeminiQuotaRecord {
                key_index: 1,
                model: "gemini-2.5-flash".to_string(),
                exhausted_until_epoch: 1500,
                updated_at: 1000,
            },
        ]
    );

    // Upsert updates existing key/model timestamp in place.
    db.gemini_quota()
        .upsert(0, "gemini-2.5-pro", 2500, 1050)
        .unwrap();
    let updated = db.gemini_quota().load_active(1050).unwrap();
    assert_eq!(updated[0].exhausted_until_epoch, 2500);
    assert_eq!(updated[0].updated_at, 1050);

    // `prune_expired` drops rows with `exhausted_until_epoch <= now`.
    assert_eq!(db.gemini_quota().prune_expired(1500).unwrap(), 2);
    assert_eq!(db.gemini_quota().load_active(1500).unwrap().len(), 1);

    // `replace_active` replaces all rows atomically and skips already-expired entries.
    let stored = db
        .gemini_quota()
        .replace_active(
            &[
                (3, "gemini-2.5-pro".to_string(), 1400),
                (4, "gemini-2.5-pro".to_string(), 3000),
            ],
            1500,
            1500,
        )
        .unwrap();
    assert_eq!(stored, 1);
    let after_replace = db.gemini_quota().load_active(1500).unwrap();
    assert_eq!(
        after_replace,
        vec![crate::GeminiQuotaRecord {
            key_index: 4,
            model: "gemini-2.5-pro".to_string(),
            exhausted_until_epoch: 3000,
            updated_at: 1500,
        }]
    );
}

#[test]
fn obj_cache_index_crud_stats_and_zero_oplog_writes() {
    let db = Database::open_in_memory().unwrap();
    assert_eq!(db.oplog().op_count().unwrap(), 0);
    assert_eq!(db.obj_cache().count().unwrap(), 0);
    assert_eq!(db.obj_cache().stats().unwrap(), ObjCacheStats::default());

    let local = ObjCacheEntry {
        portable_key: "pk-local-01".to_string(),
        obj_sha256: "aaaa".repeat(16),
        size_bytes: 1024,
        checker_digest: "chk-v1".to_string(),
        verdict_json: None,
        peer_id: None,
        updated_at: 100,
    };
    let peer = ObjCacheEntry {
        portable_key: "pk-peer-02".to_string(),
        obj_sha256: "bbbb".repeat(16),
        size_bytes: 2048,
        checker_digest: "chk-v1".to_string(),
        verdict_json: Some(r#"{"verdict":"identical"}"#.to_string()),
        peer_id: Some("peer-david".to_string()),
        updated_at: 200,
    };
    db.obj_cache().upsert(&local).unwrap();
    db.obj_cache().upsert(&peer).unwrap();

    assert_eq!(db.obj_cache().count().unwrap(), 2);
    assert_eq!(
        db.obj_cache().get("pk-local-01").unwrap(),
        Some(local.clone())
    );
    assert_eq!(
        db.obj_cache().get("pk-peer-02").unwrap(),
        Some(peer.clone())
    );
    assert_eq!(db.obj_cache().get("missing").unwrap(), None);

    let recent = db.obj_cache().list_recent(10).unwrap();
    assert_eq!(
        recent
            .iter()
            .map(|e| e.portable_key.as_str())
            .collect::<Vec<_>>(),
        vec!["pk-peer-02", "pk-local-01"]
    );

    let filtered = db
        .obj_cache()
        .filter_existing(&[
            "pk-local-01".to_string(),
            "absent".to_string(),
            "pk-peer-02".to_string(),
        ])
        .unwrap();
    assert_eq!(filtered.len(), 2);

    // Upsert with verdict_json updates the existing local row and preserves stats accurately.
    let updated_local = ObjCacheEntry {
        verdict_json: Some(r#"{"verdict":"equivalent"}"#.to_string()),
        updated_at: 300,
        ..local
    };
    db.obj_cache().upsert(&updated_local).unwrap();
    assert!(db.obj_cache().touch("pk-peer-02", 400).unwrap());
    assert!(!db.obj_cache().touch("absent", 400).unwrap());

    let stats = db.obj_cache().stats().unwrap();
    assert_eq!(
        stats,
        ObjCacheStats {
            total_entries: 2,
            total_bytes: 3072,
            peer_entries: 1,
            with_verdict: 2,
        }
    );

    assert!(db.obj_cache().delete("pk-local-01").unwrap());
    assert!(!db.obj_cache().delete("pk-local-01").unwrap());
    assert_eq!(db.obj_cache().count().unwrap(), 1);

    // Strictly ephemeral cache table: zero rows written to permanent signed `state.db::ops`.
    assert_eq!(db.oplog().op_count().unwrap(), 0);
}

#[test]
fn c2_cache_tables_round_trip() {
    let db = Database::open_in_memory().unwrap();
    let cache = db.c2_cache();
    let symbols = vec![
        C2SymbolRecord {
            rva: 0x2aa18,
            size: 0x40,
            kind: "func".to_string(),
            module: "ncolor.obj".to_string(),
            mangled: "?NColor@@YAXPEAUtagFUNC@@@Z".to_string(),
        },
        C2SymbolRecord {
            rva: 0x831d40,
            size: 0,
            kind: "data".to_string(),
            module: String::new(),
            mangled: "?RegName@@3PAPEBDA".to_string(),
        },
    ];
    assert_eq!(
        cache.replace_symbols("40511f8285bfdbf4", &symbols).unwrap(),
        2
    );
    assert_eq!(cache.symbol_count("40511f8285bfdbf4").unwrap(), 2);
    assert_eq!(cache.symbols("40511f8285bfdbf4").unwrap(), symbols);
    assert_eq!(
        cache
            .replace_symbols("40511f8285bfdbf4", &symbols[..1])
            .unwrap(),
        1
    );
    assert_eq!(cache.symbol_count("40511f8285bfdbf4").unwrap(), 1);
    assert_eq!(cache.symbol_count("other").unwrap(), 0);

    let trace = C2TraceRecord {
        trace_key: "k1".to_string(),
        toolchain: "40511f8285bfdbf4".to_string(),
        source: "airplanex/AirplaneAutoEPE.cpp".to_string(),
        source_hash: "abc".to_string(),
        flags: "/O2 /GS- /fp:fast".to_string(),
        function: "FUN_1406aa1a0".to_string(),
        probe_kind: "regs".to_string(),
        config: "set tlsidx 96d1c8\n".to_string(),
        log: b"E 0 0 0 1 2 3 4 5 6 | 7\n".to_vec(),
        obj: vec![0x64, 0x86],
        obj_sha256: "def".to_string(),
        seconds: 2.5,
        updated_at: 7,
    };
    cache.put_trace(&trace).unwrap();
    assert_eq!(cache.trace("k1").unwrap(), Some(trace));
    assert!(cache.trace("k2").unwrap().is_none());
    assert_eq!(cache.trace_count().unwrap(), 1);

    let report = C2ReportRecord {
        trace_key: "k1".to_string(),
        probe_kind: "regs".to_string(),
        rendered: "=== NColor Summary ===\n".to_string(),
        model_json: "{}".to_string(),
        updated_at: 8,
    };
    cache.put_report(&report).unwrap();
    assert_eq!(cache.report("k1", "regs").unwrap(), Some(report));
    assert!(cache.report("k1", "slots").unwrap().is_none());
}
