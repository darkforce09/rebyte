//! Same-TU `extern` overload / arity clash guard and Law-2-safe same-arity reconciler.
//!
//! Catches the C++ overload loophole where an earlier accepted section declares
//! `extern void FUN_14...(void*);` and a later candidate defines `void FUN_14...(void*, int)`
//! (which MSVC compiles cleanly as two unrelated C++ overloads with distinct mangled names).

use std::collections::HashMap;

use super::text_scan::{boundary_before, mask_comments_and_strings};
use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::signature::Signature;

/// Classification of a same-TU `FUN_14...` C++ overload clash inside a compiled unit COFF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExternClash {
    /// Arity mismatch or multiple conflicting definitions — must be rejected with model feedback.
    HardClash { address: u64, message: String },
    /// Same argument count on `target_address`, where an earlier `extern` declaration in
    /// `raw_source` uses slightly different parameter/return types (e.g. `void*` vs `MyStruct*`)
    /// and can be tested in a zero-token scratch trial with full sibling re-verification.
    Reconcilable {
        address: u64,
        stale_extern: String,
        replacement_extern: String,
        message: String,
    },
}

/// Inspects a compiled COFF object and full TU source for duplicate C++ overloads on any
/// `FUN_14...` symbol. Returns `None` when every `FUN_14...` symbol in the TU has one unique
/// signature.
pub fn inspect_same_tu_extern_clash(
    coff: &ObjectFile,
    source_text: &str,
    target_address: u64,
    undecorated: &HashMap<String, String>,
) -> Option<ExternClash> {
    let clashes = coff.conflicting_fun_overloads();
    if clashes.is_empty() {
        return None;
    }

    // Check clashes on `target_address` first; otherwise only attribute a clash on another
    // `FUN_14...` address when the candidate's own section actually mentions that symbol (never
    // blame an unrelated candidate for a pre-existing sibling-vs-sibling clash already in the TU).
    let candidate_body = extract_target_section(source_text, target_address);
    let (clash_addr, syms) = clashes
        .iter()
        .find(|(addr, _)| *addr == target_address)
        .or_else(|| {
            clashes.iter().find(|(addr, _)| {
                let sym = format!("FUN_{addr:x}");
                super::text_scan::contains_whole_word(candidate_body, &sym)
            })
        })?;

    let rendered_sigs: Vec<String> = syms
        .iter()
        .map(|s| undecorated.get(s).cloned().unwrap_or_else(|| s.clone()))
        .collect();

    let message = format!(
        "Same-TU C++ overload clash on `FUN_{clash_addr:x}`: this translation unit contains {} conflicting signatures for the same game address:\n{}\n\
         Every `extern` declaration and definition of `FUN_{clash_addr:x}` in the same `.cpp` must have the exact same C++ signature and arity.",
        syms.len(),
        rendered_sigs
            .iter()
            .map(|s| format!("- `{s}`"))
            .collect::<Vec<_>>()
            .join("\n")
    );

    if syms.len() == 2 {
        let plan = if *clash_addr == target_address {
            try_plan_same_arity_reconcile(coff, source_text, target_address, syms, undecorated)
        } else {
            try_plan_callee_extern_align(
                coff,
                source_text,
                candidate_body,
                target_address,
                *clash_addr,
                syms,
                undecorated,
            )
        };
        if let Some((stale_extern, replacement_extern)) = plan {
            return Some(ExternClash::Reconcilable {
                address: *clash_addr,
                stale_extern,
                replacement_extern,
                message,
            });
        }
    }

    Some(ExternClash::HardClash {
        address: *clash_addr,
        message,
    })
}

/// Returns `true` when `clash` is an unfixable `HardClash` on `target_address` caused by an
/// earlier accepted section outside `// ---- 0x<target_address>` already declaring or defining
/// `FUN_<target_address>` with an incompatible arity or calling convention (e.g. free `extern`
/// vs class member). Retrying or escalating the model cannot edit earlier `.cpp` sections.
pub fn is_unfixable_target_hard_clash(
    clash: &ExternClash,
    source_text: &str,
    target_address: u64,
) -> bool {
    let ExternClash::HardClash { address, .. } = clash else {
        return false;
    };
    if *address != target_address {
        return false;
    }
    let Some(outside) = source_outside_target_section(source_text, target_address) else {
        return false;
    };
    let needle = format!("FUN_{target_address:x}");
    find_top_level_decl_line(&outside, &needle).is_some()
        || find_definition_signature(&outside, &needle).is_some()
}

/// Applies a planned [`ExternClash::Reconcilable`] rewrite without mutating unrelated accepted
/// sections:
/// - When `address == target_address`, rewrites the stale earlier `extern`/prototype in
///   `source_text` and returns `(reconciled_source, None)`.
/// - When `address != target_address` (callee `extern` inside the candidate section), rewrites
///   only the candidate's section and `code`, returning `(reconciled_source, Some(new_code))`.
pub fn apply_reconcile(
    source_text: &str,
    code: &str,
    target_address: u64,
    clash: &ExternClash,
) -> Option<(String, Option<String>)> {
    let ExternClash::Reconcilable {
        address,
        stale_extern,
        replacement_extern,
        ..
    } = clash
    else {
        return None;
    };
    if *address == target_address {
        let rec_src = rewrite_stale_extern(source_text, stale_extern, replacement_extern)?;
        return Some((rec_src, None));
    }
    let new_code = rewrite_stale_extern(code, stale_extern, replacement_extern)?;
    let rec_src =
        if let Some((start, end)) = find_target_section_bounds(source_text, target_address) {
            let updated_section =
                rewrite_stale_extern(&source_text[start..end], stale_extern, replacement_extern)?;
            format!(
                "{}{}{}",
                &source_text[..start],
                updated_section,
                &source_text[end..]
            )
        } else {
            rewrite_stale_extern(source_text, stale_extern, replacement_extern)?
        };
    Some((rec_src, Some(new_code)))
}

fn find_target_section_bounds(source_text: &str, target_address: u64) -> Option<(usize, usize)> {
    let marker = format!("// ---- {target_address:#x}");
    let mut offset = 0;
    let mut start = None;
    for line in source_text.split_inclusive('\n') {
        let trimmed = line.trim();
        if let Some(s) = start {
            if trimmed.starts_with("// ---- 0x") {
                return Some((s, offset));
            }
        } else if let Some(rest) = trimmed.strip_prefix(&marker)
            && (rest.is_empty() || rest.starts_with(char::is_whitespace))
        {
            start = Some(offset);
        }
        offset += line.len();
    }
    start.map(|s| (s, source_text.len()))
}

/// Returns the slice of `source_text` belonging to `// ---- 0x<target_address>`, or the whole
/// `source_text` when section markers are absent (e.g. standalone unit tests or single-fn drafts).
fn extract_target_section(source_text: &str, target_address: u64) -> &str {
    let Some((start, end)) = find_target_section_bounds(source_text, target_address) else {
        return source_text;
    };
    let slice = &source_text[start..end];
    match slice.find('\n') {
        Some(nl) => &slice[nl + 1..],
        None => "",
    }
}

/// Returns `source_text` with the `// ---- 0x<target_address>` section removed, or `None` when
/// no section marker for `target_address` is present.
fn source_outside_target_section(source_text: &str, target_address: u64) -> Option<String> {
    let (start, end) = find_target_section_bounds(source_text, target_address)?;
    let mut out = String::with_capacity(source_text.len() - (end - start));
    out.push_str(&source_text[..start]);
    out.push_str(&source_text[end..]);
    Some(out)
}

/// Rewrites exact occurrences of `stale_extern` (in sections outside `target_address`) to
/// `replacement_extern`, returning `None` if no earlier `extern` line changed.
pub fn rewrite_stale_extern(
    source_text: &str,
    stale_extern: &str,
    replacement_extern: &str,
) -> Option<String> {
    if stale_extern.trim().is_empty() || stale_extern.trim() == replacement_extern.trim() {
        return None;
    }
    let mut changed = false;
    let mut out = Vec::new();
    for line in source_text.lines() {
        if line.trim() == stale_extern.trim() {
            let lead = line.len() - line.trim_start().len();
            out.push(format!("{}{}", &line[..lead], replacement_extern.trim()));
            changed = true;
        } else {
            out.push(line.to_string());
        }
    }
    if !changed {
        return None;
    }
    let mut joined = out.join("\n");
    if source_text.ends_with('\n') {
        joined.push('\n');
    }
    Some(joined)
}

/// Checks whether two clashing COFF symbols consist of one defined free function and one
/// undefined `extern` free function with identical Win64 ABI argument/return slot counts,
/// kinds, and bit widths.
fn has_compatible_same_arity_pair(
    coff: &ObjectFile,
    syms: &[String],
    undecorated: &HashMap<String, String>,
) -> bool {
    let mut defined_sym: Option<&str> = None;
    let mut extern_sym: Option<&str> = None;
    for name in syms {
        let Some(sym) = coff
            .symbols
            .iter()
            .flatten()
            .find(|s| s.name == *name && s.storage == 2)
        else {
            return false;
        };
        if sym.section > 0 {
            if defined_sym.is_some() {
                return false;
            }
            defined_sym = Some(name.as_str());
        } else if sym.section == 0 {
            if extern_sym.is_some() {
                return false;
            }
            extern_sym = Some(name.as_str());
        }
    }
    let (Some(def_name), Some(ext_name)) = (defined_sym, extern_sym) else {
        return false;
    };
    let (Some(def_decl), Some(ext_decl)) = (undecorated.get(def_name), undecorated.get(ext_name))
    else {
        return false;
    };
    let (Some(def_sig), Some(ext_sig)) = (Signature::parse(def_decl), Signature::parse(ext_decl))
    else {
        return false;
    };
    if def_sig.is_member() || ext_sig.is_member() {
        return false;
    }
    if def_sig.slots.len() != ext_sig.slots.len() || def_sig.result.kind != ext_sig.result.kind {
        return false;
    }
    !def_sig
        .slots
        .iter()
        .zip(&ext_sig.slots)
        .any(|(a, b)| a.kind != b.kind || a.bits != b.bits)
}

/// Checks whether a clash on `target_address` consists of one defined symbol and one undefined
/// `extern` symbol with identical Win64 ABI slot shapes, returning `(stale_extern, replacement)`.
fn try_plan_same_arity_reconcile(
    coff: &ObjectFile,
    source_text: &str,
    target_address: u64,
    syms: &[String],
    undecorated: &HashMap<String, String>,
) -> Option<(String, String)> {
    if !has_compatible_same_arity_pair(coff, syms, undecorated) {
        return None;
    }
    let needle = format!("FUN_{target_address:x}");
    let stale_extern = find_top_level_decl_line(source_text, &needle)?;
    let def_header = find_definition_signature(source_text, &needle)?;
    let replacement = format!("extern {def_header};");
    if replacement.trim() == stale_extern.trim() {
        return None;
    }
    Some((stale_extern, replacement))
}

/// Checks whether a same-arity clash on a callee (`clash_addr != target_address`) comes from
/// the candidate declaring a slightly different pointer type for an already-defined TU sibling.
/// Plans aligning the candidate's `extern`/prototype to the existing TU definition signature.
fn try_plan_callee_extern_align(
    coff: &ObjectFile,
    source_text: &str,
    candidate_body: &str,
    target_address: u64,
    clash_addr: u64,
    syms: &[String],
    undecorated: &HashMap<String, String>,
) -> Option<(String, String)> {
    if !has_compatible_same_arity_pair(coff, syms, undecorated) {
        return None;
    }
    let outside = source_outside_target_section(source_text, target_address)?;
    let needle = format!("FUN_{clash_addr:x}");
    let stale_extern = find_top_level_decl_line(candidate_body, &needle)?;
    let def_header = find_definition_signature(&outside, &needle)?;
    let replacement = format!("extern {def_header};");
    if replacement.trim() == stale_extern.trim() {
        return None;
    }
    Some((stale_extern, replacement))
}

fn find_top_level_decl_line(source_text: &str, needle: &str) -> Option<String> {
    let masked_bytes = mask_comments_and_strings(source_text);
    let masked = String::from_utf8_lossy(&masked_bytes);
    let mut brace_depth = 0i32;
    for (orig_line, masked_line) in source_text.lines().zip(masked.lines()) {
        let trimmed = masked_line.trim();
        let opens = trimmed.bytes().filter(|&b| b == b'{').count() as i32;
        let closes = trimmed.bytes().filter(|&b| b == b'}').count() as i32;
        if brace_depth == 0
            && opens == 0
            && closes == 0
            && trimmed.ends_with(';')
            && !trimmed.starts_with("typedef ")
            && !trimmed.starts_with("using ")
            && !trimmed.starts_with('#')
            && contains_fn_call_token(trimmed, needle)
        {
            return Some(orig_line.trim().to_string());
        }
        brace_depth = (brace_depth + opens - closes).max(0);
    }
    None
}

fn find_definition_signature(source_text: &str, needle: &str) -> Option<String> {
    let masked_bytes = mask_comments_and_strings(source_text);
    let masked = String::from_utf8_lossy(&masked_bytes);
    let orig_lines: Vec<&str> = source_text.lines().collect();
    let masked_lines: Vec<&str> = masked.lines().collect();
    let mut brace_depth = 0i32;
    for (idx, mline) in masked_lines.iter().enumerate() {
        let trimmed = mline.trim();
        let opens = trimmed.bytes().filter(|&b| b == b'{').count() as i32;
        let closes = trimmed.bytes().filter(|&b| b == b'}').count() as i32;
        if brace_depth == 0
            && !trimmed.starts_with("extern ")
            && !trimmed.ends_with(';')
            && contains_fn_call_token(trimmed, needle)
        {
            // Collect up to 2 lines back if return type sits on the preceding line.
            let mut start = idx;
            while start > 0 {
                let prev = masked_lines[start - 1].trim();
                if prev.is_empty()
                    || prev.ends_with(';')
                    || prev.ends_with('{')
                    || prev.ends_with('}')
                    || prev.starts_with('#')
                {
                    break;
                }
                start -= 1;
                if idx - start >= 2 {
                    break;
                }
            }
            let joined = orig_lines[start..=idx]
                .iter()
                .map(|l| l.trim())
                .collect::<Vec<_>>()
                .join(" ");
            let header = joined.split('{').next().unwrap_or("").trim();
            let cleaned = header
                .replace("__declspec(noinline)", "")
                .replace("__forceinline", "")
                .replace("inline ", "")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if !cleaned.is_empty() && cleaned.contains(needle) && cleaned.ends_with(')') {
                return Some(cleaned);
            }
        }
        brace_depth = (brace_depth + opens - closes).max(0);
    }
    None
}

fn contains_fn_call_token(line: &str, needle: &str) -> bool {
    let bytes = line.as_bytes();
    let mut from = 0;
    while let Some(rel) = line[from..].find(needle) {
        let pos = from + rel;
        let after = pos + needle.len();
        if boundary_before(bytes, pos) && line[after..].trim_start().starts_with('(') {
            return true;
        }
        from = after;
    }
    false
}
