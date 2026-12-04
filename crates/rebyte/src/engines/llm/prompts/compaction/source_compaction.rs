//! Compacts a unit's `.cpp` source for prompt inclusion while preserving callees and referenced declarations.

use std::collections::BTreeSet;

use crate::engines::llm::model_reply::contains_whole_word;
use rebyte_core::number_text::head;

/// Collects every `FUN_14...`, `DAT_14...`, and `PTR_14...` symbol name referenced
/// by the target function's pseudo-C, disassembly listing, and data references.
pub fn collect_target_symbols(pseudo: &str, listing: &str, references: &[u64]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for &va in references {
        out.insert(format!("DAT_{va:x}"));
        out.insert(format!("PTR_{va:x}"));
        out.insert(format!("FUN_{va:x}"));
    }
    for text in [pseudo, listing] {
        let bytes = text.as_bytes();
        for prefix in ["FUN_14", "DAT_14", "PTR_14"] {
            let mut at = 0usize;
            while let Some(rel) = text[at..].find(prefix) {
                let start = at + rel;
                let mut end = start + prefix.len();
                while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
                    end += 1;
                }
                if end > start + prefix.len() {
                    out.insert(text[start..end].to_string());
                }
                at = end;
            }
        }
    }
    out
}

/// Extracts top-level declarations from an omitted source section that reference any symbol in `referenced_symbols`.
pub fn extract_referenced_file_decls(
    section: &str,
    referenced_symbols: &BTreeSet<String>,
) -> Vec<String> {
    if referenced_symbols.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut brace_depth = 0i32;
    for line in section.lines() {
        let trimmed = line.trim();
        let opens = trimmed.bytes().filter(|&b| b == b'{').count() as i32;
        let closes = trimmed.bytes().filter(|&b| b == b'}').count() as i32;
        if brace_depth == 0
            && opens == 0
            && closes == 0
            && !trimmed.is_empty()
            && trimmed.ends_with(';')
            && !trimmed.starts_with("//")
            && !trimmed.starts_with("/*")
            && !trimmed.starts_with('#')
            && !trimmed.starts_with("static_assert")
            && referenced_symbols
                .iter()
                .any(|sym| contains_whole_word(trimmed, sym))
        {
            out.push(trimmed.to_string());
        }
        brace_depth = (brace_depth + opens - closes).max(0);
    }
    out
}

/// Compacts a unit's `.cpp` source file for prompt efficiency:
/// keeps the top-of-file preamble, full bodies of in-unit `direct_callees`, and
/// the most recent 2 accepted functions, while summarizing older unrelated functions
/// in a single `// Already defined in this file (do NOT redefine): ...` line.
pub fn compact_unit_source(
    full_source: &str,
    target_address: u64,
    direct_callees: &BTreeSet<u64>,
) -> String {
    compact_unit_source_preserving_decls(
        full_source,
        target_address,
        direct_callees,
        &BTreeSet::new(),
    )
}

/// Maximum source characters kept verbatim in the target-independent KV-cache prefix above `# Task`.
pub const PREFIX_SOURCE_MAX_CHARS: usize = 8_000;

/// Target-independent unit-source compaction for the shared KV-cache prefix above `# Task`.
/// Keeps the full source verbatim up to [`PREFIX_SOURCE_MAX_CHARS`] (append-only as siblings are
/// accepted), and folds older sections identically for every target above that threshold.
pub fn compact_unit_source_for_prefix(full_source: &str) -> String {
    let trimmed = full_source.trim();
    if trimmed.len() <= PREFIX_SOURCE_MAX_CHARS {
        return trimmed.to_string();
    }
    compact_unit_source_preserving_decls(trimmed, 0, &BTreeSet::new(), &BTreeSet::new())
}

/// Extracts accepted `// ---- 0x...` sections from `full_source` whose address is in
/// `direct_callees` and whose header is not already present in `prefix_source`.
pub fn extract_omitted_callee_sections(
    full_source: &str,
    prefix_source: &str,
    direct_callees: &BTreeSet<u64>,
) -> Vec<String> {
    if direct_callees.is_empty() {
        return Vec::new();
    }
    let trimmed = full_source.trim();
    let marker = "\n\n// ---- 0x";
    let Some(first_split) = trimmed.find(marker) else {
        return Vec::new();
    };
    let rest = &trimmed[first_split + 2..];
    let mut out = Vec::new();
    for (idx, raw) in rest.split("\n\n// ---- 0x").enumerate() {
        let section = if idx == 0 {
            raw.to_string()
        } else {
            format!("// ---- 0x{raw}")
        };
        let first_line = section.lines().next().unwrap_or("").trim();
        let hex_digits = first_line.strip_prefix("// ---- 0x").unwrap_or("").trim();
        let addr = u64::from_str_radix(hex_digits, 16).unwrap_or(0);
        if addr != 0
            && direct_callees.contains(&addr)
            && !prefix_source.contains(&format!("// ---- {addr:#x}"))
        {
            out.push(section);
        }
    }
    out
}

/// Symbol-safe version of [`compact_unit_source`]: in addition to keeping in-unit
/// `direct_callees` and the 2 most recent accepted functions, preserves file-scope
/// `extern`/`typedef`/`struct`/`using` declarations from omitted sections whenever
/// they mention any symbol in `referenced_symbols`, preventing `C2371`/`C2040`
/// redefinition conflicts on large multi-function units.
pub fn compact_unit_source_preserving_decls(
    full_source: &str,
    target_address: u64,
    direct_callees: &BTreeSet<u64>,
    referenced_symbols: &BTreeSet<String>,
) -> String {
    let trimmed = full_source.trim();
    if trimmed.len() <= 3200 {
        return trimmed.to_string();
    }
    let marker = "\n\n// ---- 0x";
    let Some(first_split) = trimmed.find(marker) else {
        return head(trimmed, 3200).to_string();
    };
    let preamble = &trimmed[..first_split];
    let rest = &trimmed[first_split + 2..]; // starts with `// ---- 0x`
    let raw_sections: Vec<&str> = rest.split("\n\n// ---- 0x").collect();
    let total = raw_sections.len();
    let mut kept_sections = Vec::new();
    let mut omitted_names = Vec::new();
    let mut preserved_decls = Vec::new();
    let mut seen_decls = BTreeSet::new();
    for (idx, raw) in raw_sections.iter().enumerate() {
        let section = if idx == 0 {
            (*raw).to_string()
        } else {
            format!("// ---- 0x{raw}")
        };
        let first_line = section.lines().next().unwrap_or("");
        let hex_digits = first_line
            .trim()
            .strip_prefix("// ---- 0x")
            .unwrap_or("")
            .trim();
        let addr = u64::from_str_radix(hex_digits, 16).unwrap_or(0);
        if addr == target_address {
            continue;
        }
        let is_callee = addr != 0 && direct_callees.contains(&addr);
        let is_recent = idx + 2 >= total;
        if is_callee || is_recent {
            kept_sections.push(section);
        } else {
            for decl in extract_referenced_file_decls(&section, referenced_symbols) {
                if seen_decls.insert(decl.clone()) {
                    preserved_decls.push(decl);
                }
            }
            if addr != 0 {
                omitted_names.push(format!("FUN_{addr:x}"));
            }
        }
    }
    let mut out = preamble.to_string();
    if !omitted_names.is_empty() {
        if omitted_names.len() <= 12 {
            out.push_str(&format!(
                "\n\n// Already defined in this file (do NOT redefine): {}",
                omitted_names.join(", ")
            ));
        } else {
            out.push_str(&format!(
                "\n\n// {} earlier accepted functions in this file are omitted above (do NOT redefine them).",
                omitted_names.len()
            ));
        }
    }
    if !preserved_decls.is_empty() {
        out.push_str(
            "\n\n// Existing file-scope declarations in omitted sections (do NOT redeclare with a different type):\n",
        );
        out.push_str(&preserved_decls.join("\n"));
    }
    for section in kept_sections {
        out.push_str("\n\n");
        out.push_str(&section);
    }
    out
}
