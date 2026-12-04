//! Additional deterministic `no-build` micro-repair rules for opaque pointer forward
//! declarations (`C2065`) and local virtual struct hoisting (`C3640`).

use std::collections::BTreeSet;

use super::text_scan::{boundary_before, mask_comments_and_strings};

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn is_addr_symbol(ident: &str) -> bool {
    ident.len() >= 12
        && (ident.starts_with("FUN_") || ident.starts_with("DAT_") || ident.starts_with("PTR_"))
        && ident[4..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn has_type_decl(text: &str, ident: &str) -> bool {
    let masked = mask_comments_and_strings(text);
    let masked_str = String::from_utf8_lossy(&masked);
    for kw in ["struct ", "class "] {
        let pat = format!("{kw}{ident}");
        let mut from = 0;
        while let Some(rel) = masked_str[from..].find(&pat) {
            let pos = from + rel;
            let end = pos + pat.len();
            if boundary_before(masked_str.as_bytes(), pos)
                && !masked_str
                    .as_bytes()
                    .get(end)
                    .copied()
                    .is_some_and(is_ident_byte)
            {
                let after = masked_str[end..].trim_start();
                if after.starts_with(';') || after.starts_with('{') || after.starts_with(':') {
                    return true;
                }
            }
            from = end;
        }
    }
    false
}

/// Returns `true` when `ident` looks like an undeclared opaque type name (`C2065`) that is
/// absent from `existing_scope` and appears in `code` exclusively in pointer/reference contexts.
pub(super) fn is_opaque_pointer_candidate(
    code: &str,
    existing_scope: &str,
    ident: &str,
    fixed_width_typedefs: &[(&str, &str)],
) -> bool {
    let Some(first) = ident.bytes().next() else {
        return false;
    };
    if !first.is_ascii_uppercase()
        || ident.len() < 2
        || is_addr_symbol(ident)
        || !ident.bytes().any(|b| b.is_ascii_lowercase())
        || fixed_width_typedefs.iter().any(|(k, _)| *k == ident)
        || has_type_decl(existing_scope, ident)
    {
        return false;
    }
    let masked = mask_comments_and_strings(code);
    let bytes = code.as_bytes();
    let mut from = 0;
    let mut found_any = false;
    while let Some(rel) = code[from..].find(ident) {
        let pos = from + rel;
        let end = pos + ident.len();
        from = end;
        if masked[pos] != bytes[pos]
            || !boundary_before(bytes, pos)
            || bytes.get(end).copied().is_some_and(is_ident_byte)
        {
            continue;
        }
        found_any = true;
        let before = code[..pos].trim_end();
        if before.ends_with('.')
            || before.ends_with("->")
            || before.ends_with("::")
            || before
                .strip_suffix('(')
                .map(str::trim_end)
                .is_some_and(|b| b.ends_with("sizeof") || b.ends_with("alignof"))
        {
            return false;
        }
        let mut after = code[end..].trim_start();
        loop {
            if let Some(rest) = after.strip_prefix("const")
                && !rest.as_bytes().first().copied().is_some_and(is_ident_byte)
            {
                after = rest.trim_start();
            } else if let Some(rest) = after.strip_prefix("volatile")
                && !rest.as_bytes().first().copied().is_some_and(is_ident_byte)
            {
                after = rest.trim_start();
            } else {
                break;
            }
        }
        if !(after.starts_with('*') || after.starts_with('&')) {
            return false;
        }
    }
    found_any
}

fn extract_c3640_local_types(msvc_errors: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for line in msvc_errors.lines() {
        if !line.contains("C3640") {
            continue;
        }
        let Some(open) = line.find('\'') else {
            continue;
        };
        let rest = &line[open + 1..];
        let Some(close) = rest.find('\'') else {
            continue;
        };
        let parts: Vec<&str> = rest[..close].split("::").collect();
        if parts.len() >= 3 {
            let ty = parts[parts.len() - 2].trim();
            if !ty.is_empty() && ty.bytes().all(is_ident_byte) && seen.insert(ty.to_string()) {
                out.push(ty.to_string());
            }
        }
    }
    out
}

/// Hoists local `struct`/`class` definitions cited by `C3640` out of the enclosing function body
/// right above that function definition when no colliding type exists in `raw_source`/`header`.
pub(super) fn hoist_local_virtual_structs(
    code: &str,
    raw_source: &str,
    header: Option<&str>,
    msvc_errors: &str,
) -> Option<(String, Vec<String>)> {
    let targets = extract_c3640_local_types(msvc_errors);
    let mut current = code.to_string();
    let mut hoisted = Vec::new();
    for name in targets {
        if has_type_decl(raw_source, &name) || header.is_some_and(|h| has_type_decl(h, &name)) {
            continue;
        }
        if let Some(next) = hoist_one_local_struct(&current, &name) {
            current = next;
            hoisted.push(name);
        }
    }
    (!hoisted.is_empty()).then_some((current, hoisted))
}

fn hoist_one_local_struct(code: &str, local_name: &str) -> Option<String> {
    let masked = mask_comments_and_strings(code);
    let bytes = code.as_bytes();
    let mut depth = 0usize;
    let mut last_sep_end = 0usize;
    let mut insert_pos = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if masked[i] == bytes[i] {
            if depth == 0 && bytes[i] == b'#' {
                let nl = code[i..].find('\n').map_or(bytes.len(), |n| i + n + 1);
                last_sep_end = nl;
                i = nl;
                continue;
            }
            if bytes[i] == b'{' {
                if depth == 0 {
                    let mut p = last_sep_end;
                    while p < bytes.len() && bytes[p].is_ascii_whitespace() {
                        p += 1;
                    }
                    insert_pos = code[..p].rfind('\n').map_or(0, |nl| nl + 1);
                }
                depth += 1;
                i += 1;
                continue;
            }
            if bytes[i] == b'}' {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    last_sep_end = i + 1;
                }
                i += 1;
                continue;
            }
            if depth == 0 && bytes[i] == b';' {
                last_sep_end = i + 1;
                i += 1;
                continue;
            }
            if depth == 1
                && let Some((block_start, block_end, def)) =
                    match_local_struct_block(code, &masked, i, local_name)
                && insert_pos <= block_start
            {
                return Some(format!(
                    "{}{}{}{}",
                    &code[..insert_pos],
                    def,
                    &code[insert_pos..block_start],
                    &code[block_end..]
                ));
            }
        }
        i += 1;
    }
    None
}

fn match_local_struct_block(
    code: &str,
    masked: &[u8],
    i: usize,
    local_name: &str,
) -> Option<(usize, usize, String)> {
    let bytes = code.as_bytes();
    if !boundary_before(bytes, i) {
        return None;
    }
    let kw = if code[i..].starts_with("struct")
        && !bytes.get(i + 6).copied().is_some_and(is_ident_byte)
    {
        6
    } else if code[i..].starts_with("class")
        && !bytes.get(i + 5).copied().is_some_and(is_ident_byte)
    {
        5
    } else {
        return None;
    };
    let mut p = i + kw;
    while p < bytes.len() && bytes[p].is_ascii_whitespace() {
        p += 1;
    }
    let id_start = p;
    while p < bytes.len() && is_ident_byte(bytes[p]) {
        p += 1;
    }
    if &code[id_start..p] != local_name {
        return None;
    }
    while p < bytes.len() && !(masked[p] == bytes[p] && (bytes[p] == b'{' || bytes[p] == b';')) {
        p += 1;
    }
    if p >= bytes.len() || bytes[p] != b'{' {
        return None;
    }
    let mut sdepth = 1usize;
    p += 1;
    while p < bytes.len() && sdepth > 0 {
        if masked[p] == bytes[p] {
            if bytes[p] == b'{' {
                sdepth += 1;
            } else if bytes[p] == b'}' {
                sdepth -= 1;
            }
        }
        p += 1;
    }
    while p < bytes.len() && bytes[p].is_ascii_whitespace() {
        p += 1;
    }
    if sdepth != 0 || p >= bytes.len() || bytes[p] != b';' {
        return None;
    }
    let semi = p;
    let line_start = code[..i].rfind('\n').map_or(0, |nl| nl + 1);
    let block_start = if code[line_start..i].trim().is_empty() {
        line_start
    } else {
        i
    };
    let mut block_end = semi + 1;
    if bytes.get(block_end) == Some(&b'\r') {
        block_end += 1;
    }
    if bytes.get(block_end) == Some(&b'\n') {
        block_end += 1;
    }
    Some((
        block_start,
        block_end,
        format!("{}\n", code[i..=semi].trim()),
    ))
}
