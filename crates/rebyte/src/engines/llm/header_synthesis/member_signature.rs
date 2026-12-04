//! Extracts MSVC C++ return and parameter types from Ghidra member pseudo-C declarations.

pub(super) fn map_signature_type(raw: &str, allow_void: bool) -> &'static str {
    let cleaned = raw
        .replace("__thiscall", "")
        .replace("__fastcall", "")
        .replace("__cdecl", "")
        .replace("__stdcall", "")
        .replace("const ", "")
        .replace("volatile ", "")
        .replace("struct ", "")
        .replace("class ", "")
        .replace("enum ", "");
    let trimmed = cleaned.trim();
    if trimmed.is_empty() || trimmed == "void" {
        return if allow_void {
            "void"
        } else {
            "unsigned long long"
        };
    }
    if trimmed.contains('*') || trimmed.contains('&') {
        return "void*";
    }
    let normalized: String = trimmed.split_whitespace().collect::<Vec<_>>().join(" ");
    match normalized.as_str() {
        "bool" => "bool",
        "char" => "char",
        "signed char" => "signed char",
        "byte" | "uchar" | "unsigned char" | "undefined1" | "undefined" => "unsigned char",
        "short" => "short",
        "ushort" | "unsigned short" | "undefined2" | "word" | "WORD" => "unsigned short",
        "int" | "long" | "undefined4" => "int",
        "uint" | "unsigned int" | "ulong" | "unsigned long" | "dword" | "DWORD" => "unsigned int",
        "longlong" | "long long" | "__int64" => "long long",
        "ulonglong" | "unsigned long long" | "undefined8" | "size_t" | "usize" | "qword"
        | "QWORD" => "unsigned long long",
        "float" => "float",
        "double" => "double",
        _ => "unsigned long long",
    }
}

/// Parses a Ghidra pseudo-C function header into `(return_type, param_types)` for
/// a C++ member function (dropping the implicit `this` / `param_1` first argument).
pub fn parse_member_signature(pseudo: &str, address: u64) -> (&'static str, Vec<&'static str>) {
    let needle = format!("FUN_{address:x}(");
    let Some(pos) = pseudo.find(&needle) else {
        return ("void", Vec::new());
    };
    let before = &pseudo[..pos];
    // Find the start of the declaration line(s) right after the last comment/blank line.
    let mut decl_start = 0usize;
    let mut offset = 0usize;
    for line in before.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            decl_start = offset + line.len();
        }
        offset += line.len();
    }
    let prefix = before[decl_start..].trim();
    // Strip trailing `Class::` scope if present right before `FUN_...(`.
    let ret_raw = match prefix.rfind("::") {
        Some(scope_at) => {
            let before_scope = prefix[..scope_at].trim_end();
            let cut = before_scope
                .rfind(|c: char| c.is_whitespace() || c == '*')
                .map(|i| {
                    if before_scope.as_bytes()[i] == b'*' {
                        i + 1
                    } else {
                        i
                    }
                })
                .unwrap_or(0);
            before_scope[..cut].trim()
        }
        None => prefix,
    };
    let ret_type = map_signature_type(ret_raw, true);

    let after = &pseudo[pos + needle.len()..];
    let Some(close) = after.find(')') else {
        return (ret_type, Vec::new());
    };
    let raw_params = after[..close].trim();
    if raw_params.is_empty() || raw_params == "void" {
        return (ret_type, Vec::new());
    }
    // Split on top-level commas (skip nested templates / function pointers).
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (idx, ch) in raw_params.char_indices() {
        match ch {
            '<' | '(' => depth += 1,
            '>' | ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(raw_params[start..idx].trim());
                start = idx + 1;
            }
            _ => {}
        }
    }
    parts.push(raw_params[start..].trim());

    // Drop implicit `this` (always the first parameter of a member function).
    let rest = if !parts.is_empty() { &parts[1..] } else { &[] };
    let mut params = Vec::with_capacity(rest.len());
    for raw_param in rest {
        let trimmed = raw_param.trim();
        if trimmed.is_empty() || trimmed == "void" {
            continue;
        }
        if trimmed == "..." {
            break;
        }
        let ty_part = strip_param_name(trimmed);
        params.push(map_signature_type(ty_part, false));
    }
    (ret_type, params)
}

pub(super) fn strip_param_name(param: &str) -> &str {
    let trimmed = param.trim();
    if trimmed.ends_with('*') || trimmed.ends_with('&') {
        return trimmed;
    }
    let bytes = trimmed.as_bytes();
    let mut end = bytes.len();
    while end > 0 && (bytes[end - 1].is_ascii_alphanumeric() || bytes[end - 1] == b'_') {
        end -= 1;
    }
    let before = trimmed[..end].trim_end();
    if before.is_empty() { trimmed } else { before }
}
