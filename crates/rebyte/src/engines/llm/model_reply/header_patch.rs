//! Parses and applies `<<<<<<< SEARCH` / `=======` / `>>>>>>> REPLACE` header patches.

/// Applies one or more `<<<<<<< SEARCH` / `=======` / `>>>>>>> REPLACE` hunks to
/// `current_header`. Every hunk must match uniquely (exact substring first, then
/// whitespace-trimmed line sequence fallback, then single-statement fallback).
pub fn apply_header_patch(current_header: &str, patch: &str) -> Result<String, String> {
    let norm_header = current_header.replace("\r\n", "\n").replace('\r', "\n");
    let norm_patch = patch.replace("\r\n", "\n").replace('\r', "\n");
    let had_trailing_nl = norm_header.ends_with('\n');

    let hunks = parse_search_replace_hunks(&norm_patch)?;
    let mut working = norm_header;
    for (idx, (search, replace)) in hunks.iter().enumerate() {
        let hunk_no = idx + 1;
        working = apply_one_search_replace(&working, search, replace)
            .map_err(|reason| format!("`// HEADER_PATCH` hunk #{hunk_no} failed: {reason}"))?;
    }
    if had_trailing_nl && !working.ends_with('\n') && !working.is_empty() {
        working.push('\n');
    }
    Ok(working)
}

/// Applies `patch` against `raw_header` first; if that fails and the prompt showed a
/// compacted `VTABLE_PAD_*` header view (`compacted_header`), retries against that view.
pub fn apply_header_patch_with_fallback(
    raw_header: &str,
    compacted_header: Option<&str>,
    patch: &str,
) -> Result<String, String> {
    match apply_header_patch(raw_header, patch) {
        Ok(patched) => Ok(patched),
        Err(first_err) => {
            if let Some(compacted) = compacted_header
                && compacted.trim() != raw_header.trim()
                && let Ok(patched) = apply_header_patch(compacted, patch)
            {
                return Ok(patched);
            }
            Err(first_err)
        }
    }
}

fn parse_search_replace_hunks(patch: &str) -> Result<Vec<(String, String)>, String> {
    enum State {
        Outside,
        Search,
        Replace,
    }
    let mut state = State::Outside;
    let mut search_lines: Vec<&str> = Vec::new();
    let mut replace_lines: Vec<&str> = Vec::new();
    let mut hunks = Vec::new();

    for line in patch.lines() {
        let trimmed = line.trim();
        match state {
            State::Outside => {
                if trimmed.starts_with("<<<<<<<") {
                    search_lines.clear();
                    replace_lines.clear();
                    state = State::Search;
                }
            }
            State::Search => {
                if trimmed.len() >= 7 && trimmed.bytes().all(|b| b == b'=') {
                    state = State::Replace;
                } else {
                    search_lines.push(line);
                }
            }
            State::Replace => {
                if trimmed.starts_with(">>>>>>>") {
                    if search_lines.is_empty() {
                        return Err("`// HEADER_PATCH` contains an empty SEARCH block".to_string());
                    }
                    hunks.push((search_lines.join("\n"), replace_lines.join("\n")));
                    state = State::Outside;
                } else {
                    replace_lines.push(line);
                }
            }
        }
    }
    if !matches!(state, State::Outside) {
        return Err(
            "`// HEADER_PATCH` has an unclosed `<<<<<<< SEARCH` / `=======` / `>>>>>>> REPLACE` hunk"
                .to_string(),
        );
    }
    if hunks.is_empty() {
        return Err(
            "`// HEADER_PATCH` had no `<<<<<<< SEARCH` / `=======` / `>>>>>>> REPLACE` hunks"
                .to_string(),
        );
    }
    Ok(hunks)
}

fn apply_one_search_replace(text: &str, search: &str, replace: &str) -> Result<String, String> {
    let matches: Vec<(usize, &str)> = text.match_indices(search).collect();
    if matches.len() == 1 {
        let (start, _) = matches[0];
        let mut end = start + search.len();
        if replace.is_empty() && text.as_bytes().get(end) == Some(&b'\n') {
            end += 1;
        }
        let mut out = String::with_capacity(text.len() + replace.len());
        out.push_str(&text[..start]);
        out.push_str(replace);
        out.push_str(&text[end..]);
        return Ok(out);
    }
    if matches.len() > 1 {
        return Err(format!(
            "SEARCH block matched {} locations (ambiguous); include 1–2 unique surrounding lines",
            matches.len()
        ));
    }

    // Fallback: unique whitespace-trimmed line sequence match.
    let had_trailing_nl = text.ends_with('\n');
    let text_body = text.strip_suffix('\n').unwrap_or(text);
    let t_lines: Vec<&str> = text_body.split('\n').collect();
    let s_lines: Vec<&str> = search.split('\n').collect();
    if s_lines.is_empty() || s_lines.len() > t_lines.len() {
        return Err("SEARCH block not found in current header".to_string());
    }
    let mut line_hits = Vec::new();
    for i in 0..=(t_lines.len() - s_lines.len()) {
        if t_lines[i..i + s_lines.len()]
            .iter()
            .zip(s_lines.iter())
            .all(|(a, b)| a.trim() == b.trim())
        {
            line_hits.push(i);
        }
    }
    if line_hits.len() == 1 {
        let start = line_hits[0];
        let mut out_lines: Vec<&str> = Vec::with_capacity(t_lines.len() + 8);
        out_lines.extend_from_slice(&t_lines[..start]);
        if !replace.is_empty() {
            out_lines.extend(replace.split('\n'));
        }
        out_lines.extend_from_slice(&t_lines[start + s_lines.len()..]);
        let mut out = out_lines.join("\n");
        if had_trailing_nl && !out.is_empty() {
            out.push('\n');
        }
        return Ok(out);
    }
    if line_hits.len() > 1 {
        return Err(format!(
            "SEARCH block matched {} locations after whitespace trimming (ambiguous); include 1–2 unique surrounding lines",
            line_hits.len()
        ));
    }

    // Fallback 3: single-statement `;`-terminated SEARCH inside packed single-line headers.
    if !search.contains('\n') {
        let trimmed = search.trim();
        if trimmed.ends_with(';') && !trimmed.is_empty() {
            let stmt_hits: Vec<(usize, &str)> = text.match_indices(trimmed).collect();
            if stmt_hits.len() == 1 {
                let (start, _) = stmt_hits[0];
                let end = start + trimmed.len();
                let mut out = String::with_capacity(text.len() + replace.len());
                out.push_str(&text[..start]);
                out.push_str(replace.trim());
                out.push_str(&text[end..]);
                return Ok(out);
            }
            if stmt_hits.len() > 1 {
                return Err(format!(
                    "SEARCH statement matched {} locations (ambiguous); include unique surrounding context",
                    stmt_hits.len()
                ));
            }
        }
    }

    // Fallback 4: normalized-whitespace line sequence match (collapses internal spaces and
    // spaces around pointer/ref punctuation like `int *x` vs `int* x`).
    let norm_search: Vec<String> = s_lines.iter().map(|l| normalize_cpp_line(l)).collect();
    let norm_text: Vec<String> = t_lines.iter().map(|l| normalize_cpp_line(l)).collect();
    if !norm_search.is_empty() && norm_search.len() <= norm_text.len() {
        let mut fuzzy_hits = Vec::new();
        for i in 0..=(norm_text.len() - norm_search.len()) {
            if norm_text[i..i + norm_search.len()] == norm_search[..] {
                fuzzy_hits.push(i);
            }
        }
        if fuzzy_hits.len() == 1 {
            let start = fuzzy_hits[0];
            let mut out_lines: Vec<&str> = Vec::with_capacity(t_lines.len() + 8);
            out_lines.extend_from_slice(&t_lines[..start]);
            if !replace.is_empty() {
                out_lines.extend(replace.split('\n'));
            }
            out_lines.extend_from_slice(&t_lines[start + s_lines.len()..]);
            let mut out = out_lines.join("\n");
            if had_trailing_nl && !out.is_empty() {
                out.push('\n');
            }
            return Ok(out);
        }
        if fuzzy_hits.len() > 1 {
            return Err(format!(
                "SEARCH block matched {} locations after whitespace normalization (ambiguous); include 1–2 unique surrounding lines",
                fuzzy_hits.len()
            ));
        }
    }
    Err("SEARCH block not found in current header".to_string())
}

fn normalize_cpp_line(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut prev_space = false;
    for ch in line.trim().chars() {
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            if matches!(ch, '*' | '&' | '(' | ')' | ',' | ';' | '[' | ']') && out.ends_with(' ') {
                out.pop();
            }
            out.push(ch);
            prev_space = matches!(ch, '*' | '&' | '(' | ',');
        }
    }
    out
}
