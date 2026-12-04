//! Pre-compile guard refusing `this` pointer-offset casts and helper subclasses that bypass class headers.

use super::text_scan::{
    boundary_after, boundary_before, is_word, mask_comments_and_strings, skip_spaces,
};
use crate::engines::ghidra_data::identifier;
use rebyte_core::units as recipe;

/// Returns refusal feedback when `code` accesses fields via raw `this` casts, derives a helper
/// subclass, or uses `#define`/`#undef` to rename or hide a `FUN_14...` symbol.
pub fn raw_offsets(unit: &recipe::UnitFile, code: &str) -> String {
    let macro_refusal = forbidden_symbol_macro(code);
    if !macro_refusal.is_empty() {
        return macro_refusal;
    }
    raw_offsets_for(unit.free(), &identifier(&unit.name), code)
}

/// Refuses preprocessor `#define FUN_14...` / `#undef FUN_14...` directives in unit code or
/// header edits so models cannot bypass duplicate-definition errors via macro renaming.
pub fn forbidden_symbol_macro(text: &str) -> String {
    let masked = mask_comments_and_strings(text);
    let masked_str = String::from_utf8_lossy(&masked);
    for line in masked_str.lines() {
        let trimmed = line.trim_start();
        let Some(after_hash) = trimmed.strip_prefix('#') else {
            continue;
        };
        let rest = after_hash.trim_start();
        let (directive, tail) = if let Some(t) = rest.strip_prefix("define") {
            ("define", t)
        } else if let Some(t) = rest.strip_prefix("undef") {
            ("undef", t)
        } else {
            continue;
        };
        if !tail.as_bytes().first().is_some_and(u8::is_ascii_whitespace) {
            continue;
        }
        let ident: String = tail
            .trim_start()
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if ident
            .strip_prefix("FUN_14")
            .is_some_and(|hex| !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return format!(
                "Refused before compiling: macro directive `#{directive} {ident}` renames or hides a `FUN_14...` symbol. \
                 Never use `#define` or `#undef` on `FUN_14...` symbols."
            );
        }
    }
    String::new()
}

fn raw_offsets_for(free: bool, name: &str, code: &str) -> String {
    if free {
        return String::new();
    }
    let masked = mask_comments_and_strings(code);
    if let Some(cast) = find_this_cast(&masked) {
        return format!(
            "Refused before compiling: the unit casts `this` to reach memory by offset (`{cast}`). Declare the field in \
             the class header at its offset (reply with a `// HEADER_PATCH` or `// HEADER` block too) and use it by name (or, for secondary \
             vftables in a constructor, cast `this` to the base sub-object: `*(void**)static_cast<BaseSubObject*>(this) = &DAT_14...;`)."
        );
    }
    if !name.is_empty()
        && let Some(derived) = find_derived_helper(&masked, name.as_bytes())
    {
        return format!(
            "Refused before compiling: the unit derives a helper type from `{name}` (`{derived}`). Declare the member \
             function in the class header (reply with a `// HEADER_PATCH` or `// HEADER` block too) and define it as a member of the class."
        );
    }
    String::new()
}

/// Matches `this` (optionally wrapped in balanced parentheses) with a word boundary after `this`.
fn match_this_call(bytes: &[u8], mut at: usize) -> Option<usize> {
    let mut parens = 0usize;
    loop {
        at = skip_spaces(bytes, at);
        if bytes.get(at) == Some(&b'(') {
            parens += 1;
            at += 1;
        } else {
            break;
        }
    }
    if !bytes[at..].starts_with(b"this") {
        return None;
    }
    at += 4;
    if at < bytes.len() && is_word(bytes[at]) {
        return None;
    }
    for _ in 0..parens {
        at = skip_spaces(bytes, at);
        if bytes.get(at) != Some(&b')') {
            return None;
        }
        at += 1;
    }
    Some(at)
}

/// Parses up to 8 simple ASCII type tokens (`ident`, `ns::ident`, `*`) inside `(...)` starting at `open`.
fn parse_cast_tokens(bytes: &[u8], open: usize) -> Option<(Vec<&str>, usize)> {
    let mut at = open + 1;
    let mut tokens: Vec<&str> = Vec::new();
    loop {
        at = skip_spaces(bytes, at);
        let &byte = bytes.get(at)?;
        if byte == b')' {
            return (!tokens.is_empty()).then_some((tokens, at + 1));
        }
        if tokens.len() >= 8 {
            return None;
        }
        if byte == b'*' {
            tokens.push("*");
            at += 1;
            continue;
        }
        if is_word(byte) || bytes[at..].starts_with(b"::") {
            let start = at;
            while at < bytes.len() {
                if is_word(bytes[at]) {
                    at += 1;
                } else if bytes[at..].starts_with(b"::") {
                    at += 2;
                } else {
                    break;
                }
            }
            let raw = &bytes[start..at];
            let trimmed = raw.strip_prefix(b"::").unwrap_or(raw);
            if trimmed.is_empty() {
                return None;
            }
            let tok = std::str::from_utf8(trimmed).ok()?;
            tokens.push(tok);
            continue;
        }
        return None;
    }
}

fn is_qualifier(tok: &str) -> bool {
    tok == "const" || tok == "volatile"
}

/// Matches byte-pointer casts such as `(char*)`, `(const uint8_t*)`, `(uint8_t const*)`,
/// `(int8_t*)`, `(signed char*)`, `(byte*)`, `(BYTE*)`, `(std::byte*)`, `(char* const)`,
/// while keeping `(void**)this` / `(const void**)this` allowed.
fn is_byte_ptr_cast(tokens: &[&str]) -> bool {
    let mut star_idx: Option<usize> = None;
    for (idx, tok) in tokens.iter().enumerate() {
        if *tok == "*" {
            if star_idx.is_some() {
                return false;
            }
            star_idx = Some(idx);
        }
    }
    let Some(star) = star_idx else {
        return false;
    };
    if !tokens[star + 1..].iter().copied().all(is_qualifier) {
        return false;
    }
    let base: Vec<&str> = tokens[..star]
        .iter()
        .copied()
        .filter(|tok| !is_qualifier(tok))
        .collect();
    matches!(
        base.as_slice(),
        ["char"]
            | ["unsigned", "char"]
            | ["signed", "char"]
            | ["uint8_t"]
            | ["std::uint8_t"]
            | ["int8_t"]
            | ["std::int8_t"]
            | ["byte"]
            | ["BYTE"]
            | ["std::byte"]
    )
}

/// Matches pointer-width integer casts such as `(uintptr_t)`, `(size_t)`, `(uint64_t)`,
/// `(ULONG_PTR)`, `(unsigned  long  long)`, while keeping `(int)this` allowed.
fn is_int_offset_cast(tokens: &[&str]) -> bool {
    if tokens.contains(&"*") {
        return false;
    }
    let base: Vec<&str> = tokens
        .iter()
        .copied()
        .filter(|tok| !is_qualifier(tok))
        .collect();
    matches!(
        base.as_slice(),
        ["uintptr_t"]
            | ["std::uintptr_t"]
            | ["intptr_t"]
            | ["std::intptr_t"]
            | ["size_t"]
            | ["std::size_t"]
            | ["ptrdiff_t"]
            | ["std::ptrdiff_t"]
            | ["uint64_t"]
            | ["std::uint64_t"]
            | ["int64_t"]
            | ["std::int64_t"]
            | ["ULONG_PTR"]
            | ["UINT_PTR"]
            | ["INT_PTR"]
            | ["DWORD_PTR"]
            | ["DWORD64"]
            | ["QWORD"]
            | ["usize"]
            | ["__int64"]
            | ["unsigned", "__int64"]
            | ["signed", "__int64"]
            | ["long", "long"]
            | ["long", "long", "int"]
            | ["unsigned", "long", "long"]
            | ["unsigned", "long", "long", "int"]
            | ["signed", "long", "long"]
            | ["signed", "long", "long", "int"]
    )
}

/// Matches C-style byte-pointer or pointer-width integer casts of `this` forward from `open`.
fn match_c_style_cast(bytes: &[u8], open: usize) -> Option<String> {
    let (tokens, after_close) = parse_cast_tokens(bytes, open)?;
    if !is_byte_ptr_cast(&tokens) && !is_int_offset_cast(&tokens) {
        return None;
    }
    let end = match_this_call(bytes, after_close)?;
    Some(String::from_utf8_lossy(&bytes[open..end]).into_owned())
}

/// Matches `reinterpret_cast<...>(this)` (including nested parens around `this`) starting at `open`.
fn match_reinterpret_cast(bytes: &[u8], open: usize) -> Option<String> {
    let mut at = skip_spaces(bytes, open + "reinterpret_cast".len());
    if bytes.get(at) != Some(&b'<') {
        return None;
    }
    at += 1;
    let start = at;
    while at < bytes.len() && bytes[at] != b'>' {
        at += 1;
    }
    if at == start || bytes.get(at) != Some(&b'>') {
        return None;
    }
    at = skip_spaces(bytes, at + 1);
    if bytes.get(at) != Some(&b'(') {
        return None;
    }
    let end = match_this_call(bytes, at)?;
    Some(String::from_utf8_lossy(&bytes[open..end]).into_owned())
}

fn find_this_cast(bytes: &[u8]) -> Option<String> {
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'(' {
            if let Some(matched) = match_c_style_cast(bytes, at) {
                return Some(matched);
            }
        } else if bytes[at..].starts_with(b"reinterpret_cast")
            && boundary_before(bytes, at)
            && let Some(matched) = match_reinterpret_cast(bytes, at)
        {
            return Some(matched);
        }
        at += 1;
    }
    None
}

/// Matches `struct Helper : Class` or `class Helper : public Class` derived helper types.
fn find_derived_helper(bytes: &[u8], name: &[u8]) -> Option<String> {
    let mut at = 0;
    while at < bytes.len() {
        let keyword = if bytes[at..].starts_with(b"struct") && boundary_before(bytes, at) {
            Some(6)
        } else if bytes[at..].starts_with(b"class") && boundary_before(bytes, at) {
            Some(5)
        } else {
            None
        };
        if let Some(len) = keyword {
            let mut pos = at + len;
            if bytes.get(pos).is_some_and(u8::is_ascii_whitespace) {
                pos = skip_spaces(bytes, pos);
                let start = pos;
                while pos < bytes.len() && is_word(bytes[pos]) {
                    pos += 1;
                }
                if pos > start {
                    pos = skip_spaces(bytes, pos);
                    if bytes.get(pos) == Some(&b':') {
                        pos = skip_spaces(bytes, pos + 1);
                        if bytes[pos..].starts_with(b"public")
                            && bytes.get(pos + 6).is_some_and(u8::is_ascii_whitespace)
                        {
                            pos = skip_spaces(bytes, pos + 6);
                        }
                        if bytes[pos..].starts_with(name) && boundary_after(bytes, pos + name.len())
                        {
                            return Some(
                                String::from_utf8_lossy(&bytes[at..pos + name.len()]).into_owned(),
                            );
                        }
                    }
                }
            }
        }
        at += 1;
    }
    None
}
