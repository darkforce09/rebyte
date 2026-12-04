//! Scans workspace crates for module `//!` purpose lines and non-test Rust symbol declarations.

use std::path::{Component, Path, PathBuf};

use regex::Regex;
use walkdir::WalkDir;

/// Scanned metadata for one workspace crate under `crates/` or `tools/`.
#[derive(Debug, Clone)]
pub(super) struct CrateScan {
    pub(super) rel_dir: String,
    pub(super) name: String,
    pub(super) modules: Vec<ModuleInfo>,
}

/// Scanned metadata for one non-test Rust source file.
#[derive(Debug, Clone)]
pub(super) struct ModuleInfo {
    pub(super) crate_rel_path: String,
    pub(super) purpose: String,
    pub(super) symbols: Vec<SymbolInfo>,
}

/// One captured top-level or `impl`-level Rust declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SymbolInfo {
    pub(super) rel_path: String,
    pub(super) line: usize,
    pub(super) kind: String,
    pub(super) name: String,
    pub(super) visibility: String,
    pub(super) doc: String,
}

/// Complete scan result plus any missing-documentation validation errors.
#[derive(Debug, Clone)]
pub(super) struct ScanReport {
    pub(super) crates: Vec<CrateScan>,
    pub(super) errors: Vec<String>,
}

#[derive(Default)]
struct LexState {
    block_comment_depth: usize,
    in_string: bool,
    raw_string_hashes: Option<usize>,
}

struct Patterns {
    item: Regex,
    impl_hdr: Regex,
    doc_attr: Regex,
}

/// Scans every crate directly under `crates/` and `tools/` and validates doc comments.
pub(super) fn scan_workspace(root: &Path) -> Result<ScanReport, String> {
    let patterns = Patterns {
        item: Regex::new(
            r#"^\s*(?:(pub(?:\([^)]*\))?)\s+)?(?:(?:default|const|async|unsafe)\s+)*(?:extern\s+"[^"]*"\s+)?(fn|struct|enum|trait)\s+([A-Za-z_][A-Za-z0-9_]*)\b"#,
        )
        .expect("valid item regex"),
        impl_hdr: Regex::new(r"^\s*(?:(?:default|unsafe)\s+)*impl(?:\b|<)")
            .expect("valid impl regex"),
        doc_attr: Regex::new(r#"^#\[doc\s*=\s*"((?:[^"\\]|\\.)*)"\]$"#)
            .expect("valid doc attr regex"),
    };

    let crate_dirs = discover_crates(root)?;
    let mut crates = Vec::with_capacity(crate_dirs.len());
    let mut errors = Vec::new();

    for (rel_dir, name, abs_dir) in crate_dirs {
        let files = collect_non_test_rs_files(&abs_dir)?;
        let mut modules = Vec::with_capacity(files.len());
        for (crate_rel_path, abs_path) in files {
            let rel_path = format!("{rel_dir}/{crate_rel_path}");
            let text = std::fs::read_to_string(&abs_path)
                .map_err(|e| format!("reading {}: {e}", abs_path.display()))?;
            let lines: Vec<&str> = text.lines().collect();
            let purpose = extract_purpose_line(&lines).unwrap_or_else(|| {
                errors.push(format!("{rel_path}: missing `//!` purpose line"));
                String::new()
            });
            let symbols = extract_symbols(&rel_path, &lines, &patterns, &mut errors);
            modules.push(ModuleInfo {
                crate_rel_path,
                purpose,
                symbols,
            });
        }
        crates.push(CrateScan {
            rel_dir,
            name,
            modules,
        });
    }

    Ok(ScanReport { crates, errors })
}

fn discover_crates(root: &Path) -> Result<Vec<(String, String, PathBuf)>, String> {
    let mut found = Vec::new();
    for zone in ["crates", "tools"] {
        let zone_dir = root.join(zone);
        if !zone_dir.is_dir() {
            continue;
        }
        for entry in std::fs::read_dir(&zone_dir)
            .map_err(|e| format!("reading {}: {e}", zone_dir.display()))?
        {
            let entry =
                entry.map_err(|e| format!("reading entry in {}: {e}", zone_dir.display()))?;
            let path = entry.path();
            if path.is_dir() && path.join("Cargo.toml").is_file() {
                let name = entry.file_name().to_string_lossy().into_owned();
                found.push((format!("{zone}/{name}"), name, path));
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(found)
}

fn collect_non_test_rs_files(crate_dir: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let mut files = Vec::new();
    let build_rs = crate_dir.join("build.rs");
    if build_rs.is_file() {
        files.push(("build.rs".to_string(), build_rs));
    }

    let src_dir = crate_dir.join("src");
    if src_dir.is_dir() {
        for entry in WalkDir::new(&src_dir)
            .sort_by_file_name()
            .into_iter()
            .filter_map(Result::ok)
            .filter(|e| {
                e.file_type().is_file()
                    && e.path().extension().and_then(|s| s.to_str()) == Some("rs")
            })
        {
            let path = entry.path();
            let rel = path
                .strip_prefix(crate_dir)
                .map_err(|e| format!("strip prefix {}: {e}", path.display()))?;
            if is_test_path(rel) {
                continue;
            }
            files.push((rel.to_string_lossy().replace('\\', "/"), path.to_path_buf()));
        }
    }

    files.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(files)
}

fn is_test_path(rel: &Path) -> bool {
    rel.file_name().and_then(|n| n.to_str()) == Some("tests.rs")
        || rel
            .components()
            .any(|c| matches!(c, Component::Normal(seg) if seg == "tests"))
}

fn extract_purpose_line(lines: &[&str]) -> Option<String> {
    let mut inner_attr_depth: usize = 0;
    for raw in lines {
        if inner_attr_depth > 0 {
            let (open, close) = count_brackets(raw);
            inner_attr_depth = inner_attr_depth.saturating_add(open).saturating_sub(close);
            continue;
        }
        let trimmed = raw.trim_start();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("#![") {
            let (open, close) = count_brackets(trimmed);
            inner_attr_depth = open.saturating_sub(close);
            continue;
        }
        return trimmed
            .strip_prefix("//!")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
    }
    None
}

fn extract_symbols(
    rel_path: &str,
    lines: &[&str],
    patterns: &Patterns,
    errors: &mut Vec<String>,
) -> Vec<SymbolInfo> {
    let mut symbols = Vec::new();
    let mut lex = LexState::default();
    let mut brace_depth: usize = 0;
    let mut in_impl_block = false;
    let mut pending_impl = false;
    let mut cfg_test_pending = false;
    let mut skip_depth: Option<usize> = None;

    for (idx, raw) in lines.iter().enumerate() {
        let stripped = strip_comments_and_literals(raw, &mut lex);
        let trimmed = stripped.trim();

        if skip_depth.is_none() && has_cfg_test_attr(trimmed) {
            cfg_test_pending = true;
        }

        let in_capture_scope = skip_depth.is_none()
            && !cfg_test_pending
            && (brace_depth == 0 || (brace_depth == 1 && in_impl_block));

        if in_capture_scope && let Some(caps) = patterns.item.captures(&stripped) {
            let visibility = caps
                .get(1)
                .map_or_else(|| "private".to_string(), |m| m.as_str().to_string());
            let kind = caps[2].to_string();
            let name = caps[3].to_string();
            let line_no = idx + 1;
            let doc = extract_doc_line(lines, idx, &patterns.doc_attr);
            if visibility == "pub" && doc.is_empty() {
                errors.push(format!(
                    "{rel_path}:{line_no}: missing `///` doc comment on `pub {kind} {name}`"
                ));
            }
            symbols.push(SymbolInfo {
                rel_path: rel_path.to_string(),
                line: line_no,
                kind,
                name,
                visibility,
                doc,
            });
        }

        if brace_depth == 0 && skip_depth.is_none() {
            if patterns.impl_hdr.is_match(&stripped) {
                pending_impl = true;
            } else if starts_non_impl_item(trimmed) {
                pending_impl = false;
            }
        }

        for ch in stripped.chars() {
            match ch {
                '{' => {
                    if cfg_test_pending {
                        skip_depth = Some(brace_depth);
                        cfg_test_pending = false;
                        pending_impl = false;
                    } else if brace_depth == 0 && pending_impl && skip_depth.is_none() {
                        in_impl_block = true;
                        pending_impl = false;
                    }
                    brace_depth += 1;
                }
                '}' => {
                    brace_depth = brace_depth.saturating_sub(1);
                    if skip_depth == Some(brace_depth) {
                        skip_depth = None;
                    }
                    if brace_depth == 0 {
                        in_impl_block = false;
                    }
                }
                ';' => {
                    if cfg_test_pending && skip_depth.is_none() {
                        cfg_test_pending = false;
                    }
                    if brace_depth == 0 {
                        pending_impl = false;
                    }
                }
                _ => {}
            }
        }
    }

    symbols
}

fn has_cfg_test_attr(stripped_trimmed: &str) -> bool {
    if !stripped_trimmed.contains("cfg") {
        return false;
    }
    let compact: String = stripped_trimmed
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    compact.contains("#[cfg(test)]")
}

fn starts_non_impl_item(trimmed: &str) -> bool {
    const PREFIXES: [&str; 12] = [
        "pub ",
        "pub(",
        "fn ",
        "struct ",
        "enum ",
        "trait ",
        "mod ",
        "use ",
        "const ",
        "static ",
        "type ",
        "macro_rules!",
    ];
    PREFIXES.iter().any(|p| trimmed.starts_with(p))
}

fn extract_doc_line(lines: &[&str], item_idx: usize, doc_attr_re: &Regex) -> String {
    let mut doc_lines = Vec::new();
    let mut attr_bracket_depth: usize = 0;
    let mut idx = item_idx;

    while idx > 0 {
        idx -= 1;
        let trimmed = lines[idx].trim();
        if attr_bracket_depth > 0 {
            let (open, close) = count_brackets(trimmed);
            attr_bracket_depth = attr_bracket_depth
                .saturating_add(close)
                .saturating_sub(open);
            continue;
        }
        if trimmed.is_empty() {
            break;
        }
        if let Some(rest) = trimmed.strip_prefix("///")
            && !rest.starts_with('/')
        {
            doc_lines.push(rest.trim().to_string());
            continue;
        }
        if trimmed.starts_with("#[") {
            if let Some(caps) = doc_attr_re.captures(trimmed) {
                doc_lines.push(unescape_doc_string(&caps[1]).trim().to_string());
            }
            continue;
        }
        let stripped = strip_comments_and_literals(trimmed, &mut LexState::default());
        let code_part = stripped.trim_end();
        if code_part.ends_with(']') {
            let (open, close) = count_brackets_in_stripped(code_part);
            if close > open {
                attr_bracket_depth = close - open;
                continue;
            }
        }
        break;
    }

    doc_lines
        .into_iter()
        .rev()
        .find(|line| !line.is_empty())
        .unwrap_or_default()
}

fn unescape_doc_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\'
            && let Some(next) = chars.next()
        {
            out.push(if matches!(next, 'n' | 't') { ' ' } else { next });
        } else {
            out.push(ch);
        }
    }
    out
}

fn count_brackets(line: &str) -> (usize, usize) {
    count_brackets_in_stripped(&strip_comments_and_literals(line, &mut LexState::default()))
}

fn count_brackets_in_stripped(stripped: &str) -> (usize, usize) {
    (
        stripped.bytes().filter(|&b| b == b'[').count(),
        stripped.bytes().filter(|&b| b == b']').count(),
    )
}

fn match_raw_string_start(chars: &[char], idx: usize) -> Option<(usize, usize)> {
    if idx > 0 && (chars[idx - 1].is_ascii_alphanumeric() || chars[idx - 1] == '_') {
        return None;
    }
    let r_pos = if chars[idx] == 'r' {
        idx
    } else if matches!(chars[idx], 'b' | 'c') && chars.get(idx + 1) == Some(&'r') {
        idx + 1
    } else {
        return None;
    };
    let mut pos = r_pos + 1;
    while chars.get(pos) == Some(&'#') {
        pos += 1;
    }
    let hashes = pos - (r_pos + 1);
    (chars.get(pos) == Some(&'"')).then_some((pos + 1, hashes))
}

fn match_char_literal_end(chars: &[char], idx: usize) -> Option<usize> {
    if chars.get(idx + 1) == Some(&'\\') {
        let mut pos = idx + 3;
        while pos < chars.len() && chars[pos] != '\'' && pos - idx <= 12 {
            pos += 1;
        }
        (chars.get(pos) == Some(&'\'')).then_some(pos + 1)
    } else if chars.get(idx + 1).is_some_and(|&c| c != '\'') && chars.get(idx + 2) == Some(&'\'') {
        Some(idx + 3)
    } else {
        None
    }
}

fn strip_comments_and_literals(line: &str, state: &mut LexState) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::with_capacity(line.len());
    let mut i = 0usize;

    while i < chars.len() {
        if state.block_comment_depth > 0 {
            if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                state.block_comment_depth += 1;
                i += 2;
            } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                state.block_comment_depth -= 1;
                out.push(' ');
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if let Some(hashes) = state.raw_string_hashes {
            if chars[i] == '"'
                && i + hashes < chars.len()
                && chars[i + 1..=i + hashes].iter().all(|&c| c == '#')
            {
                state.raw_string_hashes = None;
                i += 1 + hashes;
            } else {
                i += 1;
            }
            continue;
        }
        if state.in_string {
            if chars[i] == '\\' {
                i += 2;
            } else {
                state.in_string = chars[i] != '"';
                i += 1;
            }
            continue;
        }
        match (chars[i], chars.get(i + 1)) {
            ('/', Some('/')) => break,
            ('/', Some('*')) => {
                state.block_comment_depth += 1;
                i += 2;
            }
            ('"', _) => {
                state.in_string = true;
                out.push_str("\"\"");
                i += 1;
            }
            (ch, _) => {
                if let Some((next_idx, hashes)) = match_raw_string_start(&chars, i) {
                    state.raw_string_hashes = Some(hashes);
                    out.push_str("\"\"");
                    i = next_idx;
                } else if ch == '\''
                    && let Some(next_idx) = match_char_literal_end(&chars, i)
                {
                    out.push_str("''");
                    i = next_idx;
                } else {
                    out.push(ch);
                    i += 1;
                }
            }
        }
    }

    out
}
