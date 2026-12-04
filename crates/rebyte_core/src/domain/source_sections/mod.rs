//! Splits reconstructed unit `.cpp` files into per-function `// ---- 0x<hex>` sections.

/// Parses `// ---- 0x<hex>` function sections from a unit `.cpp` source file.
pub fn parse_cpp_sections(text: &str) -> Vec<(u64, String)> {
    let normalized;
    let text = if text.contains('\r') {
        normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        normalized.as_str()
    } else {
        text
    };
    let mut out = Vec::new();
    let mut current_addr: Option<u64> = None;
    let mut current_lines: Vec<&str> = Vec::new();
    for line in text.lines() {
        if let Some(hex) = line.trim().strip_prefix("// ---- 0x") {
            if let Some(addr) = current_addr.take() {
                let body = current_lines.join("\n").trim().to_string();
                if !body.is_empty() {
                    out.push((addr, body));
                }
            }
            current_lines.clear();
            if let Ok(addr) = u64::from_str_radix(hex.trim(), 16) {
                current_addr = Some(addr);
            }
        } else if current_addr.is_some() {
            current_lines.push(line);
        }
    }
    if let Some(addr) = current_addr.take() {
        let body = current_lines.join("\n").trim().to_string();
        if !body.is_empty() {
            out.push((addr, body));
        }
    }
    out
}

/// Returns `true` if `text` contains a non-empty `// ---- 0x<hex>` section for `addr`
/// without allocating.
pub fn has_defined_section(text: &str, addr: u64) -> bool {
    let mut in_target = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(hex) = trimmed.strip_prefix("// ---- 0x") {
            in_target = u64::from_str_radix(hex.trim(), 16) == Ok(addr);
        } else if in_target && !trimmed.is_empty() {
            return true;
        }
    }
    false
}

/// Returns whether a unit's default `.cpp` source (`src/<area>/<stem>.cpp`) defines `addr`.
///
/// - When `text` uses `// ---- 0x<hex>` section markers (every `rebyte`-generated unit file),
///   `addr` is present iff it has a non-empty section via [`has_defined_section`].
/// - When `text` has no section markers at all, returns `false` for empty or `#include`/comment-only
///   stubs, and `true` when non-preprocessor code is present (preserving stale detection for
///   handwritten markerless files and minimal test fixtures).
pub fn default_source_has_function(text: &str, addr: u64) -> bool {
    let has_any_marker = text
        .lines()
        .any(|line| parse_section_marker(line).is_some());
    if has_any_marker {
        return has_defined_section(text, addr);
    }
    text.lines().any(|line| {
        let trimmed = line.trim();
        !trimmed.is_empty() && !trimmed.starts_with('#') && !trimmed.starts_with("//")
    })
}

/// Parses a `// ---- 0x<hex>` section marker line, returning its address.
fn parse_section_marker(line: &str) -> Option<u64> {
    let hex = line.trim().strip_prefix("// ---- 0x")?;
    u64::from_str_radix(hex.trim(), 16).ok()
}

/// Strips any leading blank lines and `// ---- 0x<hex>` section banner lines from `code`,
/// preventing stacked duplicate section headers when committing model drafts or clones.
pub fn strip_leading_section_headers(code: &str) -> &str {
    let mut rest = code;
    loop {
        let trimmed_start = rest.trim_start_matches([' ', '\t', '\r', '\n']);
        if let Some(nl) = trimmed_start.find('\n') {
            let first = &trimmed_start[..nl];
            if parse_section_marker(first).is_some() {
                rest = &trimmed_start[nl + 1..];
                continue;
            }
        } else if parse_section_marker(trimmed_start).is_some() {
            return "";
        }
        return trimmed_start.trim_end();
    }
}

/// Inserts or replaces the `// ---- 0x<addr>` section in `source` with `code`.
///
/// When `source` has no section for `addr`, appends `\n\n// ---- 0x<addr>\n<code>\n`.
/// When `source` already has one or more sections for `addr` (e.g., re-running a `review`
/// function or replacing an older draft), replaces the first in place and drops duplicates
/// while preserving the file preamble and all sibling sections verbatim.
pub fn upsert_cpp_section(source: &str, addr: u64, code: &str) -> String {
    let normalized;
    let source = if source.contains('\r') {
        normalized = source.replace("\r\n", "\n").replace('\r', "\n");
        normalized.as_str()
    } else {
        source
    };
    let clean_body = strip_leading_section_headers(code);
    let new_block = format!("// ---- {addr:#x}\n{clean_body}");

    let mut preamble_lines: Vec<&str> = Vec::new();
    let mut sections: Vec<(u64, Vec<&str>)> = Vec::new();
    for line in source.lines() {
        if let Some(sec_addr) = parse_section_marker(line) {
            sections.push((sec_addr, vec![line]));
        } else if let Some((_, lines)) = sections.last_mut() {
            lines.push(line);
        } else {
            preamble_lines.push(line);
        }
    }

    let has_addr = sections.iter().any(|(sec_addr, _)| *sec_addr == addr);
    if !has_addr {
        let trimmed = source.trim_end();
        if trimmed.is_empty() {
            return format!("{new_block}\n");
        }
        return format!("{trimmed}\n\n{new_block}\n");
    }

    let mut chunks: Vec<String> = Vec::with_capacity(sections.len() + 1);
    let preamble = preamble_lines.join("\n");
    let preamble_trimmed = preamble.trim_end();
    if !preamble_trimmed.is_empty() {
        chunks.push(preamble_trimmed.to_string());
    }
    let mut replaced = false;
    for (sec_addr, lines) in sections {
        if sec_addr == addr {
            if !replaced {
                chunks.push(new_block.clone());
                replaced = true;
            }
        } else {
            let block = lines.join("\n");
            let trimmed = block.trim_end();
            if !trimmed.is_empty() {
                chunks.push(trimmed.to_string());
            }
        }
    }
    let mut out = chunks.join("\n\n");
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out
}
