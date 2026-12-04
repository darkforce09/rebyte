//! Safe zero-token header stub patching and cross-unit dependent verification for member-function
//! clones (replaces exact `void FUN_14...();` stubs or inserts missing member declarations before
//! the class closing `};`, never altering virtual or non-stub signatures).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::super::GeneratedFn;
use super::render_block::mentions_symbol;
use crate::engines::ghidra_data;
use crate::systems::verify::unit_check as judge;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn boundary_before(bytes: &[u8], pos: usize) -> bool {
    pos == 0 || !is_ident_byte(bytes[pos - 1])
}

/// Replaces C/C++ comment and string/char literal bytes with ASCII spaces so structural scans
/// preserve exact byte offsets without false hits inside comments or literals.
fn mask_comments_and_strings(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut out = bytes.to_vec();
    let mut i = 0;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                out[i] = b' ';
                i += 1;
            }
        } else if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            out[i] = b' ';
            out[i + 1] = b' ';
            i += 2;
            while i < bytes.len() {
                if i + 1 < bytes.len() && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    out[i] = b' ';
                    out[i + 1] = b' ';
                    i += 2;
                    break;
                }
                if bytes[i] != b'\n' {
                    out[i] = b' ';
                }
                i += 1;
            }
        } else if bytes[i] == b'"' || bytes[i] == b'\'' {
            let q = bytes[i];
            out[i] = b' ';
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    out[i] = b' ';
                    if bytes[i + 1] != b'\n' {
                        out[i + 1] = b' ';
                    }
                    i += 2;
                    continue;
                }
                let end = bytes[i] == q;
                if bytes[i] != b'\n' {
                    out[i] = b' ';
                }
                i += 1;
                if end {
                    break;
                }
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Returns `true` when `header` either already mentions `FUN_<address>` or defines
/// `class/struct <class_ident> { ... };` where a member declaration can be inserted.
pub(in super::super) fn can_patch_or_use_member_header(
    header: &str,
    class_ident: &str,
    address: u64,
) -> bool {
    let fn_name = format!("FUN_{address:x}");
    mentions_symbol(header, &fn_name) || find_class_close_brace(header, class_ident).is_some()
}

/// Derives a member declaration (`RetType FUN_<addr>(Params...);`) from an instantiated out-of-line
/// member definition `RetType Class::FUN_<addr>(Params...) { ... }`.
pub(in super::super) fn extract_member_decl_from_body(
    body: &str,
    class_ident: &str,
    address: u64,
) -> Option<String> {
    let masked = mask_comments_and_strings(body);
    let masked_str = String::from_utf8_lossy(&masked);
    let marker = format!("{class_ident}::FUN_{address:x}");
    let bytes = body.as_bytes();
    let mut from = 0;
    let mut marker_pos = None;
    while let Some(rel) = masked_str[from..].find(&marker) {
        let pos = from + rel;
        let end = pos + marker.len();
        from = end;
        if boundary_before(bytes, pos) && masked_str[end..].trim_start().starts_with('(') {
            marker_pos = Some(pos);
            break;
        }
    }
    let pos = marker_pos?;
    let after_marker = pos + marker.len();
    let open_paren = after_marker + masked_str[after_marker..].find('(')?;
    let mut pdepth = 0usize;
    let mut close_paren = None;
    for (idx, &b) in masked[open_paren..].iter().enumerate() {
        if b == b'(' {
            pdepth += 1;
        } else if b == b')' {
            pdepth -= 1;
            if pdepth == 0 {
                close_paren = Some(open_paren + idx);
                break;
            }
        }
    }
    let close_paren = close_paren?;
    let after_close = close_paren + 1;
    let brace_rel = masked_str[after_close..].find('{')?;
    let quals_raw = body[after_close..after_close + brace_rel].trim();
    if quals_raw.contains(';') || quals_raw.contains(':') {
        return None;
    }

    // Collect return type tokens directly preceding `Class::FUN_<addr>` (stopping at `;`, `{`, `}`, `#`).
    let mut ret_start = pos;
    let mut newlines = 0usize;
    while ret_start > 0 {
        let prev = masked[ret_start - 1];
        if matches!(prev, b';' | b'{' | b'}' | b'#') {
            break;
        }
        if prev == b'\n' {
            newlines += 1;
            if newlines > 2 {
                break;
            }
            let line_tail = masked_str[ret_start..pos].trim();
            if !line_tail.is_empty() && masked_str[..ret_start - 1].trim_end().ends_with('\n') {
                break;
            }
        }
        ret_start -= 1;
    }
    let ret_clean = body[ret_start..pos]
        .replace("__declspec(noinline)", "")
        .replace("__forceinline", "")
        .replace("__cdecl", "")
        .replace("__thiscall", "")
        .replace("__fastcall", "")
        .split_whitespace()
        .filter(|tok| *tok != "inline")
        .collect::<Vec<_>>()
        .join(" ");
    if ret_clean.is_empty()
        || ret_clean
            .split_whitespace()
            .any(|t| matches!(t, "virtual" | "friend" | "static"))
    {
        return None;
    }
    let params = body[open_paren..=close_paren]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let quals = quals_raw
        .split_whitespace()
        .filter(|t| *t != "override" && *t != "final")
        .collect::<Vec<_>>()
        .join(" ");
    let suffix = if quals.is_empty() {
        String::new()
    } else {
        format!(" {quals}")
    };
    Some(format!("{ret_clean} FUN_{address:x}{params}{suffix};"))
}

fn find_class_close_brace(header: &str, class_ident: &str) -> Option<(usize, usize, bool)> {
    let masked = mask_comments_and_strings(header);
    let masked_str = String::from_utf8_lossy(&masked);
    let bytes = masked_str.as_bytes();
    let mut depth = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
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
        if depth == 0 && boundary_before(bytes, i) {
            let (kw_len, is_class) = if masked_str[i..].starts_with("class")
                && !bytes.get(i + 5).copied().is_some_and(is_ident_byte)
            {
                (5, true)
            } else if masked_str[i..].starts_with("struct")
                && !bytes.get(i + 6).copied().is_some_and(is_ident_byte)
            {
                (6, false)
            } else {
                i += 1;
                continue;
            };
            let mut p = i + kw_len;
            while p < bytes.len() && bytes[p].is_ascii_whitespace() {
                p += 1;
            }
            let id_start = p;
            while p < bytes.len() && is_ident_byte(bytes[p]) {
                p += 1;
            }
            if &masked_str[id_start..p] == class_ident {
                while p < bytes.len() && bytes[p] != b'{' && bytes[p] != b';' {
                    p += 1;
                }
                if p < bytes.len() && bytes[p] == b'{' {
                    let open = p;
                    let mut cdepth = 1usize;
                    p += 1;
                    while p < bytes.len() && cdepth > 0 {
                        if bytes[p] == b'{' {
                            cdepth += 1;
                        } else if bytes[p] == b'}' {
                            cdepth -= 1;
                        }
                        if cdepth == 0 {
                            return Some((open, p, is_class));
                        }
                        p += 1;
                    }
                }
            }
        }
        i += 1;
    }
    None
}

/// Replaces an exact auto-generated stub `void FUN_<addr>();` (standalone or on a packed single
/// line like `GameValue.h`) with `decl`, or inserts `decl` before `class_ident`'s closing `};`
/// when `FUN_<addr>` is undeclared. Returns `None` if no change is needed or if `FUN_<addr>`
/// already has a virtual or non-stub declaration (never clobbers existing custom signatures).
pub(in super::super) fn patch_member_header_decl(
    header: &str,
    class_ident: &str,
    address: u64,
    decl: &str,
) -> Option<String> {
    let decl_trimmed = decl.trim();
    if decl_trimmed.is_empty() {
        return None;
    }
    let fn_name = format!("FUN_{address:x}");
    let masked = mask_comments_and_strings(header);
    let masked_str = String::from_utf8_lossy(&masked);
    let bytes = masked_str.as_bytes();

    // Locate any existing mention of `FUN_<addr>` inside the header.
    let mut existing_pos = None;
    let mut from = 0;
    while let Some(rel) = masked_str[from..].find(&fn_name) {
        let pos = from + rel;
        let end = pos + fn_name.len();
        from = end;
        if boundary_before(bytes, pos) && !bytes.get(end).copied().is_some_and(is_ident_byte) {
            existing_pos = Some(pos);
            break;
        }
    }

    if let Some(pos) = existing_pos {
        // Only patch exact `void FUN_<addr>();` / `void FUN_<addr>(void);` stubs.
        let stmt_start = masked_str[..pos]
            .rfind([';', '{', '}'])
            .map_or(0, |p| p + 1);
        let stmt_start = masked_str[stmt_start..pos]
            .rfind(':')
            .map_or(stmt_start, |p| stmt_start + p + 1);
        let prefix_slice = &masked_str[stmt_start..pos];
        let prefix_trimmed = prefix_slice.trim();
        if prefix_trimmed != "void" {
            return None;
        }
        let void_offset = stmt_start + prefix_slice.find("void")?;
        let after_fn = &masked_str[pos + fn_name.len()..];
        let semi_rel = after_fn.find(';')?;
        let tail = after_fn[..semi_rel].trim();
        let tail_compact: String = tail.chars().filter(|c| !c.is_whitespace()).collect();
        if tail_compact != "()" && tail_compact != "(void)" {
            return None;
        }
        let semi_pos = pos + fn_name.len() + semi_rel;
        let existing_norm = header[void_offset..=semi_pos]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let target_norm = decl_trimmed
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if existing_norm == target_norm {
            return None;
        }
        return Some(format!(
            "{}{}{}",
            &header[..void_offset],
            decl_trimmed,
            &header[semi_pos + 1..]
        ));
    }

    // Absent from header: insert cleanly right before `class_ident`'s closing `};`.
    let (open, close, is_class) = find_class_close_brace(header, class_ident)?;
    let needs_public = is_class && !masked_str[open..close].contains("public:");
    let insertion = if needs_public {
        format!("public:\n  {decl_trimmed}\n")
    } else {
        format!("  {decl_trimmed}\n")
    };
    let line_start = header[..close].rfind('\n').map_or(0, |nl| nl + 1);
    let (insert_at, prefix_nl) = if header[line_start..close].trim().is_empty() {
        (line_start, "")
    } else {
        (close, "\n")
    };
    Some(format!(
        "{}{}{}{}",
        &header[..insert_at],
        prefix_nl,
        insertion,
        &header[insert_at..]
    ))
}

/// Attempts to derive and apply a safe member-header stub patch for one generated function.
pub(super) fn maybe_patch_member_header(
    unit: &recipe::UnitFile,
    header: &str,
    address: u64,
    body: &str,
) -> Option<String> {
    if unit.free() || header.is_empty() {
        return None;
    }
    let class_ident = ghidra_data::identifier(&unit.name);
    if class_ident.is_empty() {
        return None;
    }
    let decl = extract_member_decl_from_body(body, &class_ident, address)?;
    patch_member_header_decl(header, &class_ident, address, &decl)
}

/// Applies member-header stub patches for every block in `blocks` on top of `base_header`,
/// returning `Some(patched)` only when at least one stub/missing declaration was patched.
pub(super) fn build_patched_header_for_blocks(
    unit: &recipe::UnitFile,
    base_header: &str,
    blocks: &[(u64, u64, GeneratedFn)],
) -> Option<String> {
    if unit.free() || base_header.is_empty() {
        return None;
    }
    let mut current = base_header.to_string();
    let mut changed = false;
    for (addr, _, generated) in blocks {
        if let Some(next) = maybe_patch_member_header(unit, &current, *addr, &generated.body) {
            current = next;
            changed = true;
        }
    }
    changed.then_some(current)
}

/// Writes `header_text` to `inc_root/<area>/<stem>.h` and returns include paths shadowing both
/// `#include "<stem>.h"` and `#include "<area>/<stem>.h"`.
pub(super) fn stage_trial_header(
    unit: &recipe::UnitFile,
    inc_root: &Path,
    header_text: &str,
) -> Result<Vec<PathBuf>, crate::Error> {
    let area_dir = inc_root.join(&unit.area);
    std::fs::create_dir_all(&area_dir).map_err(|source| crate::Error::Io {
        op: "creating",
        path: area_dir.clone(),
        source,
    })?;
    let trial_header = area_dir.join(format!("{}.h", unit.stem));
    std::fs::write(&trial_header, header_text).map_err(|source| crate::Error::Io {
        op: "writing",
        path: trial_header,
        source,
    })?;
    Ok(vec![area_dir, inc_root.to_path_buf()])
}

/// Re-compiles any external unit `.cpp` in `edited_area` that `#include`s the patched header,
/// returning `Ok(true)` if all dependent units continue to build cleanly.
pub(super) fn verify_header_dependents(
    root: &Path,
    edited_area: &str,
    edited_stem: &str,
    includes: &[PathBuf],
    tag: &str,
) -> Result<bool, crate::Error> {
    let area_src = paths::engine_src_dir(root).join(edited_area);
    let Ok(entries) = std::fs::read_dir(&area_src) else {
        return Ok(true);
    };
    let full_needle = format!("\"{edited_area}/{edited_stem}.h\"");
    let short_needle = format!("\"{edited_stem}.h\"");
    let mut seen = BTreeSet::new();
    let mut deps = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("cpp") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if stem == edited_stem || !seen.insert(stem.to_string()) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        if text.lines().any(|line| {
            let trimmed = line.trim();
            trimmed.starts_with("#include")
                && (trimmed.contains(&full_needle) || trimmed.contains(&short_needle))
        }) {
            deps.push((stem.to_string(), path));
        }
    }
    deps.sort_by(|a, b| a.0.cmp(&b.0));
    for (dep_stem, dep_src) in deps {
        let Ok(dep_unit) = recipe::load_unit(edited_area, &dep_stem) else {
            continue;
        };
        let has_settled = dep_unit.rows.iter().any(|r| {
            matches!(
                r.state,
                recipe::FunctionState::Identical
                    | recipe::FunctionState::Equivalent
                    | recipe::FunctionState::Generated
            )
        });
        if !has_settled {
            continue;
        }
        let obj_tag = format!("l0hdrdep_{dep_stem}_{tag}");
        if judge::compile_object(&dep_unit, &dep_src, includes, Some(&obj_tag))?.is_err() {
            return Ok(false);
        }
    }
    Ok(true)
}
