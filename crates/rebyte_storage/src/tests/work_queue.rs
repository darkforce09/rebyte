//! Tests for strictly ephemeral `cache.work_queue` storage, same-class batch leasing,
//! lease expiry/renewal/release, level summaries, and zero writes to signed `state.db::ops`.

use crate::*;

#[allow(clippy::too_many_arguments)]
fn make_row(
    address: u64,
    area: &str,
    stem: &str,
    bytes: u64,
    scc_id: u32,
    scc_size: u32,
    graph_level: u32,
    unfinished_deps: u32,
    priority_rank: f64,
) -> WorkQueueRow {
    WorkQueueRow {
        worktree: "main".to_string(),
        address,
        area: area.to_string(),
        stem: stem.to_string(),
        bytes,
        state: "open".to_string(),
        scc_id,
        scc_size,
        graph_level,
        unfinished_deps,
        unblocks_count: 2,
        difficulty: 12.0,
        priority_rank,
        lease_owner: None,
        lease_batch_key: None,
        lease_expires_at: None,
        park_reason: String::new(),
        generator_digest: String::new(),
        checker_digest: String::new(),
        requeue_reason: String::new(),
    }
}

#[test]
fn work_queue_claims_same_class_batches_ephemerally_without_touching_ops() {
    let db = Database::open_in_memory().unwrap();
    let rows = vec![
        make_row(0x140001000, "ai", "Brain", 40, 1, 2, 0, 0, 100.0),
        make_row(0x140001040, "ai", "Brain", 50, 1, 2, 0, 0, 95.0),
        make_row(0x140001080, "ai", "Brain", 60, 2, 1, 0, 0, 80.0),
        make_row(0x1400010c0, "ai", "Brain", 70, 3, 1, 1, 1, 120.0), // blocked
        make_row(0x140002000, "ui", "Display", 30, 4, 1, 0, 0, 90.0),
    ];

    assert_eq!(
        db.work_queue().replace_for_worktree("main", &rows).unwrap(),
        5
    );
    assert_eq!(db.work_queue().count("main").unwrap(), 5);

    // Claim same-class batch: picks top ready unit (`ai/Brain`, 3 ready rows, skips blocked).
    let b1 = db
        .work_queue()
        .claim_batch("main", "worker-1", 8, 60, 1000, 0, u64::MAX, None)
        .unwrap();
    assert_eq!(b1.len(), 3);
    assert!(b1.iter().all(|r| r.area == "ai" && r.stem == "Brain"));
    assert!(
        b1.iter()
            .all(|r| r.lease_owner.as_deref() == Some("worker-1"))
    );
    // SCC members (scc_size == 2) come first in the batch.
    assert_eq!(b1[0].scc_id, 1);
    assert_eq!(b1[1].scc_id, 1);

    // Second worker cannot claim already-leased `ai/Brain`, so it gets `ui/Display`.
    let b2 = db
        .work_queue()
        .claim_batch("main", "worker-2", 8, 60, 1010, 0, u64::MAX, None)
        .unwrap();
    assert_eq!(b2.len(), 1);
    assert_eq!(b2[0].address, 0x140002000);

    // Renewing worker-1's lease keeps it alive past its original t=1060 expiry (while worker-2
    // is still alive until t=1070); after t=1070, worker-2's expired lease becomes reclaimable.
    assert_eq!(
        db.work_queue()
            .renew_batch("main", "worker-1", "ai/Brain", 60, 1050)
            .unwrap(),
        3
    );
    assert!(
        db.work_queue()
            .claim_batch("main", "worker-3", 8, 60, 1065, 0, u64::MAX, None)
            .unwrap()
            .is_empty()
    );
    // At t=1080 worker-2's `ui/Display` lease expired (1070), while worker-1's `ai/Brain` is still live (1110).
    let expired_reclaim = db
        .work_queue()
        .claim_batch("main", "worker-3", 8, 60, 1080, 0, u64::MAX, None)
        .unwrap();
    assert_eq!(expired_reclaim.len(), 1);
    assert_eq!(expired_reclaim[0].address, 0x140002000);
    // Releasing worker-1's `ai/Brain` batch makes it immediately claimable again.
    assert_eq!(
        db.work_queue()
            .release_batch("main", "worker-1", "ai/Brain")
            .unwrap(),
        3
    );
    let b3 = db
        .work_queue()
        .claim_batch("main", "worker-4", 2, 60, 1080, 0, u64::MAX, None)
        .unwrap();
    assert_eq!(b3.len(), 2);
    assert!(b3.iter().all(|r| r.stem == "Brain"));

    // Level summaries & SCC queries work accurately.
    let levels = db.work_queue().level_summary("main").unwrap();
    assert_eq!(levels.len(), 2);
    assert_eq!(levels[0].graph_level, 0);
    assert_eq!(levels[0].ready, 4);
    assert_eq!(levels[0].scc_cycle_members, 2);
    assert_eq!(levels[1].graph_level, 1);
    assert_eq!(levels[1].blocked, 1);
    assert_eq!(db.work_queue().scc_members("main", 1).unwrap().len(), 2);

    // CRITICAL GUARDRAIL: ephemeral queue and leases NEVER write to permanent signed `ops`.
    assert_eq!(db.oplog().op_count().unwrap(), 0);
}

#[test]
fn canonical_signatures_replace_upsert_and_batch_lookup_work() {
    let db = Database::open_in_memory().unwrap();
    let recs = vec![
        CanonicalSignatureRecord {
            address: 0x140141280,
            area: "shared".to_string(),
            unit_name: "free_140141280".to_string(),
            size: 379,
            cpp_signature: "void* FUN_140141280(void* table, const char** key)".to_string(),
            extern_decl: Some(
                "extern void* FUN_140141280(void* table, const char** key);".to_string(),
            ),
            is_member: false,
            owner_class: String::new(),
            source_file: "src/shared/free_140141280.cpp".to_string(),
            one_line_summary: "looks up key in hash table; returns entry*".to_string(),
            updated_at: 100,
        },
        CanonicalSignatureRecord {
            address: 0x140200100,
            area: "world".to_string(),
            unit_name: "Entity".to_string(),
            size: 64,
            cpp_signature: "int Entity::FUN_140200100(float dt) const".to_string(),
            extern_decl: None,
            is_member: true,
            owner_class: "Entity".to_string(),
            source_file: "src/world/Entity.cpp".to_string(),
            one_line_summary: "returns int".to_string(),
            updated_at: 101,
        },
    ];
    assert_eq!(db.canonical_signatures().replace_all(&recs).unwrap(), 2);
    assert_eq!(db.canonical_signatures().count().unwrap(), 2);
    let hit = db.canonical_signatures().get(0x140141280).unwrap().unwrap();
    assert_eq!(
        hit.extern_decl.as_deref(),
        Some("extern void* FUN_140141280(void* table, const char** key);")
    );
    let batch = db
        .canonical_signatures()
        .get_batch(&[0x140200100, 0x149999999, 0x140141280])
        .unwrap();
    assert_eq!(batch.len(), 2);

    let mut updated = hit;
    updated.size = 380;
    db.canonical_signatures().upsert(&updated).unwrap();
    assert_eq!(
        db.canonical_signatures()
            .get(0x140141280)
            .unwrap()
            .unwrap()
            .size,
        380
    );
    assert_eq!(db.oplog().op_count().unwrap(), 0);
}

#[test]
fn kuna_cache_and_history_v3_call_attribution_round_trip() {
    use crate::{CallRecord, KunaCacheRecord};

    let db = Database::open_in_memory().unwrap();
    let rec = KunaCacheRecord {
        address: 0x14013fe30,
        assertion_hash: "abc123".to_string(),
        kuna_commit: "f512b4210".to_string(),
        pseudo_c: "void FUN_14013fe30(void *a0, int a1) {}".to_string(),
        assertions_applied: 12,
        assertions_rejected: 0,
        updated_at: 42,
    };
    assert_eq!(
        db.kuna_cache()
            .upsert_batch(std::slice::from_ref(&rec))
            .unwrap(),
        1
    );
    assert_eq!(db.kuna_cache().count().unwrap(), 1);
    assert_eq!(
        db.kuna_cache()
            .get(0x14013fe30, "abc123", "f512b4210")
            .unwrap(),
        Some(rec)
    );
    assert!(
        db.kuna_cache()
            .get(0x14013fe30, "other", "f512b4210")
            .unwrap()
            .is_none()
    );

    let call = CallRecord {
        logged_at: 200,
        worktree: "main".to_string(),
        class: "Thing".to_string(),
        address: Some(0x14013fe30),
        address_text: "0x14013fe30".to_string(),
        bytes: Some(375),
        level: "L1".to_string(),
        model: "agy/gemini-4-hydrogen:low".to_string(),
        outcome: "equivalent".to_string(),
        context_providers_json: Some(r#"[{"id":"kuna_pseudoc","chars":2100,"ms":20}]"#.to_string()),
        match_pct: Some(92.5),
        difficulty: Some(3.4),
        diff_summary_json: Some(r#"{"offset":1}"#.to_string()),
        ..CallRecord::default()
    };
    let id = db.calls().insert(&call).unwrap();
    let got = db.calls().get(id).unwrap().expect("inserted call");
    assert_eq!(got.context_providers_json, call.context_providers_json);
    assert_eq!(got.match_pct, Some(92.5));
    assert_eq!(got.difficulty, Some(3.4));
    assert_eq!(got.diff_summary_json, call.diff_summary_json);
}

#[test]
fn t30_low_run_review_filter_requeue_query_and_latest_checker_digests() {
    use std::collections::BTreeMap;

    let db = Database::open_in_memory().unwrap();
    db.units()
        .upsert_doc(
            "main",
            &UnitDoc {
                area: "shared".to_string(),
                stem: "LowRunUnit".to_string(),
                class_name: "LowRunUnit".to_string(),
                rows: vec![
                    FunctionRow {
                        address: 0x14018bcc0,
                        bytes: 800,
                        state: FunctionState::Review,
                        source: "src/shared/LowRunUnit.cpp".to_string(),
                        symbol: String::new(),
                        flags: String::new(),
                        waiver: Vec::new(),
                        updated_at: 1,
                    },
                    FunctionRow {
                        address: 0x14018bd00,
                        bytes: 800,
                        state: FunctionState::Review,
                        source: "src/shared/LowRunUnit.cpp".to_string(),
                        symbol: String::new(),
                        flags: String::new(),
                        waiver: Vec::new(),
                        updated_at: 1,
                    },
                ],
            },
            false,
            1,
        )
        .unwrap();

    // 1. Low-run not-covered at coverage=1.0 (80 valid runs < MIN_PROMOTABLE_RUNS=200) must NOT
    //    surface as stale, only in list_low_run_reviews.
    db.verdicts()
        .upsert(&VerdictRecord {
            fingerprint: "fp_low".to_string(),
            address: 0x14018bcc0,
            checker_digest: "chk_old".to_string(),
            verdict: "not-covered".to_string(),
            seed: 1,
            runs: 80,
            skipped: 920,
            coverage: 1.0,
            missed_total: 0,
            stopped: String::new(),
            seconds: 1.0,
            signature: String::new(),
            detail: Vec::new(),
            missed: Vec::new(),
            statuses: BTreeMap::new(),
            divergence_json: None,
            created_at: 100,
        })
        .unwrap();
    // 2. High-run equivalent row (5000 >= 200) MUST surface in list_stale_reviews.
    db.verdicts()
        .upsert(&VerdictRecord {
            fingerprint: "fp_hi".to_string(),
            address: 0x14018bd00,
            checker_digest: "chk_new".to_string(),
            verdict: "equivalent".to_string(),
            seed: 1,
            runs: 5000,
            skipped: 0,
            coverage: 1.0,
            missed_total: 0,
            stopped: String::new(),
            seconds: 0.5,
            signature: String::new(),
            detail: Vec::new(),
            missed: Vec::new(),
            statuses: BTreeMap::new(),
            divergence_json: None,
            created_at: 200,
        })
        .unwrap();

    let stale = db.verdicts().list_stale_reviews("main").unwrap();
    assert_eq!(stale.len(), 1);
    assert_eq!(stale[0].address, 0x14018bd00);
    assert_eq!(stale[0].runs, 5000);

    let low = db
        .verdicts()
        .list_low_run_reviews("main", MIN_PROMOTABLE_RUNS)
        .unwrap();
    assert_eq!(low.len(), 1);
    assert_eq!(low[0].address, 0x14018bcc0);
    assert_eq!(low[0].runs, 80);

    let v_digests = db.verdicts().latest_checker_digests().unwrap();
    assert_eq!(
        v_digests.get(&0x14018bcc0).map(String::as_str),
        Some("chk_old")
    );
    assert_eq!(
        v_digests.get(&0x14018bd00).map(String::as_str),
        Some("chk_new")
    );

    // 3. Requeue rows and cache_meta round-trip cleanly.
    db.meta()
        .cache_set("last_generator_digest", "gen_v1")
        .unwrap();
    assert_eq!(
        db.meta()
            .cache_get("last_generator_digest")
            .unwrap()
            .as_deref(),
        Some("gen_v1")
    );

    let mut r_chk = make_row(0x14018bcc0, "shared", "LowRunUnit", 800, 1, 1, 0, 0, 120.0);
    r_chk.state = "review".to_string();
    r_chk.requeue_reason = "checker_digest".to_string();
    let mut r_gen = make_row(0x140190000, "core", "GenUnit", 120, 2, 1, 0, 0, 90.0);
    r_gen.state = "parked".to_string();
    r_gen.requeue_reason = "generator_digest".to_string();
    let r_plain = make_row(0x140190100, "core", "GenUnit", 120, 3, 1, 0, 0, 80.0);
    db.work_queue()
        .replace_for_worktree("main", &[r_chk, r_gen, r_plain])
        .unwrap();

    assert_eq!(
        db.work_queue()
            .list_requeued("main", None, None, 10)
            .unwrap()
            .len(),
        2
    );
    let only_chk = db
        .work_queue()
        .list_requeued("main", Some("checker_digest"), None, 10)
        .unwrap();
    assert_eq!(only_chk.len(), 1);
    assert_eq!(only_chk[0].address, 0x14018bcc0);
    let only_core = db
        .work_queue()
        .list_requeued("main", None, Some("core"), 10)
        .unwrap();
    assert_eq!(only_core.len(), 1);
    assert_eq!(only_core[0].address, 0x140190000);
}
