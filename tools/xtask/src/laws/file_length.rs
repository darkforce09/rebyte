//! `file-length` law: enforces line limits on Rust source files (500 prod / 1000 test).

use std::path::Path;

use walkdir::WalkDir;

use super::{Finding, LawOutcome, Severity, Verdict};

const PROD_LIMIT: usize = 500;
const TEST_LIMIT: usize = 1_000;

fn is_test_source(path: &Path) -> bool {
    if path.file_name().is_some_and(|n| n == "tests.rs") {
        return true;
    }
    path.components()
        .any(|c| matches!(c.as_os_str().to_str(), Some("tests")))
}

/// Checks every `.rs` file under `crates/` and `tools/` against the production and test limits.
pub(crate) fn check_file_length(root: &Path) -> LawOutcome {
    const LAW: &str = "file-length";
    let mut findings = Vec::new();
    let crates_dir = root.join("crates");
    if !crates_dir.is_dir() {
        return LawOutcome {
            law: LAW,
            verdict: Verdict::NotRun,
            summary: format!("missing crates directory: {}", crates_dir.display()),
            findings: vec![Finding {
                law: LAW,
                severity: Severity::Error,
                path: Some(crates_dir),
                line: None,
                message: "missing crates directory".to_string(),
            }],
        };
    }

    let mut total = 0usize;
    for zone in ["crates", "tools"] {
        let dir = root.join(zone);
        if !dir.is_dir() {
            continue;
        }
        for entry in WalkDir::new(&dir)
            .sort_by_file_name()
            .into_iter()
            .filter_map(Result::ok)
            .filter(|e| {
                e.file_type().is_file()
                    && e.path().extension().and_then(|s| s.to_str()) == Some("rs")
            })
        {
            let Ok(text) = std::fs::read_to_string(entry.path()) else {
                continue;
            };
            total += 1;
            let rel = entry.path().strip_prefix(root).unwrap_or(entry.path());
            let is_test = is_test_source(rel);
            let limit = if is_test { TEST_LIMIT } else { PROD_LIMIT };
            let count = text.lines().count();
            if count > limit {
                let kind = if is_test { "test" } else { "production" };
                findings.push(Finding {
                    law: LAW,
                    severity: Severity::Error,
                    path: Some(entry.path().to_path_buf()),
                    line: None,
                    message: format!("{count} lines exceeds {limit}-line {kind} file limit"),
                });
            }
        }
    }

    let verdict = if findings.is_empty() {
        Verdict::Held
    } else {
        Verdict::Failed
    };
    let summary = if findings.is_empty() {
        format!(
            "all {total} Rust file(s) within line limits ({PROD_LIMIT} prod / {TEST_LIMIT} test)"
        )
    } else {
        format!(
            "{} Rust file(s) exceed line limits ({PROD_LIMIT} prod / {TEST_LIMIT} test)",
            findings.len()
        )
    };
    LawOutcome {
        law: LAW,
        verdict,
        summary,
        findings,
    }
}
