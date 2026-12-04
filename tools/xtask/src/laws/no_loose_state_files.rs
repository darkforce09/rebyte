//! `no-loose-state-files` law: forbids re-introducing `roadmap.md` scraping or ad-hoc
//! `.workstation/*.txt` / `paths.json` / `gemini-quota.json` state outside the legacy fallback reader.

use std::path::Path;

use regex::Regex;
use walkdir::WalkDir;

use super::{Finding, LawOutcome, Severity, Verdict};

const LEGACY_READER: &str = "crates/rebyte_core/src/resources/config/legacy.rs";
const SCHEMA_TABLES: &str = "crates/rebyte_storage/src/core/schema/tables.rs";

fn build_loose_state_regex() -> Regex {
    let pattern = [
        ["roadmap", r"\.md"].concat(),
        ["roadmap", "_claims"].concat(),
        ["parse_roadmap", "_claims"].concat(),
        ["paths", r"\.json"].concat(),
        ["owner", r"\.txt"].concat(),
        ["gemini_api_key", r"\.txt"].concat(),
        ["gemini-quota", r"\.json"].concat(),
    ]
    .join("|");
    Regex::new(&pattern).expect("valid loose-state regex")
}

fn is_test_source(rel: &Path) -> bool {
    rel.file_name().is_some_and(|n| n == "tests.rs")
        || rel
            .components()
            .any(|c| matches!(c.as_os_str().to_str(), Some("tests")))
}

fn has_cfg_test_attr(trimmed: &str) -> bool {
    if !trimmed.contains("cfg") {
        return false;
    }
    let compact: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    compact.contains("#[cfg(test)]")
}

fn strip_line_comment(line: &str) -> &str {
    let mut in_str = false;
    let mut escaped = false;
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            in_str = true;
            i += 1;
        } else if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            return &line[..i];
        } else {
            i += 1;
        }
    }
    line
}

fn is_allowed_schema_drop(rel_posix: &str, code: &str) -> bool {
    if rel_posix != SCHEMA_TABLES {
        return false;
    }
    let drop_stmt = ["DROP TABLE IF EXISTS ", "roadmap", "_claims"].concat();
    code.contains(&drop_stmt)
}

/// Checks every production `.rs` file under `crates/` and `tools/rebyte_report/` for retired
/// markdown scraping or loose workstation config/state filenames.
pub(crate) fn check_no_loose_state_files(root: &Path) -> LawOutcome {
    const LAW: &str = "no-loose-state-files";
    let regex = build_loose_state_regex();
    let mut findings = Vec::new();
    let mut scanned = 0usize;

    for zone in ["crates", "tools/rebyte_report"] {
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
            let path = entry.path();
            let rel = path.strip_prefix(root).unwrap_or(path);
            if is_test_source(rel) {
                continue;
            }
            let rel_posix = rel.to_string_lossy().replace('\\', "/");
            scanned += 1;
            if rel_posix == LEGACY_READER {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(path) else {
                continue;
            };
            let mut brace_depth = 0usize;
            let mut cfg_test_pending = false;
            let mut skip_depth: Option<usize> = None;
            for (idx, raw) in text.lines().enumerate() {
                let code = strip_line_comment(raw);
                let trimmed = code.trim();
                if skip_depth.is_none() && has_cfg_test_attr(trimmed) {
                    cfg_test_pending = true;
                }
                if skip_depth.is_none()
                    && !cfg_test_pending
                    && !trimmed.is_empty()
                    && let Some(m) = regex.find(code)
                    && !is_allowed_schema_drop(&rel_posix, code)
                {
                    findings.push(Finding {
                        law: LAW,
                        severity: Severity::Error,
                        path: Some(path.to_path_buf()),
                        line: Some(idx + 1),
                        message: format!(
                            "retired loose state / roadmap-scraping reference `{}`; use `.rebyte/config/config.json` or the operation log in `rebyte.db`",
                            m.as_str()
                        ),
                    });
                }
                for ch in code.chars() {
                    match ch {
                        '{' => {
                            if cfg_test_pending {
                                skip_depth = Some(brace_depth);
                                cfg_test_pending = false;
                            }
                            brace_depth += 1;
                        }
                        '}' => {
                            brace_depth = brace_depth.saturating_sub(1);
                            if skip_depth == Some(brace_depth) {
                                skip_depth = None;
                            }
                        }
                        ';' if cfg_test_pending && skip_depth.is_none() => {
                            cfg_test_pending = false;
                        }
                        _ => {}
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
            format!(
                "zero loose workstation state or roadmap-scraping references across {scanned} production Rust file(s)"
            )
        } else {
            format!("{} loose-state / roadmap-scraping hit(s)", findings.len())
        },
        findings,
    }
}
