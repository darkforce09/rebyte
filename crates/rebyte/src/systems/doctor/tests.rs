//! Unit tests for `rebyte doctor` mandatory Kuna enforcement, 4-DB checks, and stale review detection.

use std::collections::BTreeMap;

use rebyte_storage::{Database, FunctionRow, FunctionState, UnitDoc, VerdictRecord};

use super::{CheckStatus, format_report_text, run_checks};
use crate::engines::kuna::KUNA_COMMIT;

#[test]
fn doctor_fails_hard_when_kuna_is_missing_and_detects_stale_reviews() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join(".repository_root"), "").unwrap();

    // 1. Fresh checkout with no Kuna or MSVC must fail hard (`ok == false`).
    let report = run_checks(root).expect("doctor runs");
    assert!(!report.ok);
    let kuna_chk = report.checks.iter().find(|c| c.name == "kuna").unwrap();
    assert_eq!(kuna_chk.status, CheckStatus::Fail);
    assert!(
        kuna_chk.detail.contains("rebyte setup"),
        "{}",
        kuna_chk.detail
    );

    // 2. Stage valid Kuna, stub cl.exe, analysis.db, and a stale review row in state/cache DB.
    let bin = rebyte_core::workspace::kuna_bin_for(root);
    let specs_lang = rebyte_core::workspace::kuna_specs_dir_for(root)
        .join("Ghidra")
        .join("Processors")
        .join("x86")
        .join("data")
        .join("languages");
    std::fs::create_dir_all(&specs_lang).unwrap();
    std::fs::write(&bin, b"kuna").unwrap();
    std::fs::write(specs_lang.join("x86-64.sla"), b"sla").unwrap();
    std::fs::write(
        rebyte_core::workspace::kuna_commit_path_for(root),
        format!("{KUNA_COMMIT}\n"),
    )
    .unwrap();

    let cl_dir = crate::engines::msvc::compiler_bin_for(root);
    std::fs::create_dir_all(&cl_dir).unwrap();
    std::fs::write(cl_dir.join("cl.exe"), b"cl").unwrap();

    let state_path = rebyte_core::workspace::state_db_path_for(root);
    let analysis_path = rebyte_core::workspace::analysis_db_path_for(root);
    std::fs::create_dir_all(state_path.parent().unwrap()).unwrap();
    std::fs::write(&analysis_path, b"sqlite-placeholder").unwrap();

    let db = Database::open_rw(&state_path).unwrap();
    db.units()
        .upsert_doc(
            "main",
            &UnitDoc {
                area: "shared".to_string(),
                stem: "Demo".to_string(),
                class_name: "Demo".to_string(),
                rows: vec![
                    FunctionRow {
                        address: 0x140001000,
                        bytes: 64,
                        state: FunctionState::Review,
                        source: "src/shared/Demo.cpp".to_string(),
                        symbol: String::new(),
                        flags: String::new(),
                        waiver: Vec::new(),
                        updated_at: 1,
                    },
                    FunctionRow {
                        address: 0x140001080,
                        bytes: 800,
                        state: FunctionState::Review,
                        source: "src/shared/Demo.cpp".to_string(),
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
    db.verdicts()
        .upsert(&VerdictRecord {
            fingerprint: "fp1".to_string(),
            address: 0x140001000,
            checker_digest: "chk".to_string(),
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
            created_at: 100,
        })
        .unwrap();
    // Low-run `not-covered` at coverage=1.0 (<200 runs) must NOT trigger a stale warning.
    db.verdicts()
        .upsert(&VerdictRecord {
            fingerprint: "fp2".to_string(),
            address: 0x140001080,
            checker_digest: "chk".to_string(),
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
            created_at: 101,
        })
        .unwrap();
    drop(db);

    let report2 = run_checks(root).expect("doctor runs after staging");
    assert!(report2.ok, "{}", format_report_text(&report2));
    assert_eq!(report2.stale_review_count, 1);
    assert_eq!(report2.low_run_review_count, 1);
    assert_eq!(report2.stale_review_units, vec!["Demo".to_string()]);
    let rendered = format_report_text(&report2);
    assert!(rendered.contains("status: healthy"), "{rendered}");
    assert!(rendered.contains("0x140001000"), "{rendered}");
    assert!(rendered.contains("1 low-run review row(s)"), "{rendered}");
}
