//! Pure-C `--assert @FILE` generator for Kuna PE64 decompilation.
//!
//! Enforces two empirically verified Kuna `--mode fast` invariants (from the T2.0 pilot):
//! 1. Every non-target callee `prototype` MUST be preceded by `function <va>-<va+bytes>=FUN_<hex>`
//!    using exact known function bounds so Kuna registers the callee in `--mode fast`.
//! 2. Target `--addr` functions MUST NEVER receive an explicit `function <va>-<end>` directive,
//!    letting Kuna's native PE64 `.pdata` loader bound them without risk of truncation.

use std::collections::{BTreeMap, BTreeSet};

use rebyte_storage::{GhidraExtractedField, sha256_hex};

/// One verified callee prototype to assert into Kuna.
#[derive(Debug, Clone)]
pub struct KunaCalleeProto {
    pub address: u64,
    pub bytes: u64,
    pub cpp_signature: String,
    pub comment_hint: Option<String>,
}

/// Passive input bundle for generating a pure-C Kuna `.kuna` assertion file.
#[derive(Debug, Clone, Default)]
pub struct KunaAssertionInput {
    pub class_name: Option<String>,
    pub target_addrs: Vec<u64>,
    pub fields: Vec<GhidraExtractedField>,
    pub callee_protos: Vec<KunaCalleeProto>,
}

/// Generated pure-C Kuna assertion text and its deterministic SHA-256 cache key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KunaAssertions {
    pub text: String,
    pub sha256: String,
}

/// Sanitizes a C++ class or field name into a valid pure-C identifier.
pub fn sanitize_c_ident(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        return "anon_t".to_string();
    }
    if trimmed.as_bytes()[0].is_ascii_digit() {
        format!("f_{trimmed}")
    } else {
        trimmed.to_string()
    }
}

/// Maps a C++ / mined field type into a safe pure-C scalar or pointer type plus its byte size.
pub fn pure_c_field_type(raw: &str) -> (&'static str, u64) {
    let norm = raw.trim().replace("const ", "").replace("volatile ", "");
    let t = norm.trim();
    if t.contains('*') || t.contains('&') {
        return ("void *", 8);
    }
    match t {
        "bool" | "char" | "signed char" | "int8_t" | "i8" => ("char", 1),
        "unsigned char" | "uint8_t" | "u8" | "byte" | "BYTE" => ("unsigned char", 1),
        "short" | "int16_t" | "i16" => ("short", 2),
        "unsigned short" | "uint16_t" | "u16" | "WORD" => ("unsigned short", 2),
        "int" | "int32_t" | "i32" | "long" | "BOOL" => ("int", 4),
        "unsigned int" | "unsigned" | "uint32_t" | "u32" | "DWORD" | "unsigned long" => {
            ("unsigned int", 4)
        }
        "long long" | "__int64" | "int64_t" | "i64" | "ptrdiff_t" => ("long long", 8),
        "unsigned long long" | "unsigned __int64" | "uint64_t" | "u64" | "size_t" | "usize" => {
            ("unsigned long long", 8)
        }
        "float" | "f32" => ("float", 4),
        "double" | "f64" => ("double", 8),
        _ => ("int", 4),
    }
}

/// Maps an arbitrary C++ return/parameter type to a pure-C type accepted by Kuna's C parser.
pub fn pure_c_param_type(raw: &str, allow_void: bool) -> &'static str {
    let cleaned = raw
        .replace("__ptr64", "")
        .replace("__unaligned", "")
        .replace("const", "")
        .replace("volatile", "")
        .replace("struct ", "")
        .replace("class ", "")
        .replace("enum ", "");
    let t = cleaned.trim();
    if t.is_empty() || (allow_void && t == "void") {
        return if allow_void { "void" } else { "void *" };
    }
    if t.contains('*') || t.contains('&') || t.contains('[') {
        return "void *";
    }
    match t {
        "bool" | "char" | "signed char" | "int8_t" => "char",
        "unsigned char" | "uint8_t" | "byte" | "BYTE" => "unsigned char",
        "short" | "int16_t" => "short",
        "unsigned short" | "uint16_t" | "WORD" => "unsigned short",
        "int" | "int32_t" | "long" | "BOOL" => "int",
        "unsigned int" | "unsigned" | "uint32_t" | "unsigned long" | "DWORD" => "unsigned int",
        "long long" | "__int64" | "int64_t" | "ptrdiff_t" => "long long",
        "unsigned long long" | "unsigned __int64" | "uint64_t" | "size_t" | "usize" => {
            "unsigned long long"
        }
        "float" => "float",
        "double" => "double",
        _ => "long long",
    }
}

/// Converts a verified C++ signature (`int Foo::FUN_140123456(const RString& s, float x) const`)
/// into a pure-C prototype string (`int FUN_140123456(void *p0, void *p1, float p2)`).
pub fn pure_c_prototype(address: u64, cpp_sig: &str) -> Option<String> {
    let needle = format!("FUN_{address:x}");
    let open = cpp_sig.find('(')?;
    let close = cpp_sig.rfind(')')?;
    if close <= open {
        return None;
    }
    let before = cpp_sig[..open].trim();
    let is_member = before.contains("::");
    let ret_part = if let Some(pos) = before.find(&needle) {
        let mut head = before[..pos].trim();
        if let Some(stripped) = head.strip_suffix("::") {
            // Strip `ClassName` immediately before `::`.
            let cls_start = stripped
                .rfind(|c: char| c.is_whitespace() || c == '*' || c == '&')
                .map_or(0, |i| i + 1);
            head = stripped[..cls_start].trim();
        }
        head
    } else {
        ""
    };
    let ret_c = pure_c_param_type(ret_part, true);
    let raw_params = cpp_sig[open + 1..close].trim();
    let mut c_params: Vec<String> = Vec::new();
    if is_member {
        c_params.push("void *this_ptr".to_string());
    }
    if !raw_params.is_empty() && raw_params != "void" {
        for (idx, param) in split_top_level_commas(raw_params).into_iter().enumerate() {
            let p = param.trim();
            if p.is_empty() || p == "..." {
                continue;
            }
            // Strip trailing parameter identifier when present (keeping pointer `*`/`&`).
            let ty_part = strip_param_name(p);
            let c_ty = pure_c_param_type(ty_part, false);
            c_params.push(format!("{c_ty} p{idx}"));
        }
    }
    let param_list = if c_params.is_empty() {
        "void".to_string()
    } else {
        c_params.join(", ")
    };
    Some(format!("{ret_c} FUN_{address:x}({param_list})"))
}

fn split_top_level_commas(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (i, ch) in s.char_indices() {
        match ch {
            '<' | '(' | '[' => depth += 1,
            '>' | ')' | ']' => depth = (depth - 1).max(0),
            ',' if depth == 0 => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

fn strip_param_name(param: &str) -> &str {
    let trimmed = param.split('=').next().unwrap_or(param).trim();
    if trimmed.ends_with('*') || trimmed.ends_with('&') || trimmed.ends_with('>') {
        return trimmed;
    }
    let Some(last_sep) = trimmed.rfind(|c: char| c.is_whitespace() || c == '*' || c == '&') else {
        return trimmed;
    };
    let tail = &trimmed[last_sep + 1..];
    if matches!(
        tail,
        "int"
            | "long"
            | "short"
            | "char"
            | "float"
            | "double"
            | "bool"
            | "void"
            | "signed"
            | "unsigned"
    ) {
        return trimmed;
    }
    let head = trimmed[..=last_sep].trim();
    if head.is_empty() { trimmed } else { head }
}

/// Builds a pure-C Kuna `.kuna` assertion document and computes its SHA-256 cache digest.
pub fn build_assertions(input: &KunaAssertionInput) -> KunaAssertions {
    let target_set: BTreeSet<u64> = input.target_addrs.iter().copied().collect();
    let mut lines: Vec<String> = Vec::new();

    // 1. Class struct definition from `analysis.db` `extracted_fields`.
    let mut struct_c_name: Option<String> = None;
    if let Some(cls) = input
        .class_name
        .as_deref()
        .filter(|c| !c.is_empty() && !c.starts_with("free_"))
        && !input.fields.is_empty()
    {
        let mut by_offset: BTreeMap<u64, (&str, u64, String)> = BTreeMap::new();
        for f in &input.fields {
            if f.offset > 0x4000 {
                continue;
            }
            let (c_ty, sz) = pure_c_field_type(&f.field_type);
            let ident = sanitize_c_ident(&f.field_name);
            by_offset.entry(f.offset).or_insert((c_ty, sz, ident));
        }
        if !by_offset.is_empty() {
            let cname = sanitize_c_ident(cls);
            let mut body_parts = Vec::new();
            let mut used_names = BTreeSet::new();
            let mut cursor = 0u64;
            for (off, (c_ty, sz, base_ident)) in by_offset {
                if off < cursor {
                    continue;
                }
                if off > cursor {
                    let gap = off - cursor;
                    body_parts.push(format!("unsigned char _pad_{cursor:x}[{gap}];"));
                }
                let ident = if used_names.insert(base_ident.clone()) {
                    base_ident
                } else {
                    let dedup = format!("{base_ident}_{off:x}");
                    used_names.insert(dedup.clone());
                    dedup
                };
                body_parts.push(format!("{c_ty} {ident};"));
                cursor = off + sz;
            }
            if !body_parts.is_empty() {
                lines.push(format!(
                    "typedef struct {cname} {{ {} }} {cname};",
                    body_parts.join(" ")
                ));
                struct_c_name = Some(cname);
            }
        }
    }

    // 2. Retype `a0` (`this`) to `<Struct> *` without locking the remaining inferred parameters.
    if let Some(ref cname) = struct_c_name {
        lines.push(format!("type a0 {cname} *"));
    }

    // 3. Verified non-target callee bounds + pure-C prototypes (`function` BEFORE `prototype`!).
    let mut sorted_callees: Vec<&KunaCalleeProto> = input
        .callee_protos
        .iter()
        .filter(|c| c.bytes > 0 && !target_set.contains(&c.address))
        .collect();
    sorted_callees.sort_by_key(|c| c.address);
    sorted_callees.dedup_by_key(|c| c.address);
    for callee in sorted_callees {
        let Some(proto) = pure_c_prototype(callee.address, &callee.cpp_signature) else {
            continue;
        };
        let end = callee.address.saturating_add(callee.bytes);
        lines.push(format!(
            "function {:#x}-{:#x}=FUN_{:x}",
            callee.address, end, callee.address
        ));
        lines.push(format!("prototype {:#x} {proto}", callee.address));
    }

    let text = if lines.is_empty() {
        String::new()
    } else {
        format!("{}\n", lines.join("\n"))
    };
    let sha256 = sha256_hex(text.as_bytes());
    KunaAssertions { text, sha256 }
}
