//! Enforces the single-form and branch-vs-leaf module layout rules:
//! 1. A module under a crate's `src/` is either one file (`foo.rs`) or one folder (`foo/mod.rs`),
//!    never both, and every folder under `src/` contains `mod.rs`.
//! 2. A branch folder (any folder with subdirectories) may only contain `mod.rs` (or `lib.rs`,
//!    `main.rs`, `error.rs` at crate root `src/`) plus subdirectories — zero loose `.rs` files.

use std::path::Path;

use walkdir::WalkDir;

use super::crate_discovery::discover_crates;
use super::{Finding, LawOutcome, Severity, Verdict};

fn check_branch_vs_leaf(
    law: &'static str,
    src_dir: &Path,
    dir: &Path,
    findings: &mut Vec<Finding>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut has_subdir = false;
    let mut loose_rs = Vec::new();
    let is_src_root = dir == src_dir;

    for entry in entries.filter_map(Result::ok) {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_dir() {
            has_subdir = true;
        } else if ft.is_file() && entry.path().extension().and_then(|s| s.to_str()) == Some("rs") {
            let name = entry.file_name().to_string_lossy().into_owned();
            let allowed = if is_src_root {
                matches!(name.as_str(), "lib.rs" | "main.rs" | "error.rs")
            } else {
                name == "mod.rs"
            };
            if !allowed {
                loose_rs.push((name, entry.path()));
            }
        }
    }

    if has_subdir && !loose_rs.is_empty() {
        loose_rs.sort_by(|a, b| a.0.cmp(&b.0));
        let allowed_desc = if is_src_root {
            "`lib.rs`, `main.rs`, `error.rs`"
        } else {
            "`mod.rs`"
        };
        for (name, path) in loose_rs {
            findings.push(Finding {
                law,
                severity: Severity::Error,
                path: Some(path),
                line: None,
                message: format!(
                    "loose module file `{name}` sits beside subdirectories in a branch folder (only {allowed_desc} allowed; group loose files into a leaf subfolder)"
                ),
            });
        }
    }
}

/// Checks every workspace crate's `src/` tree against the `module-layout` law:
///
/// 1. No `X.rs` (other than `lib.rs`, `main.rs`, `mod.rs`) may sit beside a sibling folder `X/`.
/// 2. Every folder strictly under `src/` (including any `tests/` subfolder) must contain `mod.rs`.
/// 3. Any branch folder with subdirectories may not contain loose `.rs` files beside them
///    (only `mod.rs` inside subfolders, or `lib.rs`/`main.rs`/`error.rs` at crate root `src/`).
///
/// Crate-level `tests/` folders sit outside `src/` and are not checked.
pub(crate) fn check_module_layout(root: &Path) -> LawOutcome {
    const LAW: &str = "module-layout";
    let (_, crates) = match discover_crates(root, LAW) {
        Ok(ok) => ok,
        Err(not_run) => return not_run,
    };

    let mut findings = Vec::new();
    let mut checked_files = 0usize;
    let mut checked_dirs = 0usize;

    for c in &crates {
        let src_dir = c.dir.join("src");
        if !src_dir.is_dir() {
            continue;
        }
        check_branch_vs_leaf(LAW, &src_dir, &src_dir, &mut findings);
        for entry in WalkDir::new(&src_dir)
            .min_depth(1)
            .sort_by_file_name()
            .into_iter()
            .filter_map(Result::ok)
        {
            let path = entry.path();
            if entry.file_type().is_dir() {
                checked_dirs += 1;
                if !path.join("mod.rs").is_file() {
                    findings.push(Finding {
                        law: LAW,
                        severity: Severity::Error,
                        path: Some(path.to_path_buf()),
                        line: None,
                        message: "module folder under `src/` must contain `mod.rs`".to_string(),
                    });
                }
                check_branch_vs_leaf(LAW, &src_dir, path, &mut findings);
            } else if entry.file_type().is_file()
                && path.extension().and_then(|s| s.to_str()) == Some("rs")
            {
                let file_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if matches!(file_name, "lib.rs" | "main.rs" | "mod.rs") {
                    continue;
                }
                checked_files += 1;
                let sibling_dir = path.with_extension("");
                if sibling_dir.is_dir() {
                    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                    findings.push(Finding {
                        law: LAW,
                        severity: Severity::Error,
                        path: Some(path.to_path_buf()),
                        line: None,
                        message: format!(
                            "module file `{file_name}` sits beside sibling folder `{stem}/`; move it to `{stem}/mod.rs`"
                        ),
                    });
                }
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
            format!(
                "all {checked_files} module file(s) and {checked_dirs} subfolder(s) follow module-layout"
            )
        } else {
            format!("{} module-layout violation(s)", findings.len())
        },
        findings,
    }
}
