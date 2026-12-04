//! Whole-word identifier substitution, orig symbol scanning, and leading declaration splitting.

use std::collections::{BTreeSet, HashMap, HashSet};

use super::super::ExternDecl;
use crate::engines::binary::object_file as coff;

/// Single-pass simultaneous whole-word identifier substitution so swaps (`A -> B`, `B -> A`)
/// or chains (`A -> B`, `B -> C`) never collide.
pub(super) fn replace_words_simultaneously(
    code: &str,
    replacements: &HashMap<String, String>,
) -> String {
    if replacements.is_empty() {
        return code.to_string();
    }
    let bytes = code.as_bytes();
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut out = String::with_capacity(code.len() + 64);
    let mut i = 0usize;
    while i < bytes.len() {
        if is_word(bytes[i]) {
            let start = i;
            while i < bytes.len() && is_word(bytes[i]) {
                i += 1;
            }
            let word = &code[start..i];
            if let Some(rep) = replacements.get(word) {
                out.push_str(rep);
            } else {
                out.push_str(word);
            }
        } else {
            let Some(ch) = code[i..].chars().next() else {
                break;
            };
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

/// Collects all `FUN_14...` / `DAT_14...` / `PTR_14...` address tokens in `code`
/// outside single-line `//` comments.
pub(super) fn orig_symbol_tokens(code: &str) -> BTreeSet<String> {
    let mut tokens = BTreeSet::new();
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    for line in code.lines() {
        let active = line.split("//").next().unwrap_or("");
        let bytes = active.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            if is_word(bytes[i]) {
                let start = i;
                while i < bytes.len() && is_word(bytes[i]) {
                    i += 1;
                }
                let word = &active[start..i];
                if (word.starts_with("FUN_14")
                    || word.starts_with("DAT_14")
                    || word.starts_with("PTR_14"))
                    && coff::address_of_name(word).is_some()
                {
                    tokens.insert(word.to_string());
                }
            } else {
                i += 1;
            }
        }
    }
    tokens
}

/// Splits top-level leading `extern` / forward declaration lines out of an instantiated
/// clone so [`super::super::render_block::render_block`] can automatically scope any TU-level
/// symbol conflicts into `namespace l0_<addr>` without colliding with siblings.
pub(super) fn split_leading_decls(instantiated: &str) -> (Vec<ExternDecl>, String) {
    let mut decls = Vec::new();
    let mut body_lines = Vec::new();
    let mut in_preamble = true;
    for line in instantiated.lines() {
        let trimmed = line.trim();
        if in_preamble {
            if trimmed.is_empty() {
                continue;
            }
            if trimmed.ends_with(';')
                && !trimmed.contains('{')
                && !trimmed.starts_with("struct ")
                && !trimmed.starts_with("class ")
                && !trimmed.starts_with("typedef ")
                && !trimmed.starts_with("namespace ")
                && !trimmed.starts_with("static_assert")
            {
                let syms = orig_symbol_tokens(trimmed);
                if syms.len() == 1
                    && let Some(sym) = syms.into_iter().next()
                {
                    decls.push(ExternDecl {
                        symbol: sym,
                        decl: trimmed.to_string(),
                    });
                    continue;
                }
            }
            in_preamble = false;
        }
        body_lines.push(line);
    }
    (decls, body_lines.join("\n").trim().to_string())
}

/// Collects file-scope helper type (`struct`/`class`/`union`/`enum <Name> { ... }`) and
/// `static` helper function names defined inside `cpp_code` (excluding `FUN_`/`DAT_`/`PTR_`
/// symbols and any names in `exclude`) so same-TU clones never collide with `C2011`/`C2084`.
pub(super) fn collect_local_helper_defs(
    cpp_code: &str,
    exclude: &HashSet<&str>,
) -> BTreeSet<String> {
    let mut helpers = BTreeSet::new();
    let bytes = cpp_code.as_bytes();
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut depth = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        // Skip comments and string/char literals.
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            let q = bytes[i];
            i += 1;
            while i < bytes.len() && bytes[i] != q {
                if bytes[i] == b'\\' {
                    i += 1;
                }
                i += 1;
            }
            i = (i + 1).min(bytes.len());
            continue;
        }
        if bytes[i] == b'{' {
            depth += 1;
            i += 1;
            continue;
        }
        if bytes[i] == b'}' {
            depth = depth.saturating_sub(1);
            i += 1;
            continue;
        }
        if depth == 0 && (i == 0 || !is_word(bytes[i - 1])) {
            let rest = &cpp_code[i..];
            // 1. Top-level helper type definitions: `struct/class/union/enum <Name> ... {`
            for kw in ["struct", "class", "union", "enum"] {
                if let Some(after_kw) = rest.strip_prefix(kw)
                    && !after_kw.as_bytes().first().copied().is_some_and(is_word)
                {
                    let mut p = i + kw.len();
                    while p < bytes.len() && bytes[p].is_ascii_whitespace() {
                        p += 1;
                    }
                    // Handle `enum class Name {`
                    if kw == "enum"
                        && cpp_code[p..].starts_with("class")
                        && !bytes.get(p + 5).copied().is_some_and(is_word)
                    {
                        p += 5;
                        while p < bytes.len() && bytes[p].is_ascii_whitespace() {
                            p += 1;
                        }
                    }
                    let id_start = p;
                    while p < bytes.len() && is_word(bytes[p]) {
                        p += 1;
                    }
                    let name = &cpp_code[id_start..p];
                    if !name.is_empty() {
                        let mut q = p;
                        while q < bytes.len() && bytes[q] != b'{' && bytes[q] != b';' {
                            q += 1;
                        }
                        if q < bytes.len()
                            && bytes[q] == b'{'
                            && !exclude.contains(name)
                            && !is_orig_or_l0_name(name)
                        {
                            helpers.insert(name.to_string());
                        }
                    }
                }
            }
            // 2. Top-level `static` helper function definitions: `static ... <Name>(...) {`
            if let Some(after_kw) = rest.strip_prefix("static")
                && !after_kw.as_bytes().first().copied().is_some_and(is_word)
            {
                let mut p = i + 6;
                let mut open_paren = None;
                while p < bytes.len() && bytes[p] != b';' && bytes[p] != b'{' {
                    if bytes[p] == b'(' {
                        open_paren = Some(p);
                        break;
                    }
                    p += 1;
                }
                if let Some(op) = open_paren {
                    // Find matching `)` and confirm `{` follows.
                    let mut pdepth = 0usize;
                    let mut q = op;
                    while q < bytes.len() {
                        if bytes[q] == b'(' {
                            pdepth += 1;
                        } else if bytes[q] == b')' {
                            pdepth -= 1;
                            if pdepth == 0 {
                                break;
                            }
                        }
                        q += 1;
                    }
                    let after_close = cpp_code.get(q + 1..).unwrap_or("").trim_start();
                    if after_close.starts_with('{') {
                        let mut end = op;
                        while end > i && bytes[end - 1].is_ascii_whitespace() {
                            end -= 1;
                        }
                        let mut start = end;
                        while start > i && is_word(bytes[start - 1]) {
                            start -= 1;
                        }
                        let name = &cpp_code[start..end];
                        if !name.is_empty() && !exclude.contains(name) && !is_orig_or_l0_name(name)
                        {
                            helpers.insert(name.to_string());
                        }
                    }
                }
            }
        }
        i += 1;
    }
    helpers
}

fn is_orig_or_l0_name(name: &str) -> bool {
    name.starts_with("FUN_14")
        || name.starts_with("DAT_14")
        || name.starts_with("PTR_14")
        || name.starts_with("L0_")
        || name.starts_with("L0Dst_")
        || name.starts_with("L0Src_")
        || name.starts_with("L0Fn_")
        || name.starts_with("l0_")
}
