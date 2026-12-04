//! Formats direct callee signatures, return-by-value ABI notes, and compact bodies for prompts.

use std::collections::BTreeSet;

use super::call_arity_census::arity_census_for;
use super::call_graph::callees;
use super::database_access::{ghidra_functions, orig_image, pseudo_c_batch};
use super::names_as_data::format_name_comment;
use super::verified_callees::{
    VerifiedCallee, lookup_verified_callee, verified_vtable_slot_exemplars,
};
use rebyte_core::number_text::head;

/// Builds prompt context listing verified C++ signatures/bodies (preferred) or Ghidra signatures
/// and ABI notes for direct callees (including call-site arity census by default).
pub fn callee_context(
    addresses: &BTreeSet<u64>,
    exclude: &BTreeSet<u64>,
) -> Result<String, crate::Error> {
    callee_context_with_options(addresses, exclude, true)
}

/// Builds prompt context for direct callees with toggleable call-site arity census hints.
pub fn callee_context_with_options(
    addresses: &BTreeSet<u64>,
    exclude: &BTreeSet<u64>,
    include_arity_census: bool,
) -> Result<String, crate::Error> {
    let graph = callees()?;
    let files = ghidra_functions()?;
    let caller_addrs: Vec<u64> = addresses.iter().copied().collect();
    let caller_pseudos = pseudo_c_batch(&caller_addrs)?;
    let mut targets = BTreeSet::new();
    for addr in addresses {
        if let Some(next) = graph.get(addr) {
            targets.extend(next.iter().copied());
        }
        if let Some(body) = caller_pseudos.get(addr) {
            for matched in fun_refs(body) {
                targets.insert(matched);
            }
        }
    }
    for addr in exclude {
        targets.remove(addr);
    }
    let selected: Vec<u64> = targets.iter().copied().collect();
    let mut verified_map: std::collections::HashMap<u64, VerifiedCallee> =
        std::collections::HashMap::new();
    let mut unverified_addrs = Vec::new();
    for &callee in &selected {
        if let Some(vc) = lookup_verified_callee(callee) {
            verified_map.insert(callee, vc);
        } else {
            unverified_addrs.push(callee);
        }
    }
    let mut callee_pseudos = pseudo_c_batch(&unverified_addrs)?;
    let census_image = include_arity_census.then(|| orig_image().ok()).flatten();
    let mut entries = Vec::new();
    for callee in selected {
        let name_comment = format_name_comment(callee);
        if let Some(vc) = verified_map.remove(&callee) {
            entries.push(CalleeEntry {
                address: callee,
                size: vc.size,
                owner: vc.owner_class.clone().unwrap_or_default(),
                name_comment,
                verified: Some(vc),
                body: String::new(),
                arity_hint: None,
            });
            continue;
        }
        let Some(body) = callee_pseudos.remove(&callee) else {
            continue;
        };
        if body == "(no pseudo-C)" {
            continue;
        }
        let info = files.get(&callee);
        let arity_hint = census_image
            .as_ref()
            .and_then(|img| arity_census_for(img, callee).format_hint());
        entries.push(CalleeEntry {
            address: callee,
            size: info.map(|info| info.bytes).unwrap_or(0),
            owner: info.map(|info| info.owner.clone()).unwrap_or_default(),
            name_comment,
            verified: None,
            body,
            arity_hint,
        });
    }
    // Emit verified callees before unverified ones so the inline-body budget prioritizes
    // verified C++ definitions, while every callee still receives its canonical 1-line signature.
    entries.sort_by_key(|entry| (entry.verified.is_none(), entry.address));
    Ok(render_callee_context(&entries))
}

/// Formats up to `limit` already-verified sibling/ancestor implementations of the same vtable slot.
pub fn vtable_sibling_context(target_address: u64, limit: usize) -> String {
    let exemplars = verified_vtable_slot_exemplars(target_address, limit);
    if exemplars.is_empty() {
        return String::new();
    }
    let mut blocks = Vec::new();
    for ex in exemplars {
        if let Some(body) = ex.compact_body {
            let hint = format_name_comment(ex.address)
                .map(|c| format!(" {c}"))
                .unwrap_or_default();
            blocks.push(format!(
                "### Same vtable slot in `{}` (`{:#x}`, {} B){hint}\n```cpp\n{body}\n```",
                ex.unit_name, ex.address, ex.size
            ));
        }
    }
    if blocks.is_empty() {
        String::new()
    } else {
        format!(
            "# Verified Sibling Implementations of This Virtual Slot\n\n{}",
            blocks.join("\n\n")
        )
    }
}

pub(super) struct CalleeEntry {
    pub(super) address: u64,
    pub(super) size: u64,
    pub(super) owner: String,
    pub(super) name_comment: Option<String>,
    pub(super) verified: Option<VerifiedCallee>,
    pub(super) body: String,
    pub(super) arity_hint: Option<String>,
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn skip_spaces(bytes: &[u8], mut at: usize) -> usize {
    while at < bytes.len() && (bytes[at] as char).is_whitespace() {
        at += 1;
    }
    at
}

/// Extracts `FUN_14[0-9a-f]{7}` whole-word references from pseudo-C as virtual addresses.
pub(crate) fn fun_refs(body: &str) -> Vec<u64> {
    let bytes = body.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at + 4 < bytes.len() {
        if let Some(matched) = body[at..].find("FUN_") {
            let pos = at + matched;
            let word_before = pos == 0 || !is_word(bytes[pos - 1]);
            let hex = &bytes[pos + 4..pos + 4 + 9.min(bytes.len().saturating_sub(pos + 4))];
            let good = hex.len() == 9
                && hex.starts_with(b"14")
                && hex.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
                && bytes.get(pos + 13).is_none_or(|b| !is_word(*b));
            if word_before && good {
                if let Ok(addr) = u64::from_str_radix(&body[pos + 4..pos + 13], 16) {
                    found.push(addr);
                }
                at = pos + 13;
            } else {
                at = pos + 4;
            }
        } else {
            break;
        }
    }
    found
}

/// Strips Ghidra `/* ... */` block comments and `// ----` headers, collapsing repeated blank lines.
pub(super) fn strip_ghidra_block_comments(body: &str) -> String {
    let mut no_comments = String::with_capacity(body.len().min(4096));
    let mut rest = body;
    while let Some(open) = rest.find("/*") {
        no_comments.push_str(&rest[..open]);
        let after_open = &rest[open + 2..];
        if let Some(close) = after_open.find("*/") {
            rest = &after_open[close + 2..];
        } else {
            rest = "";
            break;
        }
    }
    no_comments.push_str(rest);
    let mut out = Vec::new();
    let mut prev_blank = true;
    for line in no_comments.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("// ----") {
            continue;
        }
        if trimmed.is_empty() {
            if !prev_blank {
                out.push("");
                prev_blank = true;
            }
        } else {
            out.push(line.trim_end());
            prev_blank = false;
        }
    }
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    out.join("\n")
}

/// Maximum characters embedded for one small callee's pseudo-C body.
const MAX_CALLEE_BODY_CHARS: usize = 600;
/// Maximum total characters emitted before remaining callees render signature-only.
const MAX_CALLEE_CONTEXT_CHARS: usize = 3000;

pub(super) fn render_callee_context(entries: &[CalleeEntry]) -> String {
    let mut canonical_decls = Vec::new();
    let mut seen_decls = BTreeSet::new();
    for entry in entries {
        if let Some(vc) = entry.verified.as_ref()
            && let Some(ref decl) = vc.extern_decl
            && seen_decls.insert(decl.as_str())
        {
            canonical_decls.push(decl.as_str());
        }
    }

    let mut rows = Vec::new();
    let mut body_chars = 0usize;
    for entry in entries {
        let name_tag = entry
            .name_comment
            .as_deref()
            .map(|c| format!(" {c}"))
            .unwrap_or_default();
        if let Some(vc) = entry.verified.as_ref() {
            let owner = if entry.owner.is_empty() {
                String::new()
            } else {
                format!(" (owner: `{}`)", entry.owner)
            };
            let mut text = format!(
                "- `{:#x}` ({} B){owner} **[VERIFIED C++]**{name_tag}: `{}`",
                entry.address, entry.size, vc.cpp_signature
            );
            if let Some(ref decl) = vc.extern_decl {
                text += &format!("\n  - Exact declaration: `{decl}`");
            }
            let mut showed_body = false;
            if let Some(ref body) = vc.compact_body
                && body_chars < MAX_CALLEE_CONTEXT_CHARS
            {
                let budget =
                    MAX_CALLEE_BODY_CHARS.min(MAX_CALLEE_CONTEXT_CHARS.saturating_sub(body_chars));
                let snippet = if body.chars().count() > budget {
                    format!("{}\n// ... (truncated)", head(body, budget))
                } else {
                    body.clone()
                };
                let compact: Vec<String> =
                    snippet.lines().map(|line| format!("    {line}")).collect();
                let block = format!("\n  ```cpp\n{}\n  ```", compact.join("\n"));
                body_chars += block.len();
                text += &block;
                showed_body = true;
            }
            if !showed_body && !vc.one_line_summary.is_empty() {
                text += &format!("\n  - Summary: {}", vc.one_line_summary);
            }
            rows.push(text);
            continue;
        }
        let mut sig_line = String::new();
        for line in entry.body.lines() {
            let stripped = line.trim();
            if !stripped.is_empty()
                && !stripped.starts_with("/*")
                && !stripped.starts_with("//")
                && !stripped.starts_with('*')
                && stripped.contains('(')
            {
                sig_line = stripped.trim_end_matches(['{', ' ']).trim().to_string();
                break;
            }
        }
        let owner = if entry.owner.is_empty() {
            String::new()
        } else {
            format!(" (owner: `{}`)", entry.owner)
        };
        let mut text = format!(
            "- `{:#x}` ({} B){owner}{name_tag}: `{sig_line}`",
            entry.address, entry.size
        );
        if let Some(ref hint) = entry.arity_hint {
            text += &format!("\n  - {hint}");
        }
        if let Some(param) = return_param(&entry.body) {
            text += &format!(
                "\n  - **ABI / Return-by-value**: writes `*{param}` and returns `{param}` in `rax`. \
                 In C++, either declare it as returning a struct/`Ref<T>` by value (so MSVC passes the hidden pointer in \
                 `{param}` without zero-initializing the stack slot first), or pass an uninitialized local pointer variable and use its returned/written value."
            );
        }
        if entry.size > 0 && entry.size <= 160 && body_chars < MAX_CALLEE_CONTEXT_CHARS {
            let cleaned = strip_ghidra_block_comments(&entry.body);
            if !cleaned.is_empty() {
                let budget =
                    MAX_CALLEE_BODY_CHARS.min(MAX_CALLEE_CONTEXT_CHARS.saturating_sub(body_chars));
                let snippet = if cleaned.chars().count() > budget {
                    format!("{}\n// ... (truncated)", head(&cleaned, budget))
                } else {
                    cleaned
                };
                let compact: Vec<String> =
                    snippet.lines().map(|line| format!("    {line}")).collect();
                let block = format!("\n  ```c\n{}\n  ```", compact.join("\n"));
                body_chars += block.len();
                text += &block;
            }
        }
        rows.push(text);
    }
    if rows.is_empty() {
        return "(none)".to_string();
    }
    if canonical_decls.is_empty() {
        rows.join("\n")
    } else {
        format!(
            "### Canonical Verified Declarations (copy verbatim — do NOT invent conflicting types)\n```cpp\n{}\n```\n\n{}",
            canonical_decls.join("\n"),
            rows.join("\n")
        )
    }
}

/// Detects `*param_N = ...; return param_N;` (for `param_1` or `param_2`) indicating return-by-value ABI.
pub(super) fn return_param(body: &str) -> Option<String> {
    let bytes = body.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        let next1 = body[at..].find("*param_1").map(|found| at + found);
        let next2 = body[at..].find("*param_2").map(|found| at + found);
        let pos = match (next1, next2) {
            (Some(first), Some(second)) => first.min(second),
            (Some(first), None) => first,
            (None, Some(second)) => second,
            (None, None) => return None,
        };
        let param = if Some(pos) == next1 {
            "param_1"
        } else {
            "param_2"
        };
        let mut cursor = skip_spaces(bytes, pos + param.len() + 1);
        if bytes.get(cursor) == Some(&b'=') {
            cursor += 1;
            let start = cursor;
            while cursor < bytes.len() && bytes[cursor] != b';' {
                cursor += 1;
            }
            if cursor != start && bytes.get(cursor) == Some(&b';') {
                cursor = skip_spaces(bytes, cursor + 1);
                if body[cursor..].starts_with(&format!("return {param};")) {
                    return Some(param.to_string());
                }
            }
        }
        at = pos + 1;
    }
    None
}
