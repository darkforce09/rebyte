//! Extracts fenced `// UNIT`, `// HEADER`, and `// HEADER_PATCH` blocks from model replies.

use super::HeaderEdit;

/// Splits a model reply into its optional [`HeaderEdit`] (`// HEADER` or
/// `// HEADER_PATCH`) and `// UNIT` blocks. `#include` lines are stripped from
/// the unit block.
pub fn blocks_of_with_patch(reply: &str) -> (Option<HeaderEdit>, Option<String>) {
    let normalized;
    let reply = if reply.contains('\r') {
        normalized = reply.replace("\r\n", "\n").replace('\r', "\n");
        normalized.as_str()
    } else {
        reply
    };
    let mut header = None;
    let mut unit = None;
    let extracted = fenced_blocks_with_context(reply);
    let total_blocks = extracted.len();
    for (preceding_line, block) in extracted {
        let first = block.trim_start().split('\n').next().unwrap_or("").trim();
        let pre = preceding_line.trim();
        let is_inline_header_fields = first.starts_with("// HEADER_FIELDS");
        let is_inline_header_patch =
            !is_inline_header_fields && first.starts_with("// HEADER_PATCH");
        let is_inline_header =
            !is_inline_header_fields && !is_inline_header_patch && first.starts_with("// HEADER");
        let is_inline_unit = first.starts_with("// UNIT");
        let is_outer_header_fields = !is_inline_header_fields
            && !is_inline_header_patch
            && !is_inline_header
            && !is_inline_unit
            && pre.contains("// HEADER_FIELDS");
        let is_outer_header_patch = !is_inline_header_fields
            && !is_inline_header_patch
            && !is_inline_header
            && !is_inline_unit
            && !is_outer_header_fields
            && (pre.contains("// HEADER_PATCH") || first.starts_with("<<<<<<<"));
        let is_outer_header = !is_inline_header_fields
            && !is_inline_header_patch
            && !is_inline_header
            && !is_inline_unit
            && !is_outer_header_fields
            && !is_outer_header_patch
            && (pre.contains("// HEADER")
                || (total_blocks >= 2 && header.is_none() && first.starts_with("#pragma once")));
        let is_outer_unit = !is_inline_header_fields
            && !is_inline_header_patch
            && !is_inline_header
            && !is_inline_unit
            && !is_outer_header_fields
            && !is_outer_header_patch
            && pre.contains("// UNIT");

        if is_inline_header_fields {
            let body = after_first_line(&block);
            if !body.trim().is_empty() {
                header = Some(HeaderEdit::Fields(body));
            }
        } else if is_outer_header_fields {
            if !block.trim().is_empty() {
                header = Some(HeaderEdit::Fields(block));
            }
        } else if is_inline_header_patch {
            let body = after_first_line(&block);
            if !body.trim().is_empty() {
                header = Some(HeaderEdit::Patch(body));
            }
        } else if is_outer_header_patch {
            if !block.trim().is_empty() {
                header = Some(HeaderEdit::Patch(block));
            }
        } else if is_inline_header {
            let body = after_first_line(&block);
            if !body.trim().is_empty() {
                header = Some(HeaderEdit::Full(body));
            }
        } else if is_outer_header {
            if !block.trim().is_empty() {
                header = Some(HeaderEdit::Full(block));
            }
        } else if is_inline_unit {
            let body = if block.contains('\n') {
                after_first_line(&block)
            } else {
                block
            };
            unit = Some(body);
        } else if is_outer_unit || unit.is_none() {
            unit = Some(block);
        }
    }
    if unit.is_none()
        && total_blocks == 0
        && let Some(raw_fn) = extract_unfenced_fun_unit(reply)
    {
        unit = Some(raw_fn);
    }
    if let Some(body) = unit {
        let stripped: Vec<&str> = body
            .lines()
            .filter(|line| !line.trim_start().starts_with("#include"))
            .collect();
        unit = Some(stripped.join("\n").trim().to_string());
    }
    (header, unit)
}

/// Fallback extractor when a model emits plain C++ without markdown code fences.
/// Requires an explicit `FUN_14[0-9a-f]{7}(...)` definition with balanced `{ ... }` braces
/// so conversational prose is never mistaken for C++ source.
fn extract_unfenced_fun_unit(reply: &str) -> Option<String> {
    let lines: Vec<&str> = reply.lines().collect();
    let mut def_line = None;
    for (idx, line) in lines.iter().enumerate() {
        if has_fun_definition_header(line) {
            def_line = Some(idx);
            break;
        }
    }
    let def_idx = def_line?;
    // Include immediately preceding `// UNIT`, `extern ...;`, `struct ...`, or return-type lines.
    let mut start = def_idx;
    while start > 0 {
        let prev = lines[start - 1].trim();
        if prev.is_empty()
            || prev.starts_with("//")
            || prev.starts_with("extern ")
            || prev.starts_with("typedef ")
            || prev.starts_with("struct ")
            || prev.starts_with("__declspec")
            || prev.ends_with(';')
        {
            start -= 1;
        } else {
            break;
        }
    }
    // Walk forward from `def_idx` until the function's top-level brace pair closes cleanly.
    let mut depth = 0i32;
    let mut saw_open = false;
    let mut end = None;
    for (idx, line) in lines.iter().enumerate().skip(def_idx) {
        let masked = super::text_scan::mask_comments_and_strings(line);
        for &b in &masked {
            if b == b'{' {
                depth += 1;
                saw_open = true;
            } else if b == b'}' && saw_open {
                depth -= 1;
                if depth == 0 {
                    end = Some(idx);
                    break;
                }
            }
        }
        if end.is_some() {
            break;
        }
    }
    let end_idx = end?;
    let mut slice = &lines[start..=end_idx];
    while let Some(first) = slice.first() {
        let t = first.trim();
        if t.is_empty() || t.starts_with("// UNIT") {
            slice = &slice[1..];
        } else {
            break;
        }
    }
    let body = slice.join("\n").trim().to_string();
    (!body.is_empty()).then_some(body)
}

fn has_fun_definition_header(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.starts_with("//") || trimmed.starts_with("extern ") || trimmed.ends_with(';') {
        return false;
    }
    let bytes = trimmed.as_bytes();
    let mut at = 0;
    while let Some(rel) = trimmed[at..].find("FUN_14") {
        let pos = at + rel;
        let word_before =
            pos == 0 || !bytes[pos - 1].is_ascii_alphanumeric() && bytes[pos - 1] != b'_';
        let hex_end = pos + 13;
        if word_before
            && hex_end <= bytes.len()
            && bytes[pos + 6..hex_end]
                .iter()
                .all(|b| b.is_ascii_hexdigit())
            && trimmed[hex_end..].trim_start().starts_with('(')
        {
            return true;
        }
        at = pos + 6;
    }
    false
}

/// Splits a model reply into its full `// HEADER` block and `// UNIT` block, stripping `#include` lines.
pub fn blocks_of(reply: &str) -> (Option<String>, Option<String>) {
    let (edit, unit) = blocks_of_with_patch(reply);
    let header = match edit {
        Some(HeaderEdit::Full(text)) => Some(text),
        Some(HeaderEdit::Patch(_) | HeaderEdit::Fields(_)) | None => None,
    };
    (header, unit)
}

fn after_first_line(block: &str) -> String {
    match block.split_once('\n') {
        Some((_, rest)) => rest.to_string(),
        None => String::new(),
    }
}

fn is_accepted_fence_lang(tag: &str, preceding: &str, body: &str) -> bool {
    let lang = tag.trim().to_ascii_lowercase();
    if matches!(
        lang.as_str(),
        "" | "cpp" | "c++" | "c" | "cc" | "cxx" | "h" | "hpp"
    ) {
        return true;
    }
    if matches!(lang.as_str(), "diff" | "patch") {
        let first = body.trim_start().split('\n').next().unwrap_or("").trim();
        return first.starts_with("// HEADER_PATCH")
            || first.starts_with("<<<<<<<")
            || preceding.trim().contains("// HEADER_PATCH");
    }
    false
}

/// Extracts every accepted fenced block together with the non-empty line immediately preceding its opening fence.
fn fenced_blocks_with_context(reply: &str) -> Vec<(String, String)> {
    let bytes = reply.as_bytes();
    let mut blocks = Vec::new();
    let mut at = 0;
    while at + 3 <= bytes.len() {
        let Some(open) = find_fence(bytes, at) else {
            break;
        };
        let after = open + 3;
        let Some(line_end) = reply[after..].find('\n').map(|idx| after + idx) else {
            break;
        };
        let tag = &reply[after..line_end];
        let content = line_end + 1;
        let Some(close) = reply[content..].find("\n```").map(|at| content + at) else {
            at = open + 1;
            continue;
        };
        let preceding = reply[..open]
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("")
            .to_string();
        let body = &reply[content..close];
        if !is_accepted_fence_lang(tag, &preceding, body) {
            at = close + 4;
            continue;
        }
        blocks.push((preceding, body.to_string()));
        at = close + 4;
    }
    blocks
}

fn find_fence(bytes: &[u8], from: usize) -> Option<usize> {
    bytes[from..]
        .windows(3)
        .position(|window| window == b"```")
        .map(|at| from + at)
}
