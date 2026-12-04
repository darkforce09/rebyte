//! Read-only binary, Ghidra pseudo-C, and sandboxed source inspection tools for agent sessions.

use std::path::{Component, Path};

use super::tool_call::{MAX_DATA_BYTES, MAX_DISASM_BYTES, MAX_PSEUDO_CHARS, MAX_READ_LINES};
use crate::engines::binary::disasm;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::ghidra_data;
use rebyte_core::number_text;

/// Resolves the target virtual address for a `disasm` call.
pub(super) fn disasm_target_address(
    fn_address: u64,
    address: Option<u64>,
    offset: Option<i64>,
) -> u64 {
    match (address, offset) {
        (Some(addr), _) => addr,
        (None, Some(off)) => {
            if off >= 0 {
                fn_address.wrapping_add(off as u64)
            } else {
                fn_address.wrapping_sub(off.unsigned_abs())
            }
        }
        (None, None) => fn_address,
    }
}

/// Disassembles a window of the orig executable plus referenced data descriptions.
pub fn tool_disasm(
    image: &OrigImage,
    fn_address: u64,
    address: Option<u64>,
    offset: Option<i64>,
    bytes: usize,
) -> String {
    let target = disasm_target_address(fn_address, address, offset);
    let len = bytes.clamp(1, MAX_DISASM_BYTES);
    if image.section_of(target).is_none() {
        return format!("`disasm`: {target:#x} is outside the executable image.");
    }
    match disasm::listing(image, target, len) {
        Ok((listing, refs)) => {
            let mut out = format!("Disassembly at {target:#x} ({len} B):\n```\n{listing}\n```");
            if !refs.is_empty() {
                let data = disasm::describe_data(image, &refs);
                if !data.trim().is_empty() && data.trim() != "(none)" {
                    out.push_str(&format!("\nReferenced data:\n{data}"));
                }
            }
            out
        }
        Err(err) => format!("`disasm` failed at {target:#x}: {err}"),
    }
}

/// Inspects raw bytes, typed scalar interpretations, and ASCII preview at `address`.
pub fn tool_data(image: &OrigImage, address: u64, bytes: usize) -> String {
    let Some(section) = image.section_of(address) else {
        return format!("`data`: {address:#x} is outside the executable image.");
    };
    let len = bytes.clamp(1, MAX_DATA_BYTES);
    let perms = if section.writable {
        "writable"
    } else {
        "read-only"
    };
    let buf = image.read(address, len);
    let mut lines = vec![format!(
        "Data at {address:#x} ({len} B, {perms} section {:#x}..{:#x}):",
        section.start,
        section.start + section.size
    )];
    let mut interpretations = Vec::new();
    if buf.len() >= 4 {
        let u32_val = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
        let i32_val = i32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
        let f32_val = f32::from_bits(u32_val);
        interpretations.push(format!(
            "u32={u32_val:#010x} ({i32_val}) f32={}",
            number_text::float_repr(f32_val as f64)
        ));
    }
    if buf.len() >= 8 {
        let u64_val = u64::from_le_bytes([
            buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7],
        ]);
        let f64_val = f64::from_bits(u64_val);
        interpretations.push(format!(
            "u64={u64_val:#018x} f64={}",
            number_text::float_repr(f64_val)
        ));
    }
    if !interpretations.is_empty() {
        lines.push(format!("  @+0: {}", interpretations.join(" | ")));
    }
    let nul_pos = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    if nul_pos >= 3 && buf[..nul_pos].iter().all(|&b| (0x20..=0x7e).contains(&b)) {
        let preview = String::from_utf8_lossy(&buf[..nul_pos.min(120)]);
        lines.push(format!("  cstr: \"{preview}\""));
    }
    lines.push("```".to_string());
    for (row_idx, chunk) in buf.chunks(16).enumerate() {
        let va = address + (row_idx * 16) as u64;
        let hex: Vec<String> = chunk.iter().map(|b| format!("{b:02x}")).collect();
        let ascii: String = chunk
            .iter()
            .map(|&b| {
                if (0x20..=0x7e).contains(&b) {
                    b as char
                } else {
                    '.'
                }
            })
            .collect();
        lines.push(format!("{va:x}: {:<47}  |{ascii}|", hex.join(" ")));
    }
    lines.push("```".to_string());
    lines.join("\n")
}

/// Fetches Ghidra pseudo-C for `address` (clamped for prompt safety).
pub(in crate::systems::agent_session) fn tool_pseudo(address: u64) -> String {
    match ghidra_data::pseudo_c(address) {
        Ok(body) if body.trim().is_empty() => {
            format!("`pseudo`: no Ghidra decompilation available for {address:#x}.")
        }
        Ok(body) => {
            let truncated = if body.chars().count() > MAX_PSEUDO_CHARS {
                format!(
                    "{}\n// ... (truncated at {MAX_PSEUDO_CHARS} chars)",
                    number_text::head(&body, MAX_PSEUDO_CHARS)
                )
            } else {
                body
            };
            format!("Pseudo-C for {address:#x}:\n```c\n{truncated}\n```")
        }
        Err(err) => format!("`pseudo` failed for {address:#x}: {err}"),
    }
}

/// Sandboxed reader restricted strictly to files under `<root>/include/` and `<root>/src/`.
pub fn tool_read_file(root: &Path, rel_path: &str, start_line: usize, end_line: usize) -> String {
    let clean = rel_path
        .trim()
        .replace('\\', "/")
        .trim_start_matches("./")
        .to_string();
    if clean.is_empty() || clean.starts_with('/') {
        return "`read_file`: path must be relative to the repository under `include/` or `src/`."
            .to_string();
    }
    let rel = Path::new(&clean);
    if rel.components().any(|c| {
        matches!(
            c,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return format!("`read_file`: `{rel_path}` rejected (path traversal is not allowed).");
    }
    let stripped = clean.strip_prefix("engine/").unwrap_or(&clean);
    let allowed_root = if stripped.starts_with("include/") {
        rebyte_core::workspace::engine_include_dir(root)
    } else if stripped.starts_with("src/") {
        rebyte_core::workspace::engine_src_dir(root)
    } else {
        return format!(
            "`read_file`: `{rel_path}` rejected (only files under `include/` or `src/` may be read)."
        );
    };
    let candidate = rebyte_core::workspace::resolve_engine_path(root, &clean);
    if !candidate.is_file() {
        return format!("`read_file`: `{clean}` does not exist.");
    }
    let Ok(canon_allowed) = std::fs::canonicalize(&allowed_root) else {
        return format!("`read_file`: `{clean}` cannot be resolved.");
    };
    let Ok(canon_target) = std::fs::canonicalize(&candidate) else {
        return format!("`read_file`: `{clean}` cannot be resolved.");
    };
    if !canon_target.starts_with(&canon_allowed) {
        return format!("`read_file`: `{rel_path}` escapes `include/` or `src/`.");
    }
    let Ok(text) = std::fs::read_to_string(&canon_target) else {
        return format!("`read_file`: failed to read `{clean}`.");
    };
    let all_lines: Vec<&str> = text.lines().collect();
    let total = all_lines.len();
    if total == 0 {
        return format!("`{clean}` is empty (0 lines).");
    }
    let start = start_line.clamp(1, total);
    let capped_end = end_line
        .min(start.saturating_add(MAX_READ_LINES - 1))
        .min(total)
        .max(start);
    let mut out = vec![format!("`{clean}` lines {start}-{capped_end} of {total}:")];
    out.push("```cpp".to_string());
    for (idx, line) in all_lines[start - 1..capped_end].iter().enumerate() {
        out.push(format!("{:>4}: {line}", start + idx));
    }
    out.push("```".to_string());
    if capped_end < total {
        out.push(format!(
            "(Use `read_file` with `start_line: {}` to continue.)",
            capped_end + 1
        ));
    }
    out.join("\n")
}
