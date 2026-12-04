//! Unit tests for waiver ledger round-trips, signature validation, and UTC date formatting.

use super::*;
use crate::systems::verify::emulation_check;
use std::collections::HashMap;

fn sample_report(verdict: &str, missed: &[&str], missed_total: usize) -> emulation_check::Report {
    emulation_check::Report {
        verdict: verdict.to_string(),
        seed: 0,
        detail: Vec::new(),
        runs: 4200,
        skipped: 800,
        coverage: 0.987,
        missed: missed.iter().map(|s| (*s).to_string()).collect(),
        missed_total,
        statuses: HashMap::new(),
        stopped: "all runs done".to_string(),
        seconds: 0.5,
        signature: String::new(),
        cached: false,
        divergence: None,
    }
}

#[test]
fn ledger_round_trip_sorts_and_sanitizes() {
    let dir = tempfile::tempdir().expect("tempdir");
    crate::runtime::test_support::start_log(dir.path());
    let entries = vec![
        WaiverEntry {
            address: 0x1413ac8e0,
            unit: "ai-brain/SuppressCache".to_string(),
            instructions: vec![0x1413aca6b, 0x1413aca67, 0x1413aca67],
            signer: "Sam".to_string(),
            date: "2026-11-21".to_string(),
            reason: "dead\tbranch\ninlined".to_string(),
        },
        WaiverEntry {
            address: 0x140001000,
            unit: "debug/Foo".to_string(),
            instructions: vec![0x140001010],
            signer: "Sam".to_string(),
            date: "2026-11-20".to_string(),
            reason: "unreachable tail ret".to_string(),
        },
    ];
    save_ledger(dir.path(), &entries).expect("save");
    let loaded = load_ledger(dir.path()).expect("load");
    assert_eq!(loaded.len(), 2);
    assert_eq!(loaded[0].address, 0x140001000);
    assert_eq!(loaded[1].address, 0x1413ac8e0);
    assert_eq!(loaded[1].instructions, vec![0x1413aca67, 0x1413aca6b]);
    assert_eq!(loaded[1].reason, "dead branch inlined");
}

#[test]
fn check_signed_waiver_enforces_signature_bounds_and_completeness() {
    let dir = tempfile::tempdir().expect("tempdir");
    crate::runtime::test_support::start_log(dir.path());
    let rep = sample_report("not-covered", &["0x1413aca67", "0x1413aca6b"], 2);

    // Without ledger entry -> Unsigned (never promotes to equivalent).
    assert_eq!(
        check_signed_waiver(
            dir.path(),
            "ai-brain/SuppressCache",
            0x1413ac8e0,
            712,
            &[0x1413aca67, 0x1413aca6b],
            &rep,
        )
        .expect("check"),
        WaiverCheck::Unsigned
    );

    // Write signed entry -> Signed.
    save_ledger(
        dir.path(),
        &[WaiverEntry {
            address: 0x1413ac8e0,
            unit: "ai-brain/SuppressCache".to_string(),
            instructions: vec![0x1413aca67, 0x1413aca6b],
            signer: "Sam".to_string(),
            date: "2026-11-21".to_string(),
            reason: "unreachable Falloff branch".to_string(),
        }],
    )
    .expect("save");

    assert_eq!(
        check_signed_waiver(
            dir.path(),
            "ai-brain/SuppressCache",
            0x1413ac8e0,
            712,
            &[0x1413aca67, 0x1413aca6b],
            &rep,
        )
        .expect("check"),
        WaiverCheck::Signed {
            signer: "Sam".to_string(),
            count: 2
        }
    );

    // Truncated missed list (`missed_total > missed.len()`) -> rejected (`None`).
    let truncated = sample_report("not-covered", &["0x1413aca67", "0x1413aca6b"], 65);
    assert_eq!(
        check_signed_waiver(
            dir.path(),
            "ai-brain/SuppressCache",
            0x1413ac8e0,
            712,
            &[0x1413aca67, 0x1413aca6b],
            &truncated,
        )
        .expect("check"),
        WaiverCheck::None
    );

    // Out-of-bounds address -> rejected (`None`).
    let oob = sample_report("not-covered", &["0x1413ad999"], 1);
    assert_eq!(
        check_signed_waiver(
            dir.path(),
            "ai-brain/SuppressCache",
            0x1413ac8e0,
            712,
            &[0x1413ad999],
            &oob,
        )
        .expect("check"),
        WaiverCheck::None
    );
}

#[test]
fn utc_today_formats_iso_date() {
    let today = utc_today();
    assert_eq!(today.len(), 10, "{today}");
    assert_eq!(&today[4..5], "-");
    assert_eq!(&today[7..8], "-");
}

#[test]
fn check_signed_waiver_with_entries_rejects_unparseable_missed_addresses() {
    let entries = vec![WaiverEntry {
        address: 0x1413ac8e0,
        unit: "ai-brain/SuppressCache".to_string(),
        instructions: vec![0x1413aca67, 0x1413aca6b],
        signer: "Sam".to_string(),
        date: "2026-11-21".to_string(),
        reason: "unreachable branch".to_string(),
    }];
    let valid_rep = sample_report("not-covered", &["0x1413aca67", "0x1413aca6b"], 2);
    assert_eq!(
        check_signed_waiver_with_entries(
            "ai-brain/SuppressCache",
            0x1413ac8e0,
            712,
            &[0x1413aca67, 0x1413aca6b],
            &valid_rep,
            &entries,
        ),
        WaiverCheck::Signed {
            signer: "Sam".to_string(),
            count: 2,
        }
    );

    let corrupt_rep = sample_report("not-covered", &["0x1413aca67", "not-a-hex"], 2);
    assert_eq!(
        check_signed_waiver_with_entries(
            "ai-brain/SuppressCache",
            0x1413ac8e0,
            712,
            &[0x1413aca67, 0x1413aca6b],
            &corrupt_rep,
            &entries,
        ),
        WaiverCheck::None
    );
}
