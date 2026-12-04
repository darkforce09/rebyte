//! Deterministic pseudo-C pattern extractors for SQF command registrations (`sqf_commands`)
//! and serialization/config field-offset bindings (`extracted_fields`).

use std::collections::{HashMap, HashSet};

use super::mining_pseudoc::parse_leading_u64;
use crate::core::hex::parse_hex_u64;

pub(super) const SQF_NULAR_CTOR: &str = "FUN_1402e74a0";
pub(super) const SQF_UNARY_CTOR: &str = "FUN_1402e6e30";
pub(super) const SQF_BINARY_CTOR: &str = "FUN_1402e7800";
pub(super) const RSTRINGB_CTOR: &str = "FUN_140146520";

/// Known serialization transfer helpers -> inferred C++ field type.
fn transfer_helper_type(callee: &str) -> Option<&'static str> {
    match callee {
        "FUN_14037fef0" => Some("int"),
        "FUN_14037ffd0" | "FUN_14043f480" => Some("float"),
        "FUN_140380440" => Some("bool"),
        "FUN_1403800c0" => Some("ParamArchive"),
        "FUN_140144980" | "FUN_140144a20" => Some("RString"),
        _ => None,
    }
}

pub(crate) struct ExtractedSqf {
    pub(crate) command_name: String,
    pub(crate) arity_kind: &'static str,
    pub(crate) handler_va: u64,
    pub(crate) ret_type_va: Option<u64>,
    pub(crate) left_type_va: Option<u64>,
    pub(crate) right_type_va: Option<u64>,
    pub(crate) docstring: String,
    pub(crate) example: String,
    pub(crate) category: String,
}

/// Parses `NularOperator`/`UnaryOperator`/`BinaryOperator` constructor invocations out of pseudo-C.
pub(crate) fn extract_sqf_commands(
    pseudo: &str,
    strings_by_va: &HashMap<u64, String>,
) -> Vec<ExtractedSqf> {
    let mut out = Vec::new();
    for (needle, kind) in [
        (SQF_NULAR_CTOR, "nular"),
        (SQF_UNARY_CTOR, "unary"),
        (SQF_BINARY_CTOR, "binary"),
    ] {
        let mut search_from = 0usize;
        while let Some(rel) = pseudo[search_from..].find(needle) {
            let call_pos = search_from + rel;
            let after_name = call_pos + needle.len();
            search_from = after_name;
            let Some(args) = extract_call_args(&pseudo[after_name..]) else {
                continue;
            };
            if let Some(parsed) = parse_sqf_args(kind, &args, strings_by_va) {
                out.push(parsed);
            }
        }
    }
    out
}

fn parse_sqf_args(
    kind: &'static str,
    args: &[String],
    strings_by_va: &HashMap<u64, String>,
) -> Option<ExtractedSqf> {
    let (cmd_idx, handler_idx, ret_idx, left_idx, right_idx, doc_idx, ex_idx) = match kind {
        "nular" => (2, 3, 1, None, None, 4, 5),
        "unary" => (2, 3, 1, None, Some(4), 6, 7),
        "binary" => (2, 4, 1, Some(5), Some(6), 9, 10),
        _ => return None,
    };
    let command_name = resolve_string_arg(args.get(cmd_idx)?, strings_by_va)?;
    if command_name.is_empty() {
        return None;
    }
    let handler_va = parse_fun_va(args.get(handler_idx)?)?;
    let ret_type_va = args.get(ret_idx).and_then(|s| parse_dat_va(s));
    let left_type_va = left_idx
        .and_then(|i| args.get(i))
        .and_then(|s| parse_dat_va(s));
    let right_type_va = right_idx
        .and_then(|i| args.get(i))
        .and_then(|s| parse_dat_va(s));
    let docstring = args
        .get(doc_idx)
        .and_then(|s| resolve_string_arg(s, strings_by_va))
        .unwrap_or_default();
    let example = args
        .get(ex_idx)
        .and_then(|s| resolve_string_arg(s, strings_by_va))
        .unwrap_or_default();
    let category = if args.len() >= 2 {
        resolve_string_arg(&args[args.len() - 2], strings_by_va).unwrap_or_default()
    } else {
        String::new()
    };
    Some(ExtractedSqf {
        command_name,
        arity_kind: kind,
        handler_va,
        ret_type_va,
        left_type_va,
        right_type_va,
        docstring,
        example,
        category,
    })
}

pub(crate) struct ExtractedField {
    pub(crate) class_name: String,
    pub(crate) offset: u64,
    pub(crate) field_name: String,
    pub(crate) field_type: String,
    pub(crate) default_value: String,
    pub(crate) origin: &'static str,
}

/// Extracts `(class_name, offset, field_name, field_type)` tuples by tracking local `RStringB`
/// bindings (`FUN_140146520(&var, "fieldName")`) into subsequent calls taking `var` and `this + off`.
pub(crate) fn extract_serialization_fields(
    class_name: &str,
    _source_va: u64,
    pseudo: &str,
    strings_by_va: &HashMap<u64, String>,
) -> Vec<ExtractedField> {
    let mut bindings: HashMap<String, String> = HashMap::new();
    let mut out = Vec::new();
    let mut seen: HashSet<(u64, String)> = HashSet::new();

    for stmt in pseudo.split(';') {
        let trimmed = stmt.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(pos) = trimmed.find(RSTRINGB_CTOR) {
            if let Some(args) = extract_call_args(&trimmed[pos + RSTRINGB_CTOR.len()..])
                && args.len() >= 2
                && let Some(var) = normalize_var_ref(&args[0])
                && let Some(name) = resolve_string_arg(&args[1], strings_by_va)
                && is_plausible_field_name(&name)
            {
                bindings.insert(var, name);
            }
            continue;
        }
        if bindings.is_empty() || !trimmed.contains("this +") {
            continue;
        }
        let Some((callee, args)) = find_fun_call(trimmed) else {
            continue;
        };
        let mut matched_name: Option<String> = None;
        let mut matched_offset: Option<u64> = None;
        for arg in &args {
            if matched_name.is_none()
                && let Some(var) = normalize_var_ref(arg)
                && let Some(name) = bindings.get(&var)
            {
                matched_name = Some(name.clone());
            }
            if matched_offset.is_none()
                && let Some(off) = parse_this_offset_expr(arg)
            {
                matched_offset = Some(off);
            }
        }
        if let (Some(field_name), Some(offset)) = (matched_name, matched_offset)
            && seen.insert((offset, field_name.clone()))
        {
            let field_type = transfer_helper_type(&callee).unwrap_or("").to_string();
            let default_value = args
                .get(3)
                .filter(|_| !field_type.is_empty())
                .map(|s| s.trim().to_string())
                .filter(|s| s.len() <= 24)
                .unwrap_or_default();
            out.push(ExtractedField {
                class_name: class_name.to_string(),
                offset,
                field_name,
                field_type,
                default_value,
                origin: "serialize_extract",
            });
        }
    }
    out
}

fn find_fun_call(stmt: &str) -> Option<(String, Vec<String>)> {
    let pos = stmt.find("FUN_14")?;
    let rest = &stmt[pos..];
    let name_len = rest
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
        .count();
    let callee = rest[..name_len].to_string();
    let args = extract_call_args(&rest[name_len..])?;
    Some((callee, args))
}

fn extract_call_args(after_callee: &str) -> Option<Vec<String>> {
    let trimmed = after_callee.trim_start();
    if !trimmed.starts_with('(') {
        return None;
    }
    let bytes = trimmed.as_bytes();
    let mut args = Vec::new();
    let mut depth = 0usize;
    let mut in_str = false;
    let mut escape = false;
    let mut start = 1usize;
    for (idx, &b) in bytes.iter().enumerate() {
        if in_str {
            if escape {
                escape = false;
            } else if b == b'\\' {
                escape = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'(' => depth += 1,
            b')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    let item = trimmed[start..idx].trim();
                    if !item.is_empty() || !args.is_empty() {
                        args.push(item.to_string());
                    }
                    return Some(args);
                }
            }
            b',' if depth == 1 => {
                args.push(trimmed[start..idx].trim().to_string());
                start = idx + 1;
            }
            _ => {}
        }
    }
    None
}

fn resolve_string_arg(arg: &str, strings_by_va: &HashMap<u64, String>) -> Option<String> {
    let trimmed = arg.trim();
    if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2 {
        return Some(unescape_c_string(&trimmed[1..trimmed.len() - 1]));
    }
    if let Some(va) = parse_dat_va(trimmed) {
        return strings_by_va.get(&va).cloned();
    }
    None
}

fn unescape_c_string(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('"') => out.push('"'),
                Some('\'') => out.push('\''),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn parse_fun_va(arg: &str) -> Option<u64> {
    let trimmed = arg.trim();
    let idx = trimmed.find("FUN_")?;
    let hex_part = &trimmed[idx + 4..];
    let len = hex_part
        .bytes()
        .take_while(|b| b.is_ascii_hexdigit())
        .count();
    if len < 8 {
        return None;
    }
    u64::from_str_radix(&hex_part[..len], 16).ok()
}

fn parse_dat_va(arg: &str) -> Option<u64> {
    let trimmed = arg.trim();
    let idx = trimmed.find("DAT_")?;
    let hex_part = &trimmed[idx + 4..];
    let len = hex_part
        .bytes()
        .take_while(|b| b.is_ascii_hexdigit())
        .count();
    if len < 8 {
        return None;
    }
    parse_hex_u64(&format!("0x{}", &hex_part[..len]))
}

fn normalize_var_ref(arg: &str) -> Option<String> {
    let mut s = arg.trim();
    while let Some(inner) = s.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        s = inner.trim();
    }
    if s.starts_with('(')
        && let Some(close) = s.find(')')
    {
        s = s[close + 1..].trim();
    }
    s = s.trim_start_matches('&').trim();
    if s.is_empty()
        || !s
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'[' || b == b']')
    {
        return None;
    }
    Some(s.to_string())
}

fn parse_this_offset_expr(arg: &str) -> Option<u64> {
    let pos = arg.find("this + ")?;
    let val = parse_leading_u64(&arg[pos + 7..])?;
    (val <= 0x20000).then_some(val)
}

fn is_plausible_field_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.' || b == b'-')
}
