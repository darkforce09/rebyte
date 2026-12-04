//! Unit tests for MSVC 14.43 compiler-insight mining, support/confidence scoring,
//! `cache.compiler_insights` DB round-trips, relevance selection, and bounded prompt formatting.

use std::collections::HashMap;

use rebyte_storage::{CallRecord, CompilerInsightRecord, Database, TraceKind, TraceText};

use super::miner::{DEFAULT_MIN_SUPPORT, mine_from_calls, mine_from_db};
use super::prompt::{format_insights_for_prompt, select_relevant_insights};

fn call_row(
    id: i64,
    logged_at: i64,
    address: u64,
    outcome: &str,
    divergence_kind: Option<&str>,
    accepted: bool,
    diff_summary_json: Option<&str>,
) -> CallRecord {
    CallRecord {
        id: Some(id),
        logged_at,
        worktree: "main".to_string(),
        class: "Unit".to_string(),
        address: Some(address),
        address_text: format!("{address:#x}"),
        level: "L1".to_string(),
        model: "sonnet".to_string(),
        outcome: outcome.to_string(),
        divergence_kind: divergence_kind.map(str::to_string),
        accepted: Some(accepted),
        diff_summary_json: diff_summary_json.map(str::to_string),
        ..CallRecord::default()
    }
}

#[test]
fn mines_recurring_failed_to_accepted_transitions_and_filters_low_support() {
    let calls = vec![
        // Signedness recovery #1 on 0x140001000
        call_row(1, 10, 0x140001000, "differs", Some("return"), false, None),
        call_row(2, 20, 0x140001000, "equivalent", None, true, None),
        // Signedness recovery #2 on 0x140002000
        call_row(3, 30, 0x140002000, "differs", Some("flags"), false, None),
        call_row(4, 40, 0x140002000, "identical", None, true, None),
        // Signedness unrecovered on 0x140003000 -> confidence = 2/3 = 0.667
        call_row(5, 50, 0x140003000, "differs", Some("register"), false, None),
        // Noinline breaks-accepted recovery #1, #2, #3 (100% confidence)
        call_row(6, 60, 0x140004000, "breaks-accepted", None, false, None),
        call_row(7, 70, 0x140004000, "equivalent", None, true, None),
        call_row(8, 80, 0x140005000, "breaks-accepted", None, false, None),
        call_row(9, 90, 0x140005000, "identical", None, true, None),
        call_row(10, 100, 0x140006000, "breaks-accepted", None, false, None),
        call_row(11, 110, 0x140006000, "identical", None, true, None),
        // Struct offset recovery #1 & #2 via diff_summary_json.offset_imm > 0
        call_row(
            12,
            120,
            0x140007000,
            "differs",
            Some("write"),
            false,
            Some(r#"{"offset_imm":2,"target":0,"missing":0,"extra":0}"#),
        ),
        call_row(13, 130, 0x140007000, "equivalent", None, true, None),
        call_row(
            14,
            140,
            0x140008000,
            "differs",
            Some("write"),
            false,
            Some(r#"{"offset_imm":1,"target":0,"missing":0,"extra":0}"#),
        ),
        call_row(15, 150, 0x140008000, "identical", None, true, None),
        // Float /fp:fast recovery #1 & #2 via feedback text
        call_row(16, 160, 0x140009000, "differs", Some("return"), false, None),
        call_row(17, 170, 0x140009000, "equivalent", None, true, None),
        call_row(18, 180, 0x14000a000, "differs", Some("return"), false, None),
        call_row(19, 190, 0x14000a000, "identical", None, true, None),
        // Single-occurrence switch pattern (support=1 -> filtered out when min_support=2)
        call_row(20, 200, 0x14000b000, "not-covered", None, false, None),
        call_row(21, 210, 0x14000b000, "equivalent", None, true, None),
    ];

    let mut feedbacks = HashMap::new();
    feedbacks.insert(
        1,
        "mismatch: orig uses jb (unsigned) vs recomp jl".to_string(),
    );
    feedbacks.insert(3, "unsigned loop counter mismatch (jae vs jge)".to_string());
    feedbacks.insert(16, "xmm0 mulss /fp:fast ordering differs".to_string());
    feedbacks.insert(18, "ucomiss float NaN polarity differs".to_string());

    let mined = mine_from_calls(&calls, &feedbacks, DEFAULT_MIN_SUPPORT, 1_700_000_000);
    let keys: Vec<&str> = mined.iter().map(|r| r.pattern_key.as_str()).collect();
    assert_eq!(
        keys,
        vec![
            "noinline_tail_call",
            "float_fp_fast_order",
            "struct_field_offset",
            "signed_vs_unsigned_cmp",
        ]
    );
    assert!(!keys.contains(&"switch_vs_if_chain"));

    let noinline = &mined[0];
    assert_eq!(noinline.support_count, 3);
    assert!((noinline.confidence - 1.0).abs() < 1e-6);
    assert_eq!(
        noinline.example_addrs,
        vec![0x140004000, 0x140005000, 0x140006000]
    );

    let signed = mined
        .iter()
        .find(|r| r.pattern_key == "signed_vs_unsigned_cmp")
        .unwrap();
    assert_eq!(signed.support_count, 2);
    assert!((signed.confidence - 0.667).abs() < 1e-6);
    assert_eq!(signed.example_addrs, vec![0x140001000, 0x140002000]);
}

#[test]
fn mine_from_db_persists_to_cache_without_touching_oplog() {
    let db = Database::open_in_memory().unwrap();
    let f1 = call_row(0, 10, 0x140010000, "differs", Some("write"), false, None);
    let a1 = call_row(0, 20, 0x140010000, "equivalent", None, true, None);
    let f2 = call_row(0, 30, 0x140020000, "differs", Some("write"), false, None);
    let a2 = call_row(0, 40, 0x140020000, "identical", None, true, None);

    db.calls()
        .insert_with_trace(
            &f1,
            &[TraceText {
                kind: TraceKind::Feedback,
                bytes: b"pointer aliasing hoist reload mismatch".to_vec(),
            }],
        )
        .unwrap();
    db.calls().insert(&a1).unwrap();
    db.calls()
        .insert_with_trace(
            &f2,
            &[TraceText {
                kind: TraceKind::Feedback,
                bytes: b"aliasing load hoisted across store".to_vec(),
            }],
        )
        .unwrap();
    db.calls().insert(&a2).unwrap();

    let stored = mine_from_db(&db, DEFAULT_MIN_SUPPORT, 1_700_000_500).unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].pattern_key, "pointer_aliasing_hoist");
    assert_eq!(stored[0].support_count, 2);
    assert_eq!(stored[0].example_addrs, vec![0x140010000, 0x140020000]);
    assert_eq!(db.compiler_insights().count().unwrap(), 1);
    assert_eq!(db.oplog().op_count().unwrap(), 0);
}

#[test]
fn select_relevant_and_format_insights_respects_symptom_and_char_budget() {
    let mk = |key: &str, support: u64, conf: f64| CompilerInsightRecord {
        id: None,
        pattern_key: key.to_string(),
        divergence_kind: "differs".to_string(),
        msvc_pattern: format!("MSVC symptom for {key}"),
        fix_hint: format!("Apply canonical fix for {key}."),
        support_count: support,
        confidence: conf,
        example_addrs: vec![0x140001000],
        updated_at: 100,
    };
    let pool = vec![
        mk("noinline_tail_call", 10, 0.9),
        mk("float_fp_fast_order", 3, 0.8),
        mk("interlocked_atomic_order", 2, 0.75),
        mk("signed_vs_unsigned_cmp", 5, 0.85),
    ];

    let float_picked = select_relevant_insights(
        &pool,
        "0x140001000: mulss xmm0, xmm1\n0x140001004: ucomiss xmm0, xmm2",
        "return a * b;",
        2,
    );
    assert_eq!(float_picked.len(), 2);
    assert_eq!(float_picked[0].pattern_key, "float_fp_fast_order");

    assert!(format_insights_for_prompt(&[], 500).is_empty());
    assert!(format_insights_for_prompt(&float_picked, 0).is_empty());

    let full = format_insights_for_prompt(&float_picked, 1_200);
    assert!(
        full.contains("## MSVC 14.43 Mined Compiler Insights"),
        "{full}"
    );
    assert!(full.contains("float_fp_fast_order"), "{full}");
    assert!(full.len() <= 1_200);

    let tight = format_insights_for_prompt(&float_picked, 110);
    assert!(tight.len() <= 110, "len={} text={tight}", tight.len());
    assert!(!tight.is_empty());
}
