//! Deterministic zero-token pre-compile sanitizer and one-shot `no-build` micro-repair.
//!
//! Catches the top mechanical MSVC 14.43 compile errors (`C2065`, `C3861`, `C2371`, `C2040`,
//! `C2660` placement new, `C3668` invalid `override`, leftover Ghidra pseudo-types, `static` on
//! the target symbol) locally before spending an extra LLM round-trip.

use std::collections::BTreeSet;

use super::auto_repair_rules::{hoist_local_virtual_structs, is_opaque_pointer_candidate};
use super::text_scan::{boundary_before, mask_comments_and_strings};
use crate::engines::ghidra_data;

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Output of a deterministic one-shot `no-build` micro-repair pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoRepairOutcome {
    pub code: String,
    pub header: Option<String>,
    pub actions: Vec<String>,
}

const GHIDRA_TYPE_MAP: &[(&str, &str)] = &[
    ("undefined8", "unsigned long long"),
    ("undefined4", "unsigned int"),
    ("undefined2", "unsigned short"),
    ("undefined1", "unsigned char"),
    ("ulonglong", "unsigned long long"),
    ("longlong", "long long"),
    ("uchar", "unsigned char"),
    ("ushort", "unsigned short"),
    ("uint", "unsigned int"),
];

const FIXED_WIDTH_TYPEDEFS: &[(&str, &str)] = &[
    ("int8_t", "typedef signed char int8_t;"),
    ("uint8_t", "typedef unsigned char uint8_t;"),
    ("int16_t", "typedef short int16_t;"),
    ("uint16_t", "typedef unsigned short uint16_t;"),
    ("int32_t", "typedef int int32_t;"),
    ("uint32_t", "typedef unsigned int uint32_t;"),
    ("int64_t", "typedef long long int64_t;"),
    ("uint64_t", "typedef unsigned long long uint64_t;"),
    ("size_t", "typedef unsigned long long size_t;"),
    ("uintptr_t", "typedef unsigned long long uintptr_t;"),
    ("intptr_t", "typedef long long intptr_t;"),
    ("ptrdiff_t", "typedef long long ptrdiff_t;"),
];

/// Runs unambiguous pre-compile cleanups on candidate `code` before invoking MSVC:
/// - replaces leftover Ghidra pseudo-types (`undefined8`, `ulonglong`, `uint`, ...)
/// - strips `static ` from the target `FUN_<addr>` definition so the COFF symbol is exported
/// - strips illegal `override` from out-of-line `Class::FUN_<addr>` definitions
pub fn pre_compile_sanitize(code: &str, target_address: u64) -> String {
    if auto_repair_off() || code.is_empty() {
        return code.to_string();
    }
    let replaced = replace_ghidra_pseudo_types(code);
    let needle = format!("FUN_{target_address:x}");
    let mut out_lines: Vec<String> = Vec::with_capacity(replaced.lines().count());
    for line in replaced.lines() {
        let mut updated = line.to_string();
        if contains_target_def_token(&updated, &needle) {
            let trimmed = updated.trim_start();
            if let Some(rest) = trimmed.strip_prefix("static ") {
                let lead = updated.len() - trimmed.len();
                updated = format!("{}{rest}", &updated[..lead]);
            }
            if updated.contains("::") && updated.contains("override") {
                updated = strip_override_keyword(&updated);
            }
        }
        out_lines.push(updated);
    }
    let mut joined = out_lines.join("\n");
    if code.ends_with('\n') && !joined.ends_with('\n') {
        joined.push('\n');
    }
    joined
}

/// Attempts a deterministic, zero-token one-shot repair when MSVC rejects a candidate with
/// mechanical missing-declaration, typedef, placement-new, duplicate-extern, or `C3668` errors.
/// Returns `None` if auto-repair is disabled or no safe repair applies.
pub fn repair_no_build(
    code: &str,
    header: Option<&str>,
    raw_source: &str,
    msvc_errors: &str,
    target_address: u64,
) -> Option<AutoRepairOutcome> {
    if auto_repair_off() || msvc_errors.trim().is_empty() {
        return None;
    }
    let mut actions = Vec::new();
    let mut prepends: Vec<String> = Vec::new();
    let mut seen_prepends: BTreeSet<String> = BTreeSet::new();
    let mut repaired_code = code.to_string();
    let mut repaired_header = header.map(str::to_string);
    let existing_scope = format!("{}\n{}\n{}", raw_source, header.unwrap_or(""), code);

    // 1. Missing fixed-width typedefs (C2065: undeclared identifier 'uint8_t' etc.).
    let undeclared = extract_quoted_idents_for_codes(msvc_errors, &["C2065", "C3861"]);
    for ident in &undeclared {
        if let Some((_, typedef_line)) = FIXED_WIDTH_TYPEDEFS.iter().find(|(k, _)| k == ident)
            && !existing_scope.contains(typedef_line)
            && seen_prepends.insert((*typedef_line).to_string())
        {
            prepends.push((*typedef_line).to_string());
            actions.push(format!("typedef {ident}"));
        }
    }

    // 2. Missing FUN_14... / DAT_14... / PTR_14... extern declarations.
    for ident in &undeclared {
        if let Some(hex) = ident.strip_prefix("FUN_")
            && let Ok(addr) = u64::from_str_radix(hex, 16)
            && addr != target_address
            && let Some(vc) = ghidra_data::lookup_verified_callee(addr)
            && let Some(decl) = vc.extern_decl
            && !existing_scope.contains(&decl)
            && seen_prepends.insert(decl.clone())
        {
            prepends.push(decl);
            actions.push(format!("extern {ident} (verified)"));
        } else if (ident.starts_with("DAT_") || ident.starts_with("PTR_"))
            && ident.len() >= 12
            && ident[4..].bytes().all(|b| b.is_ascii_hexdigit())
        {
            let decl = format!("extern void* {ident};");
            if !has_extern_decl(&existing_scope, ident) && seen_prepends.insert(decl.clone()) {
                prepends.push(decl);
                actions.push(format!("extern {ident}"));
            }
        }
    }

    // 3. Missing placement `operator new` (C2660/C2661 on `new (ptr) T`).
    if (msvc_errors.contains("C2660") || msvc_errors.contains("C2661"))
        && msvc_errors.contains("operator new")
        && !existing_scope.contains("operator new(")
    {
        let decl = "inline void* operator new(unsigned long long, void* p) noexcept { return p; }"
            .to_string();
        if seen_prepends.insert(decl.clone()) {
            prepends.push(decl);
            actions.push("placement operator new".to_string());
        }
    }

    // 4. Conflicting duplicate `extern` redeclaration inside candidate code (C2371 / C2040).
    let conflicting = extract_quoted_idents_for_codes(msvc_errors, &["C2371", "C2040"]);
    if !conflicting.is_empty() {
        let mut stripped_any = false;
        let mut kept = Vec::new();
        for line in repaired_code.lines() {
            let trimmed = line.trim();
            let is_dup_extern = trimmed.starts_with("extern ")
                && trimmed.ends_with(';')
                && conflicting.iter().any(|sym| {
                    contains_symbol_token(trimmed, sym)
                        && (contains_symbol_token(raw_source, sym)
                            || header.is_some_and(|h| contains_symbol_token(h, sym)))
                });
            if is_dup_extern {
                stripped_any = true;
            } else {
                kept.push(line);
            }
        }
        if stripped_any {
            repaired_code = kept.join("\n");
            actions.push(format!(
                "dropped conflicting extern ({})",
                conflicting.join(", ")
            ));
        }
    }

    // 5. Invalid `override` specifier on an edited header method (C3668).
    if msvc_errors.contains("C3668") {
        let needle = format!("FUN_{target_address:x}");
        if let Some(hdr) = repaired_header.as_mut() {
            let mut changed = false;
            let fixed: Vec<String> = hdr
                .lines()
                .map(|line| {
                    if line.contains(&needle) && line.contains("override") {
                        changed = true;
                        strip_override_keyword(line)
                    } else {
                        line.to_string()
                    }
                })
                .collect();
            if changed {
                *hdr = fixed.join("\n") + "\n";
                actions.push("removed invalid header override (C3668)".to_string());
            }
        }
    }

    // 6. Misplaced `[[noreturn]]` attribute on function pointers or non-functions (C3829).
    if msvc_errors.contains("C3829") && repaired_code.contains("[[noreturn]]") {
        repaired_code = repaired_code
            .replace("[[noreturn]] ", "")
            .replace("[[noreturn]]", "");
        actions.push("removed misplaced [[noreturn]] (C3829)".to_string());
    }

    // 7. Missing forward declaration for an opaque struct used only by pointer/ref (C2065).
    for ident in &undeclared {
        if is_opaque_pointer_candidate(&repaired_code, &existing_scope, ident, FIXED_WIDTH_TYPEDEFS)
        {
            let decl = format!("struct {ident};");
            if seen_prepends.insert(decl.clone()) {
                prepends.push(decl);
                actions.push(format!("forward-decl struct {ident}"));
            }
        }
    }

    // 8. Local struct/class with virtual member functions inside function body (C3640):
    //    hoist the local struct definition right above its enclosing function definition.
    if msvc_errors.contains("C3640")
        && let Some((hoisted, names)) =
            hoist_local_virtual_structs(&repaired_code, raw_source, header, msvc_errors)
    {
        repaired_code = hoisted;
        actions.push(format!("hoisted local struct ({})", names.join(", ")));
    }

    if !prepends.is_empty() {
        repaired_code = format!("{}\n{}", prepends.join("\n"), repaired_code);
    }
    if actions.is_empty() {
        return None;
    }
    Some(AutoRepairOutcome {
        code: repaired_code,
        header: repaired_header,
        actions,
    })
}

fn replace_ghidra_pseudo_types(code: &str) -> String {
    let masked = mask_comments_and_strings(code);
    let mut out = String::with_capacity(code.len() + 32);
    let bytes = code.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if masked[i] == bytes[i] && is_ident_byte(bytes[i]) && boundary_before(bytes, i) {
            let prev_non_ws = bytes[..i]
                .iter()
                .rev()
                .find(|b| !b.is_ascii_whitespace())
                .copied();
            let is_member_access = matches!(prev_non_ws, Some(b'.' | b'>' | b':'));
            let mut end = i;
            while end < bytes.len() && is_ident_byte(bytes[end]) {
                end += 1;
            }
            let word = &code[i..end];
            if !is_member_access
                && let Some((_, replacement)) = GHIDRA_TYPE_MAP.iter().find(|(k, _)| *k == word)
            {
                out.push_str(replacement);
                i = end;
                continue;
            }
            out.push_str(word);
            i = end;
        } else {
            let ch = code[i..].chars().next().unwrap_or('\0');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn contains_target_def_token(line: &str, needle: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.starts_with("extern ") || trimmed.ends_with(';') || trimmed.starts_with("//") {
        return false;
    }
    let Some(pos) = line.find(needle) else {
        return false;
    };
    let bytes = line.as_bytes();
    boundary_before(bytes, pos) && line[pos + needle.len()..].trim_start().starts_with('(')
}

fn strip_override_keyword(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < bytes.len() {
        if line[i..].starts_with("override")
            && boundary_before(bytes, i)
            && !bytes.get(i + 8).copied().is_some_and(is_ident_byte)
        {
            i += 8;
            if out.ends_with(' ') && bytes.get(i) == Some(&b' ') {
                i += 1;
            }
            continue;
        }
        let ch = line[i..].chars().next().unwrap_or('\0');
        out.push(ch);
        i += ch.len_utf8();
    }
    out.trim_end().to_string()
}

fn extract_quoted_idents_for_codes(msvc_errors: &str, codes: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for line in msvc_errors.lines() {
        if !codes.iter().any(|c| line.contains(c)) {
            continue;
        }
        let mut rest = line;
        while let Some(open) = rest.find('\'') {
            rest = &rest[open + 1..];
            let Some(close) = rest.find('\'') else {
                break;
            };
            let candidate = rest[..close].trim();
            if !candidate.is_empty()
                && candidate
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_')
                && seen.insert(candidate.to_string())
            {
                out.push(candidate.to_string());
            }
            rest = &rest[close + 1..];
        }
    }
    out
}

fn contains_symbol_token(text: &str, sym: &str) -> bool {
    let bytes = text.as_bytes();
    let mut from = 0;
    while let Some(rel) = text[from..].find(sym) {
        let pos = from + rel;
        let end = pos + sym.len();
        if boundary_before(bytes, pos) && !bytes.get(end).copied().is_some_and(is_ident_byte) {
            return true;
        }
        from = end;
    }
    false
}

fn has_extern_decl(text: &str, sym: &str) -> bool {
    text.lines().any(|line| {
        let trimmed = line.trim();
        trimmed.starts_with("extern ") && contains_symbol_token(trimmed, sym)
    })
}

/// Whether the running ladder turns auto-repair off.
fn auto_repair_off() -> bool {
    !rebyte_core::job_context::stage_switches()
        .checks
        .auto_repair
}
