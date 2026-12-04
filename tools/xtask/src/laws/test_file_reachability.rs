//! `test-file-reachability` law: verifies every unit and integration test file is wired into its crate.

use std::path::Path;

use walkdir::WalkDir;

use super::crate_discovery::discover_crates;
use super::{Finding, LawOutcome, Severity, Verdict};

fn contains_mod_decl(text: &str, ident: &str) -> bool {
    let needle_mod = format!("mod {ident};");
    for raw in text.lines() {
        let code = raw.split("//").next().unwrap_or("").trim();
        if code.contains(&needle_mod) {
            return true;
        }
    }
    false
}

fn parent_has_mod_decl(src_dir: &Path, parent_dir: &Path, ident: &str) -> bool {
    let mut candidates = Vec::new();
    if parent_dir == src_dir {
        candidates.push(src_dir.join("lib.rs"));
        candidates.push(src_dir.join("main.rs"));
    } else {
        candidates.push(parent_dir.join("mod.rs"));
    }
    candidates.iter().any(|cand| {
        std::fs::read_to_string(cand)
            .map(|t| contains_mod_decl(&t, ident))
            .unwrap_or(false)
    })
}

fn is_inside_src_tests_dir(src_dir: &Path, path: &Path) -> bool {
    path.strip_prefix(src_dir)
        .ok()
        .into_iter()
        .flat_map(|rel| rel.parent().into_iter().flat_map(|p| p.components()))
        .any(|c| c.as_os_str() == "tests")
}

pub(crate) fn check_test_file_reachability(root: &Path) -> LawOutcome {
    const LAW: &str = "test-file-reachability";
    let (_, crates) = match discover_crates(root, LAW) {
        Ok(ok) => ok,
        Err(not_run) => return not_run,
    };
    let mut findings = Vec::new();
    let mut checked = 0usize;

    for c in &crates {
        let src_dir = c.dir.join("src");
        if src_dir.is_dir() {
            for entry in WalkDir::new(&src_dir)
                .sort_by_file_name()
                .into_iter()
                .filter_map(Result::ok)
                .filter(|e| {
                    e.file_type().is_file() && e.path().extension().is_some_and(|ext| ext == "rs")
                })
            {
                let test_path = entry.path();
                let file_name = test_path.file_name().and_then(|s| s.to_str()).unwrap_or("");
                let parent_dir = test_path.parent().expect("test file parent");

                if file_name == "tests.rs" {
                    checked += 1;
                    if !parent_has_mod_decl(&src_dir, parent_dir, "tests") {
                        findings.push(Finding {
                            law: LAW,
                            severity: Severity::Error,
                            path: Some(test_path.to_path_buf()),
                            line: None,
                            message: "unit test file `tests.rs` is not declared with `mod tests;` in its parent module".to_string(),
                        });
                    }
                    continue;
                }

                if !is_inside_src_tests_dir(&src_dir, test_path) {
                    continue;
                }

                checked += 1;
                if file_name == "mod.rs" {
                    let dir_name = parent_dir
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("");
                    if let Some(grandparent) = parent_dir.parent()
                        && !parent_has_mod_decl(&src_dir, grandparent, dir_name)
                    {
                        findings.push(Finding {
                            law: LAW,
                            severity: Severity::Error,
                            path: Some(test_path.to_path_buf()),
                            line: None,
                            message: format!(
                                "mirrored test module `{dir_name}/mod.rs` is not declared with `mod {dir_name};` in its parent module"
                            ),
                        });
                    }
                } else {
                    let stem = test_path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                    if !parent_has_mod_decl(&src_dir, parent_dir, stem) {
                        findings.push(Finding {
                            law: LAW,
                            severity: Severity::Error,
                            path: Some(test_path.to_path_buf()),
                            line: None,
                            message: format!(
                                "test submodule `{file_name}` inside `tests/` is not declared with `mod {stem};` in `{}`",
                                parent_dir.join("mod.rs").file_name().and_then(|s| s.to_str()).unwrap_or("mod.rs")
                            ),
                        });
                    }
                }
            }
        }

        let tests_dir = c.dir.join("tests");
        if tests_dir.is_dir() {
            let mut root_tests = Vec::new();
            let mut nested_tests = Vec::new();
            for entry in WalkDir::new(&tests_dir)
                .into_iter()
                .filter_map(Result::ok)
                .filter(|e| {
                    e.file_type().is_file() && e.path().extension().is_some_and(|ext| ext == "rs")
                })
            {
                checked += 1;
                if entry.depth() == 1 {
                    root_tests.push(entry.path().to_path_buf());
                } else {
                    nested_tests.push(entry.path().to_path_buf());
                }
            }
            if !nested_tests.is_empty() {
                let root_contents: Vec<String> = root_tests
                    .iter()
                    .filter_map(|p| std::fs::read_to_string(p).ok())
                    .collect();
                for nested in nested_tests {
                    let stem = nested.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                    let parent_mod = nested
                        .parent()
                        .and_then(|p| p.file_name())
                        .and_then(|s| s.to_str())
                        .unwrap_or("");
                    let reached = root_contents.iter().any(|body| {
                        contains_mod_decl(body, stem) || contains_mod_decl(body, parent_mod)
                    });
                    if !reached {
                        findings.push(Finding {
                            law: LAW,
                            severity: Severity::Error,
                            path: Some(nested),
                            line: None,
                            message: "nested file under `tests/` is not referenced by a top-level integration test target".to_string(),
                        });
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
    LawOutcome {
        law: LAW,
        verdict,
        summary: if findings.is_empty() {
            format!("all {checked} test files are wired into crate targets")
        } else {
            format!("{} unreachable test file(s)", findings.len())
        },
        findings,
    }
}
