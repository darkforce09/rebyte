//! Folds dummy vtable slots and unrelated non-virtual declarations in large class headers for prompts.

use std::collections::BTreeSet;

use crate::engines::llm::model_reply;

/// Finds the existing declaration line/statement of `FUN_<target_address>` inside
/// `raw_header` (handling both normal multi-line headers and packed single-line
/// headers like `GameValue.h`).
pub fn find_target_header_declaration(raw_header: &str, target_address: u64) -> Option<String> {
    let needle = format!("FUN_{target_address:x}");
    for line in raw_header.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") || !trimmed.contains(&needle) {
            continue;
        }
        if trimmed.contains(';') && trimmed.matches(';').count() > 1 {
            for part in trimmed.split(';') {
                let p = part.trim();
                if p.contains(&needle) && p.contains('(') {
                    return Some(format!("{p};"));
                }
            }
        }
        if trimmed.contains('(') {
            return Some(trimmed.to_string());
        }
    }
    None
}

fn is_non_virtual_fun_decl(stmt: &str) -> bool {
    let s = stmt.trim();
    if !s.ends_with(';')
        || s.contains('{')
        || s.contains('}')
        || s.contains("//")
        || s.contains("/*")
    {
        return false;
    }
    for banned in [
        "virtual ",
        "static_assert",
        "typedef ",
        "using ",
        "extern ",
        "struct ",
        "class ",
        "enum ",
        "union ",
        "#",
        "public:",
        "private:",
        "protected:",
    ] {
        if s.starts_with(banned) {
            return false;
        }
    }
    let Some(pos) = s.find("FUN_14") else {
        return false;
    };
    let bytes = s.as_bytes();
    let hex_start = pos + 4;
    if hex_start + 9 > bytes.len() {
        return false;
    }
    if !bytes[hex_start..hex_start + 9]
        .iter()
        .all(|b| b.is_ascii_hexdigit())
    {
        return false;
    }
    let after_name = s[hex_start + 9..].trim_start();
    after_name.starts_with('(')
}

enum HeaderLinePart {
    Foldable(String),
    Keep(String),
}

fn classify_header_line(line: &str) -> Vec<HeaderLinePart> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return vec![HeaderLinePart::Keep(line.to_string())];
    }
    if trimmed.matches(';').count() == 1 {
        return if is_non_virtual_fun_decl(trimmed) {
            vec![HeaderLinePart::Foldable(trimmed.to_string())]
        } else {
            vec![HeaderLinePart::Keep(line.to_string())]
        };
    }
    if !trimmed.contains("FUN_14")
        || trimmed.contains('{')
        || trimmed.contains('}')
        || trimmed.contains("//")
        || trimmed.contains("/*")
    {
        return vec![HeaderLinePart::Keep(line.to_string())];
    }
    let mut parts = Vec::new();
    let mut any_foldable = false;
    for raw_part in trimmed.split(';') {
        let p = raw_part.trim();
        if p.is_empty() {
            continue;
        }
        let stmt = format!("{p};");
        if is_non_virtual_fun_decl(&stmt) {
            any_foldable = true;
            parts.push(HeaderLinePart::Foldable(stmt));
        } else {
            parts.push(HeaderLinePart::Keep(format!("  {stmt}")));
        }
    }
    if !any_foldable {
        return vec![HeaderLinePart::Keep(line.to_string())];
    }
    parts
}

/// Target-aware header compaction for prompts:
/// 1. Runs [`compact_header_for_prompt`] to fold dummy `virtual void v0_...()` slots
///    into `VTABLE_PAD_50`/`VTABLE_PAD_10`.
/// 2. When still > 3,000 B, folds contiguous runs of unrelated **non-virtual**
///    `FUN_14...` declarations (including packed single-line walls like `GameValue.h`)
///    while preserving all `virtual` methods, fields, `pad_*`, `static_assert`s, the
///    target's own declaration, referenced callees, and 2 anchor declarations per run
///    for `// HEADER_PATCH`.
pub fn compact_header_for_target(
    raw_header: &str,
    target_address: u64,
    referenced_symbols: &BTreeSet<String>,
) -> String {
    let vtable_compacted = compact_header_for_prompt(raw_header);
    if vtable_compacted.len() <= 3000 {
        return vtable_compacted;
    }
    let target_sym = if target_address != 0 {
        Some(format!("FUN_{target_address:x}"))
    } else {
        None
    };
    let mut out: Vec<String> = Vec::new();
    let mut pending: Vec<String> = Vec::new();

    let flush_pending = |out: &mut Vec<String>, pending: &mut Vec<String>| {
        if pending.len() < 4 {
            for stmt in pending.drain(..) {
                out.push(format!("  {stmt}"));
            }
            return;
        }
        let total = pending.len();
        let mut kept = Vec::new();
        for (idx, stmt) in pending.iter().enumerate() {
            let is_target = target_sym.as_deref().is_some_and(|t| stmt.contains(t));
            let is_ref = referenced_symbols
                .iter()
                .any(|sym| stmt.contains(sym.as_str()));
            let is_anchor = idx + 2 >= total;
            if is_target || is_ref || is_anchor {
                kept.push(stmt.clone());
            }
        }
        let omitted = total.saturating_sub(kept.len());
        if omitted < 4 {
            for stmt in pending.drain(..) {
                out.push(format!("  {stmt}"));
            }
            return;
        }
        out.push(format!(
            "  // ... ({omitted} {}... declarations omitted; anchor // HEADER_PATCH on visible lines)",
            model_reply::OMITTED_NON_VIRTUAL_MARKER
        ));
        for stmt in kept {
            out.push(format!("  {stmt}"));
        }
        pending.clear();
    };

    for line in vtable_compacted.lines() {
        for part in classify_header_line(line) {
            match part {
                HeaderLinePart::Foldable(stmt) => pending.push(stmt),
                HeaderLinePart::Keep(raw) => {
                    if !pending.is_empty() {
                        flush_pending(&mut out, &mut pending);
                    }
                    out.push(raw);
                }
            }
        }
    }
    if !pending.is_empty() {
        flush_pending(&mut out, &mut pending);
    }
    out.join("\n")
}

/// Folds contiguous dummy virtual-padding declarations (`virtual void v0_1(); ...`)
/// in a class header into `VTABLE_PAD_50(tag)` and `VTABLE_PAD_10(tag)` macro calls
/// from `engine/engine.h`. Preserves the exact virtual slot count and compiles
/// identically if echoed in a new `// HEADER` block.
pub fn compact_header_for_prompt(header: &str) -> String {
    if !header.contains("virtual void v") {
        return header.to_string();
    }
    let mut out = Vec::new();
    let mut pending_dummies: Vec<String> = Vec::new();
    let mut pad_group = 0usize;

    let flush_dummies = |out: &mut Vec<String>, pending: &mut Vec<String>, group: &mut usize| {
        let count = pending.len();
        if count < 10 {
            for decl in pending.drain(..) {
                out.push(format!("  {decl}"));
            }
            return;
        }
        let mut rem = count;
        let mut macros = Vec::new();
        while rem >= 50 {
            macros.push(format!("VTABLE_PAD_50(p{group})"));
            *group += 1;
            rem -= 50;
        }
        while rem >= 10 {
            macros.push(format!("VTABLE_PAD_10(p{group})"));
            *group += 1;
            rem -= 10;
        }
        if !macros.is_empty() {
            out.push(format!("  {}", macros.join(" ")));
        }
        let start = count - rem;
        for decl in &pending[start..] {
            out.push(format!("  {decl}"));
        }
        pending.clear();
    };

    for line in header.lines() {
        let dummies = parse_dummy_vtable_line(line);
        if !dummies.is_empty() {
            pending_dummies.extend(dummies);
        } else {
            if !pending_dummies.is_empty() {
                flush_dummies(&mut out, &mut pending_dummies, &mut pad_group);
            }
            out.push(line.to_string());
        }
    }
    if !pending_dummies.is_empty() {
        flush_dummies(&mut out, &mut pending_dummies, &mut pad_group);
    }
    out.join("\n")
}

/// If `line` consists purely of dummy vtable slot declarations like
/// `virtual void v0_1(); virtual void v0_2();`, returns those individual
/// `virtual void v...();` statements; otherwise returns an empty Vec.
fn parse_dummy_vtable_line(line: &str) -> Vec<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() || !trimmed.starts_with("virtual void v") || trimmed.contains("FUN_") {
        return Vec::new();
    }
    let mut out = Vec::new();
    for part in trimmed.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some(rest) = part.strip_prefix("virtual void ") else {
            return Vec::new();
        };
        let Some(ident) = rest.strip_suffix("()") else {
            return Vec::new();
        };
        let ident = ident.trim();
        let is_dummy = ident.starts_with('v')
            && ident[1..].bytes().all(|b| b.is_ascii_digit() || b == b'_')
            && ident[1..].bytes().any(|b| b.is_ascii_digit());
        if !is_dummy {
            return Vec::new();
        }
        out.push(format!("virtual void {ident}();"));
    }
    out
}
