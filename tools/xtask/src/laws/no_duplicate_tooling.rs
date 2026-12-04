//! `no-duplicate-tooling` law: keeps helper scripts under `scripts/` and out of Rust crates and tools.

use std::path::Path;

use walkdir::WalkDir;

use super::{Finding, LawOutcome, Severity, Verdict};

pub(crate) fn check_no_duplicate_tooling(root: &Path) -> LawOutcome {
    const LAW: &str = "no-duplicate-tooling";
    let mut findings = Vec::new();
    let walker = WalkDir::new(root).into_iter().filter_entry(|e| {
        if e.depth() == 0 {
            return true;
        }
        let name = e.file_name().to_str().unwrap_or("");
        !matches!(
            name,
            ".git" | "target" | ".rebyte" | ".workstation" | ".worktrees" | "engine" | "data"
        )
    });

    for entry in walker
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
    {
        let path = entry.path();
        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
        if !matches!(ext, "py" | "sh") {
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .expect("under root")
            .to_string_lossy()
            .replace('\\', "/");
        if rel.starts_with("crates/") || rel.starts_with("tools/") {
            findings.push(Finding {
                law: LAW,
                severity: Severity::Error,
                path: Some(path.to_path_buf()),
                line: None,
                message: "script files (.py/.sh) are forbidden inside `crates/` and `tools/`"
                    .to_string(),
            });
        } else if !rel.starts_with("scripts/") {
            findings.push(Finding {
                law: LAW,
                severity: Severity::Error,
                path: Some(path.to_path_buf()),
                line: None,
                message: "non-overlapping helper scripts belong under `scripts/`, outside Rust/root trees".to_string(),
            });
        }
    }

    let verdict = if findings.is_empty() {
        Verdict::Held
    } else {
        Verdict::Failed
    };
    LawOutcome {
        law: LAW,
        verdict,
        summary: if findings.is_empty() {
            "no duplicate or misplaced script tooling found".to_string()
        } else {
            format!("{} misplaced script(s) found", findings.len())
        },
        findings,
    }
}
