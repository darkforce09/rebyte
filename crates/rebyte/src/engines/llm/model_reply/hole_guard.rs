//! Law 2 placeholder guard refusing any candidate containing unfilled `HOLE_` or `REBYTE_HOLE`
//! skeleton markers outside comments and string literals, plus marker extraction for warm splits.

use std::collections::BTreeSet;

use super::text_scan::{boundary_before, is_word, mask_comments_and_strings};

/// Scans C++ `code` outside comments and string literals for any `HOLE_<id>` or `REBYTE_HOLE`
/// placeholder identifier, returning the first matching token when found.
pub fn find_hole_placeholder(code: &str) -> Option<String> {
    let masked = mask_comments_and_strings(code);
    let mut at = 0usize;
    while at < masked.len() {
        if boundary_before(&masked, at) {
            if masked[at..].starts_with(b"HOLE_") {
                let mut end = at + 5;
                while end < masked.len() && is_word(masked[end]) {
                    end += 1;
                }
                if end > at + 5 {
                    return Some(String::from_utf8_lossy(&masked[at..end]).into_owned());
                }
            } else if masked[at..].starts_with(b"REBYTE_HOLE") {
                let end = at + "REBYTE_HOLE".len();
                if masked.get(end).is_none_or(|b| !is_word(*b)) {
                    return Some("REBYTE_HOLE".to_string());
                }
            }
        }
        at += 1;
    }
    None
}

/// Returns `true` iff `code` contains an unfilled `HOLE_<id>` or `REBYTE_HOLE` placeholder
/// outside comments and string literals (Law 2 hard commit/accept guard).
pub fn contains_hole_placeholder(code: &str) -> bool {
    find_hole_placeholder(code).is_some()
}

/// Formats Law 2 refusal feedback when `code` still contains an unfilled `HOLE_` placeholder,
/// or returns an empty string when clean.
pub fn hole_placeholder_refusal(code: &str) -> String {
    let Some(marker) = find_hole_placeholder(code) else {
        return String::new();
    };
    format!(
        "Refused (Law 2 guard): candidate still contains unfilled skeleton placeholder `{marker}`. \
         Replace every `HOLE_...` / `REBYTE_HOLE(...)` marker with complete verified C++ before checking or committing."
    )
}

/// Extracts all unique `HOLE_0x...` / `HOLE_<id>` / `REBYTE_HOLE(...)` markers in order of
/// appearance (scanning both code and skeleton comments) for warm-session Phase B filling.
pub fn find_skeleton_hole_markers(code: &str) -> Vec<String> {
    let bytes = code.as_bytes();
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        if boundary_before(bytes, at) {
            if bytes[at..].starts_with(b"HOLE_") {
                let mut end = at + 5;
                while end < bytes.len() && is_word(bytes[end]) {
                    end += 1;
                }
                if end > at + 5 {
                    let tok = String::from_utf8_lossy(&bytes[at..end]).into_owned();
                    if seen.insert(tok.clone()) {
                        out.push(tok);
                    }
                    at = end;
                    continue;
                }
            } else if bytes[at..].starts_with(b"REBYTE_HOLE") {
                let mut end = at + "REBYTE_HOLE".len();
                if bytes.get(end).is_none_or(|b| !is_word(*b)) {
                    if let Some(close) = bytes[end..].iter().position(|&b| b == b')') {
                        end += close + 1;
                    }
                    let tok = String::from_utf8_lossy(&bytes[at..end]).into_owned();
                    if seen.insert(tok.clone()) {
                        out.push(tok);
                    }
                    at = end;
                    continue;
                }
            }
        }
        at += 1;
    }
    out
}
