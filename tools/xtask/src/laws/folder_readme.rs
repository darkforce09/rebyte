//! `folder-readme` law: ensures every crate root and qualifying `src/` area folder has a `README.md`.

use std::path::{Path, PathBuf};

use super::crate_discovery::discover_crates;
use super::{Finding, LawOutcome, Severity, Verdict};

fn sorted_child_dirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect();
    dirs.sort();
    dirs
}

fn is_tests_dir(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()) == Some("tests")
}

fn has_non_test_child_dir(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries
        .filter_map(Result::ok)
        .any(|e| e.file_type().is_ok_and(|t| t.is_dir()) && !is_tests_dir(&e.path()))
}

fn require_folder_readme(
    law: &'static str,
    root: &Path,
    folder: &Path,
    checked: &mut usize,
    findings: &mut Vec<Finding>,
) {
    *checked += 1;
    if !folder.join("README.md").is_file() {
        let rel = folder
            .strip_prefix(root)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| folder.display().to_string());
        findings.push(Finding {
            law,
            severity: Severity::Error,
            path: Some(folder.to_path_buf()),
            line: None,
            message: format!(
                "src area folder `{rel}` has subdirectories and is missing a README.md"
            ),
        });
    }
}

/// Checks that every crate root, every depth-1 `src/` subfolder with non-test subdirectories,
/// and every depth-2 ECS subsystem folder under `src/engines/` or `src/systems/` with non-test
/// subdirectories has a `README.md`.
pub(crate) fn check_folder_readme(root: &Path) -> LawOutcome {
    const LAW: &str = "folder-readme";
    let (_, crates) = match discover_crates(root, LAW) {
        Ok(ok) => ok,
        Err(not_run) => return not_run,
    };

    let mut findings = Vec::new();
    let mut checked = 0usize;

    for c in &crates {
        let name = c.manifest.name.as_deref().unwrap_or(&c.rel_dir);
        checked += 1;
        if !c.dir.join("README.md").is_file() {
            findings.push(Finding {
                law: LAW,
                severity: Severity::Error,
                path: Some(c.dir.clone()),
                line: None,
                message: format!("crate `{name}` is missing a README.md"),
            });
        }

        let src_dir = c.dir.join("src");
        for child in sorted_child_dirs(&src_dir) {
            if is_tests_dir(&child) {
                continue;
            }
            if has_non_test_child_dir(&child) {
                require_folder_readme(LAW, root, &child, &mut checked, &mut findings);
            }
            let child_name = child.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if matches!(child_name, "engines" | "systems") {
                for subsys in sorted_child_dirs(&child) {
                    if !is_tests_dir(&subsys) && has_non_test_child_dir(&subsys) {
                        require_folder_readme(LAW, root, &subsys, &mut checked, &mut findings);
                    }
                }
            }
        }
    }

    let verdict = if findings.is_empty() {
        Verdict::Held
    } else {
        Verdict::Failed
    };
    let summary = if findings.is_empty() {
        format!("all {checked} crate root(s) and qualifying src/ folder(s) have a README.md")
    } else {
        format!("{} folder(s) missing README.md", findings.len())
    };
    LawOutcome {
        law: LAW,
        verdict,
        summary,
        findings,
    }
}
