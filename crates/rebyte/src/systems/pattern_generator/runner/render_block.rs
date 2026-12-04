//! Renders recognised functions into `// ---- 0x<addr>` C++ blocks with conflict-free `extern` scoping.

use super::super::GeneratedFn;

/// Checks whether a symbol identifier already appears in `text` (so conflicting `extern`
/// declarations are placed in a function-local namespace instead of colliding at TU scope).
pub(in crate::systems::pattern_generator) fn mentions_symbol(text: &str, symbol: &str) -> bool {
    let bytes = text.as_bytes();
    let needle = symbol.as_bytes();
    if needle.is_empty() || bytes.len() < needle.len() {
        return false;
    }
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut from = 0usize;
    while let Some(rel) = text[from..].find(symbol) {
        let at = from + rel;
        let before = at > 0 && is_word(bytes[at - 1]);
        let after = at + needle.len() < bytes.len() && is_word(bytes[at + needle.len()]);
        if !before && !after {
            return true;
        }
        from = at + needle.len();
    }
    false
}

/// Index of the first byte at or after `from` that is not white space.
fn next_non_space(bytes: &[u8], from: usize) -> Option<usize> {
    (from..bytes.len()).find(|&i| !bytes[i].is_ascii_whitespace())
}

/// Index of the `)` that closes the `(` at `open`.
fn matching_paren(bytes: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, &b) in bytes.iter().enumerate().skip(open) {
        match b {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Number of `{` still open at `at`, not counting braces in comments and string literals.
fn brace_depth_at(bytes: &[u8], at: usize) -> usize {
    let mut depth = 0usize;
    let mut i = 0usize;
    while i < at {
        match bytes[i] {
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < at && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i < at && !(bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/')) {
                    i += 1;
                }
                i += 1;
            }
            quote @ (b'"' | b'\'') => {
                i += 1;
                while i < at && bytes[i] != quote {
                    if bytes[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
            }
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        i += 1;
    }
    depth
}

/// Returns `true` when `source` defines `symbol` as a free function at file scope: the name,
/// not qualified by a class and outside every brace, with a parameter list and a body.
pub(in crate::systems::pattern_generator) fn defines_free_function(
    source: &str,
    symbol: &str,
) -> bool {
    let bytes = source.as_bytes();
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut from = 0usize;
    while let Some(rel) = source[from..].find(symbol) {
        let at = from + rel;
        let end = at + symbol.len();
        from = end;
        if (at > 0 && is_word(bytes[at - 1])) || (end < bytes.len() && is_word(bytes[end])) {
            continue;
        }
        let line_start = source[..at].rfind('\n').map_or(0, |i| i + 1);
        if source[line_start..at].contains("//") || source[..at].trim_end().ends_with("::") {
            continue;
        }
        let Some(open) = next_non_space(bytes, end).filter(|&i| bytes[i] == b'(') else {
            continue;
        };
        let Some(close) = matching_paren(bytes, open) else {
            continue;
        };
        if next_non_space(bytes, close + 1).is_some_and(|i| bytes[i] == b'{')
            && brace_depth_at(bytes, at) == 0
        {
            return true;
        }
    }
    false
}

/// The pointer type of the function that `decl` declares: `RET NAME(PARAMS);` gives
/// `RET (*)(PARAMS)`. `None` for a declaration of another shape (data, `extern`).
fn function_pointer_type(decl: &str, symbol: &str) -> Option<String> {
    let decl = decl.trim().strip_suffix(';')?.trim_end();
    let at = decl.find(symbol)?;
    let ret = decl[..at].trim();
    let params = decl[at + symbol.len()..].trim();
    if ret.is_empty() || ret.starts_with("extern") || !params.starts_with('(') {
        return None;
    }
    params.ends_with(')').then(|| format!("{ret} (*){params}"))
}

/// Renders a [`GeneratedFn`] as a complete `// ---- 0x<hex>` block ready to append to a `.cpp`
/// file, automatically scoping any `extern` declaration that already appears in `existing_source`
/// or `existing_header` so two functions in the same translation unit never conflict.
///
/// A function that `existing_source` defines at file scope is not declared again: the block
/// calls it through its own declaration, cast to the signature the block uses. A second
/// declaration with that signature would be a second name for the function's address, which
/// the overload guard rejects.
pub fn render_block(
    address: u64,
    generated: &GeneratedFn,
    existing_source: &str,
    existing_header: &str,
) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!("// ---- {address:#x}"));
    if !generated.types.is_empty() {
        lines.push(generated.types.clone());
    }
    let mut scoped_decls: Vec<String> = Vec::new();
    let mut body = generated.body.clone();
    let ns = format!("l0_{address:x}");
    for ext in &generated.decls {
        if defines_free_function(existing_source, &ext.symbol)
            && let Some(pointer) = function_pointer_type(&ext.decl, &ext.symbol)
        {
            let call = format!("(({pointer}){})", ext.symbol);
            body = replace_whole_word(&body, &ext.symbol, &call);
            continue;
        }
        let conflict = mentions_symbol(existing_source, &ext.symbol)
            || mentions_symbol(existing_header, &ext.symbol);
        if conflict {
            scoped_decls.push(format!("  {}", ext.decl));
            body = replace_whole_word(&body, &ext.symbol, &format!("{ns}::{}", ext.symbol));
        } else {
            lines.push(ext.decl.clone());
        }
    }
    // Synthesize `extern` declarations for any `DAT_14...` referenced in a cloned body that
    // wasn't explicitly listed in `generated.decls` or declared earlier in this TU (`PTR_14...`
    // is excluded because engine headers like `engine.h` declare typed `PTR_` globals).
    if generated.pattern.starts_with("clone-") {
        let declared: std::collections::HashSet<&str> =
            generated.decls.iter().map(|d| d.symbol.as_str()).collect();
        for sym in collect_dat_tokens(&body) {
            if declared.contains(sym.as_str())
                || body_declares_extern(&body, &sym)
                || mentions_symbol(existing_source, &sym)
                || mentions_symbol(existing_header, &sym)
            {
                continue;
            }
            if body.contains(&format!("{sym}[")) {
                lines.push(format!("extern char {sym}[];"));
            } else {
                lines.push(format!("extern void* {sym};"));
            }
        }
    }
    if !scoped_decls.is_empty() {
        lines.push(format!(
            "namespace {ns} {{\n{}\n}}",
            scoped_decls.join("\n")
        ));
    }
    lines.push(body);
    lines.join("\n")
}

fn replace_whole_word(text: &str, word: &str, replacement: &str) -> String {
    let bytes = text.as_bytes();
    let needle = word.as_bytes();
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut out = String::with_capacity(text.len());
    let mut pos = 0usize;
    while let Some(rel) = text[pos..].find(word) {
        let at = pos + rel;
        let before = at > 0 && is_word(bytes[at - 1]);
        let after = at + needle.len() < bytes.len() && is_word(bytes[at + needle.len()]);
        if !before && !after {
            out.push_str(&text[pos..at]);
            out.push_str(replacement);
            pos = at + needle.len();
        } else {
            out.push_str(&text[pos..at + 1]);
            pos = at + 1;
        }
    }
    out.push_str(&text[pos..]);
    out
}

fn body_declares_extern(body: &str, sym: &str) -> bool {
    body.lines().any(|line| {
        let trimmed = line.trim();
        trimmed.starts_with("extern ") && trimmed.ends_with(';') && mentions_symbol(trimmed, sym)
    })
}

fn collect_dat_tokens(body: &str) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    for line in body.lines() {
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
                if word.len() >= 12
                    && word.starts_with("DAT_14")
                    && word[4..].bytes().all(|b| b.is_ascii_hexdigit())
                {
                    out.insert(word.to_string());
                }
            } else {
                i += 1;
            }
        }
    }
    out
}
