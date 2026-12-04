//! `doc-links` law: validates repository markdown links, heading anchors, naming, and CLI citations.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use regex::Regex;
use walkdir::WalkDir;

use super::{Finding, LawOutcome, Severity, Verdict};

const VALID_REBYTE_CMDS: &[&str] = &[
    "setup", "doctor", "daemon", "ui", "status", "verify", "objdiff", "diff", "trial", "run",
    "sweep", "claim", "library", "generate", "agent", "waive", "split", "config", "inspect",
    "embed", "jobs", "stop", "pause", "resume", "worktree", "watch", "llm", "logs", "debug",
    "pools", "peer", "relay", "data", "graph", "c2",
];

const VALID_XTASK_CMDS: [&str; 5] = ["check", "code-map", "install-hooks", "package", "help"];
const VALID_XTASK_CHECK_SUBS: [&str; 7] =
    ["fmt", "clippy", "test", "code-map", "laws", "links", "all"];

/// GitHub-compatible Markdown heading slugification.
fn heading_slug(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('#').trim();
    // Strip inline code backticks and simple markdown link wrappers.
    let stripped: String = trimmed.chars().filter(|&c| c != '`').collect();
    let mut slug = String::new();
    for ch in stripped.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if ch == ' ' || ch == '-' {
            slug.push('-');
        } else if ch == '_' {
            slug.push('_');
        }
    }
    slug
}

fn collect_headings(text: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut in_fence = false;
    for raw in text.lines() {
        let trimmed = raw.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if let Some(after) = trimmed.strip_prefix('#') {
            let text_part = after.trim_start_matches('#');
            if text_part.starts_with(' ') || text_part.starts_with('\t') {
                let s = heading_slug(text_part);
                if !s.is_empty() {
                    out.insert(s);
                }
            }
        }
    }
    out
}

fn strip_inline_code(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_code = false;
    for ch in line.chars() {
        if ch == '`' {
            in_code = !in_code;
        } else if !in_code {
            out.push(ch);
        }
    }
    out
}

pub(crate) fn check_doc_links(root: &Path) -> LawOutcome {
    const LAW: &str = "doc-links";
    let mut findings = Vec::new();

    // 1. No non-README markdown files inside crates, tools, data, or top-level engine directories
    //    (third-party vendor licenses such as `LICENSE.md` inside `engine/src/` stay intact).
    for dir_name in ["crates", "tools", "data", "engine"] {
        let dir = root.join(dir_name);
        if !dir.is_dir() {
            continue;
        }
        let walker = if dir_name == "engine" {
            WalkDir::new(&dir).max_depth(1)
        } else {
            WalkDir::new(&dir)
        };
        for entry in walker.into_iter().filter_map(Result::ok).filter(|e| {
            e.file_type().is_file()
                && e.path().extension().and_then(|s| s.to_str()) == Some("md")
                && e.file_name() != "README.md"
        }) {
            findings.push(Finding {
                law: LAW,
                severity: Severity::Error,
                path: Some(entry.path().to_path_buf()),
                line: None,
                message: format!(
                    "non-README markdown is not allowed under `{dir_name}/`; place detailed docs under `/documentation/`"
                ),
            });
        }
    }

    // 2. Collect all governed markdown files.
    let mut docs: Vec<(PathBuf, bool)> = Vec::new();
    for top in ["README.md", "AGENTS.md", "engine/README.md"] {
        let path = root.join(top);
        if path.is_file() {
            docs.push((path, false));
        }
    }
    for zone in ["crates", "tools"] {
        let dir = root.join(zone);
        if dir.is_dir() {
            for entry in WalkDir::new(&dir)
                .into_iter()
                .filter_map(Result::ok)
                .filter(|e| e.file_type().is_file() && e.file_name() == "README.md")
            {
                docs.push((entry.path().to_path_buf(), false));
            }
        }
    }
    let docs_dir = root.join("documentation");
    if docs_dir.is_dir() {
        for entry in WalkDir::new(&docs_dir)
            .sort_by_file_name()
            .into_iter()
            .filter_map(Result::ok)
            .filter(|e| {
                e.file_type().is_file()
                    && e.path().extension().and_then(|s| s.to_str()) == Some("md")
            })
        {
            docs.push((entry.path().to_path_buf(), true));
        }
    } else {
        findings.push(Finding {
            law: LAW,
            severity: Severity::Error,
            path: Some(docs_dir),
            line: None,
            message: "missing `documentation/` directory".to_string(),
        });
    }
    docs.sort();

    let link_re = Regex::new(r"!?\[[^\]]*\]\(([^)\s]+)\)").expect("valid link regex");
    let code_cmd_re = Regex::new(r"`([^`]+)`").expect("valid inline code regex");

    for (path, is_doc_tree) in &docs {
        let Ok(text) = std::fs::read_to_string(path) else {
            findings.push(Finding {
                law: LAW,
                severity: Severity::Error,
                path: Some(path.clone()),
                line: None,
                message: "failed to read markdown file".to_string(),
            });
            continue;
        };

        if *is_doc_tree {
            let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if fname != "README.md" {
                let stem = path.file_stem().and_then(|n| n.to_str()).unwrap_or("");
                if !super::is_snake_case(stem) {
                    findings.push(Finding {
                        law: LAW,
                        severity: Severity::Error,
                        path: Some(path.clone()),
                        line: None,
                        message: format!("documentation filename `{fname}` must use snake_case"),
                    });
                }
            }
            let has_status = text.lines().take(15).any(|line| {
                line.contains("**Status:** live") || line.contains("**Status:** frozen record")
            });
            if !has_status {
                findings.push(Finding {
                    law: LAW,
                    severity: Severity::Error,
                    path: Some(path.clone()),
                    line: Some(1),
                    message: "documentation file must declare `**Status:** live` or `**Status:** frozen record` near the top".to_string(),
                });
            }
        }

        let own_headings = collect_headings(&text);
        let mut in_fence = false;
        for (idx, raw) in text.lines().enumerate() {
            let trimmed = raw.trim_start();
            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                in_fence = !in_fence;
                continue;
            }
            if in_fence {
                continue;
            }
            let line_no = idx + 1;

            // Validate markdown links outside inline code spans.
            let no_inline = strip_inline_code(raw);
            for caps in link_re.captures_iter(&no_inline) {
                let target = &caps[1];
                if target.starts_with("http://")
                    || target.starts_with("https://")
                    || target.starts_with("mailto:")
                    || target.starts_with("file://")
                    || target.starts_with("conversation://")
                {
                    continue;
                }
                if let Some(anchor) = target.strip_prefix('#') {
                    if !own_headings.contains(anchor) {
                        findings.push(Finding {
                            law: LAW,
                            severity: Severity::Error,
                            path: Some(path.clone()),
                            line: Some(line_no),
                            message: format!("broken same-file heading anchor `{target}`"),
                        });
                    }
                    continue;
                }
                if !target.starts_with('/') {
                    findings.push(Finding {
                        law: LAW,
                        severity: Severity::Error,
                        path: Some(path.clone()),
                        line: Some(line_no),
                        message: format!(
                            "internal markdown link `{target}` must be repository-absolute starting with `/`"
                        ),
                    });
                    continue;
                }
                let (rel_part, anchor_opt) = match target.split_once('#') {
                    Some((r, a)) => (r, Some(a)),
                    None => (target, None),
                };
                let rel_trimmed = rel_part.trim_start_matches('/').trim_end_matches('/');
                let resolved = if rel_trimmed.is_empty() {
                    root.to_path_buf()
                } else {
                    root.join(rel_trimmed)
                };
                if !resolved.exists() {
                    findings.push(Finding {
                        law: LAW,
                        severity: Severity::Error,
                        path: Some(path.clone()),
                        line: Some(line_no),
                        message: format!("broken repository link `{target}` (target not found)"),
                    });
                    continue;
                }
                if let Some(anchor) = anchor_opt
                    && resolved.extension().and_then(|s| s.to_str()) == Some("md")
                    && let Ok(target_text) = std::fs::read_to_string(&resolved)
                {
                    let headings = collect_headings(&target_text);
                    if !headings.contains(anchor) {
                        findings.push(Finding {
                            law: LAW,
                            severity: Severity::Error,
                            path: Some(path.clone()),
                            line: Some(line_no),
                            message: format!("missing heading anchor `#{anchor}` in `{rel_part}`"),
                        });
                    }
                }
            }

            // Validate backticked `rebyte <subcommand>` and `cargo xtask <subcommand>` citations.
            for caps in code_cmd_re.captures_iter(raw) {
                let snippet = caps[1].trim();
                let tokens: Vec<&str> = snippet.split_whitespace().collect();
                if tokens.len() >= 2
                    && tokens[0] == "rebyte"
                    && !tokens[1].starts_with('<')
                    && !tokens[1].starts_with('[')
                    && !tokens[1].starts_with('-')
                    && !VALID_REBYTE_CMDS.contains(&tokens[1])
                    && tokens[1] != "help"
                {
                    findings.push(Finding {
                        law: LAW,
                        severity: Severity::Error,
                        path: Some(path.clone()),
                        line: Some(line_no),
                        message: format!(
                            "unknown `rebyte` subcommand `{}` cited in `{snippet}`",
                            tokens[1]
                        ),
                    });
                } else if tokens.len() >= 3
                    && tokens[0] == "cargo"
                    && tokens[1] == "xtask"
                    && !tokens[2].starts_with('<')
                    && !tokens[2].starts_with('[')
                    && !tokens[2].starts_with('-')
                {
                    if !VALID_XTASK_CMDS.contains(&tokens[2]) {
                        findings.push(Finding {
                            law: LAW,
                            severity: Severity::Error,
                            path: Some(path.clone()),
                            line: Some(line_no),
                            message: format!(
                                "unknown `cargo xtask` subcommand `{}` cited in `{snippet}`",
                                tokens[2]
                            ),
                        });
                    } else if tokens[2] == "check"
                        && tokens.len() >= 4
                        && !tokens[3].starts_with('<')
                        && !tokens[3].starts_with('[')
                        && !VALID_XTASK_CHECK_SUBS.contains(&tokens[3])
                    {
                        findings.push(Finding {
                            law: LAW,
                            severity: Severity::Error,
                            path: Some(path.clone()),
                            line: Some(line_no),
                            message: format!(
                                "unknown `cargo xtask check` target `{}` cited in `{snippet}`",
                                tokens[3]
                            ),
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
            format!("{} governed markdown files verified", docs.len())
        } else {
            format!("{} documentation link/standard issue(s)", findings.len())
        },
        findings,
    }
}
