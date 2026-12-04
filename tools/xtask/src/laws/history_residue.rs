//! `history-residue` law: detects retired stage and legacy-tool references in live source and docs.

use std::path::{Path, PathBuf};

use regex::Regex;
use walkdir::WalkDir;

use super::{Finding, LawOutcome, Severity, Verdict};

fn build_residue_regex() -> Regex {
    // Built dynamically so this checker file itself carries zero literal residue tokens.
    let pattern = [
        [r"\b", "Stage", r" [0-6]\b"].concat(),
        [r"\b", "Phase", r" R\b"].concat(),
        ["a3cpp", r"\.py\b"].concat(),
        ["a3_decomp", "_rust_tools"].concat(),
        ["tools", "/a3/"].concat(),
        ["rust", "-tool/"].concat(),
        ["ROADMAP", r" [MS][1-8]\b"].concat(),
        ["ROADMAP", r" G1\b"].concat(),
        [r"\bnot_", r"ported\b"].concat(),
    ]
    .join("|");
    Regex::new(&pattern).expect("valid residue regex")
}

fn is_frozen_doc(text: &str) -> bool {
    text.lines()
        .take(15)
        .any(|line| line.contains("**Status:** frozen record"))
}

pub(crate) fn check_history_residue(root: &Path) -> LawOutcome {
    const LAW: &str = "history-residue";
    let regex = build_residue_regex();
    let mut findings = Vec::new();
    let mut targets: Vec<(PathBuf, bool)> = Vec::new();

    for zone in ["crates", "tools"] {
        let dir = root.join(zone);
        if dir.is_dir() {
            for entry in WalkDir::new(&dir)
                .into_iter()
                .filter_map(Result::ok)
                .filter(|e| e.file_type().is_file())
            {
                let ext = entry.path().extension().and_then(|s| s.to_str());
                if matches!(ext, Some("rs") | Some("md")) {
                    targets.push((entry.path().to_path_buf(), false));
                }
            }
        }
    }

    for fixed in [
        root.join("README.md"),
        root.join("AGENTS.md"),
        root.join("engine/README.md"),
    ] {
        if fixed.is_file() {
            targets.push((fixed, false));
        }
    }
    let docs_dir = root.join("documentation");
    if docs_dir.is_dir() {
        for entry in WalkDir::new(&docs_dir)
            .into_iter()
            .filter_map(Result::ok)
            .filter(|e| {
                e.file_type().is_file()
                    && e.path().extension().and_then(|s| s.to_str()) == Some("md")
            })
        {
            targets.push((entry.path().to_path_buf(), true));
        }
    }
    targets.sort();

    for (path, allow_frozen) in targets {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        if allow_frozen && is_frozen_doc(&text) {
            continue;
        }
        for (idx, line) in text.lines().enumerate() {
            if let Some(m) = regex.find(line) {
                findings.push(Finding {
                    law: LAW,
                    severity: Severity::Error,
                    path: Some(path.clone()),
                    line: Some(idx + 1),
                    message: format!("retired migration/history token `{}`", m.as_str()),
                });
            }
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
            "zero retired stage or legacy-tool references found".to_string()
        } else {
            format!("{} retired history residue hit(s)", findings.len())
        },
        findings,
    }
}
