//! Mechanical unit-source fixups applied to candidate C++ blocks before compiling.

use std::collections::BTreeSet;

use super::text_scan::{boundary_before, mask_comments_and_strings};

/// Prepends `__declspec(noinline)` to the definition of `FUN_<target_address>` in
/// `code` (handling free functions, class member definitions, and two-line return
/// types) when MSVC `/O2` would otherwise inline it into an already-accepted
/// sibling caller in the same `.cpp`. Returns `None` if already marked `noinline`
/// on the target function's signature or no out-of-line definition line was found.
pub fn inject_noinline(code: &str, target_address: u64) -> Option<String> {
    let needle = format!("FUN_{target_address:x}");
    let masked_bytes = mask_comments_and_strings(code);
    let masked = String::from_utf8_lossy(&masked_bytes);
    let lines: Vec<&str> = code.lines().collect();
    let masked_lines: Vec<&str> = masked.lines().collect();
    let mut brace_depth = 0i32;
    let mut match_idx: Option<usize> = None;
    for (idx, masked_line) in masked_lines.iter().enumerate() {
        let trimmed = masked_line.trim();
        let opens = trimmed.bytes().filter(|&b| b == b'{').count() as i32;
        let closes = trimmed.bytes().filter(|&b| b == b'}').count() as i32;
        if brace_depth == 0
            && !trimmed.is_empty()
            && !trimmed.starts_with("extern ")
            && !trimmed.ends_with(';')
        {
            let tbytes = trimmed.as_bytes();
            let mut search_from = 0;
            while let Some(rel) = trimmed[search_from..].find(&needle) {
                let pos = search_from + rel;
                let after_pos = pos + needle.len();
                if boundary_before(tbytes, pos)
                    && trimmed[after_pos..].trim_start().starts_with('(')
                {
                    match_idx = Some(idx);
                    break;
                }
                search_from = after_pos;
            }
            if match_idx.is_some() {
                break;
            }
        }
        brace_depth = (brace_depth + opens - closes).max(0);
    }
    let idx = match_idx?;

    let mut sig_start = idx;
    for prev in (0..idx).rev() {
        let pt = masked_lines[prev].trim();
        if pt.is_empty() {
            continue;
        }
        if pt.ends_with(';')
            || pt.ends_with('{')
            || pt.ends_with('}')
            || pt.ends_with(':')
            || pt.starts_with('#')
        {
            break;
        }
        sig_start = prev;
    }
    if masked_lines[sig_start..=idx]
        .iter()
        .any(|line| line.contains("__declspec(noinline)"))
    {
        return None;
    }

    let mut target_idx = idx;
    let trimmed_match = masked_lines[idx].trim_start();
    // If return type was placed on the preceding line (e.g. `Vector3*\nMan::FUN_...(`),
    // attach `__declspec(noinline)` to that preceding return-type line.
    let no_return_type_on_line = trimmed_match.starts_with(&needle)
        || trimmed_match
            .split_once("::")
            .is_some_and(|(lhs, rhs)| !lhs.contains(' ') && rhs.starts_with(&needle));
    if no_return_type_on_line && idx > 0 {
        for prev in (sig_start..idx).rev() {
            let pt = masked_lines[prev].trim();
            if pt.is_empty() {
                continue;
            }
            target_idx = prev;
            break;
        }
    }
    let mut out_lines: Vec<String> = lines.iter().map(|s| (*s).to_string()).collect();
    let orig = &out_lines[target_idx];
    let lead_ws = orig.len() - orig.trim_start().len();
    out_lines[target_idx] = format!(
        "{}__declspec(noinline) {}",
        &orig[..lead_ws],
        &orig[lead_ws..]
    );
    let mut result = out_lines.join("\n");
    if code.ends_with('\n') {
        result.push('\n');
    }
    Some(result)
}

/// Strips any `// ---- 0x...` section from `code` that re-emits an already-accepted
/// sibling function of the unit, and strips leading `// ---- 0x...` section headers so
/// callers never stack duplicate section banners.
pub fn sanitize_unit_code(code: &str, target_address: u64, settled: &[u64]) -> String {
    let stripped_body = if code.contains("// ---- 0x") && !settled.is_empty() {
        let settled_set: BTreeSet<u64> = settled
            .iter()
            .copied()
            .filter(|addr| *addr != target_address)
            .collect();
        let mut kept = Vec::new();
        let mut skip_section = false;
        for line in code.lines() {
            if let Some(hex) = line.trim().strip_prefix("// ---- 0x") {
                if let Ok(addr) = u64::from_str_radix(hex.trim(), 16) {
                    skip_section = settled_set.contains(&addr);
                    if skip_section {
                        continue;
                    }
                } else {
                    skip_section = false;
                }
            }
            if !skip_section {
                kept.push(line);
            }
        }
        kept.join("\n")
    } else {
        code.to_string()
    };
    rebyte_core::source_sections::strip_leading_section_headers(&stripped_body).to_string()
}
