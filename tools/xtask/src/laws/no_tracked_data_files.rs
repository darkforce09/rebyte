//! `no-tracked-data-files` law: no tracked `*.json`, `*.jsonl` or `*.tsv` file anywhere. Project
//! data lives in the operation log inside `rebyte.db`, and machine settings in `.rebyte/`;
//! a data file in git invites hand edits and copies of the pattern.

use std::path::Path;
use std::process::Command;

use super::{Finding, LawOutcome, Severity, Verdict};

const LAW: &str = "no-tracked-data-files";
const DATA_EXTENSIONS: [&str; 3] = ["json", "jsonl", "tsv"];

pub(crate) fn check_no_tracked_data_files(root: &Path) -> LawOutcome {
    let out = match Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(root)
        .output()
    {
        Ok(out) if out.status.success() => out,
        Ok(_) | Err(_) => {
            return LawOutcome {
                law: LAW,
                verdict: Verdict::NotRun,
                summary: "`git ls-files` failed".to_string(),
                findings: Vec::new(),
            };
        }
    };
    let tracked = String::from_utf8_lossy(&out.stdout);
    let findings = data_files(tracked.split('\0'))
        .map(|rel| Finding {
            law: LAW,
            severity: Severity::Error,
            path: Some(root.join(rel)),
            line: None,
            message: "tracked data file; keep project data in the operation log (`rebyte`) and machine settings in `.rebyte/`".to_string(),
        })
        .collect::<Vec<_>>();
    let verdict = if findings.is_empty() {
        Verdict::Held
    } else {
        Verdict::Failed
    };
    LawOutcome {
        law: LAW,
        verdict,
        summary: format!("{} tracked data file(s)", findings.len()),
        findings,
    }
}

/// Paths among `tracked` whose extension is a data format.
fn data_files<'a>(tracked: impl Iterator<Item = &'a str>) -> impl Iterator<Item = &'a str> {
    tracked.filter(|rel| {
        Path::new(rel)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| DATA_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
    })
}
