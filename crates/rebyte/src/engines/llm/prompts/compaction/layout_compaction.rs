//! Compacts Ghidra class-layout vtable listings to the slots relevant to a target function.

use std::collections::BTreeSet;

/// Extracts 8-byte-aligned hex offsets (`+ 0x...` / `+0x...`, `<= 0x4000`) from
/// pseudo-C and disassembly so vtable-slot lookup keeps every virtual slot called
/// by the target function.
fn extract_vtable_offsets(pseudo: &str, listing: &str) -> BTreeSet<u64> {
    let mut out = BTreeSet::new();
    for text in [pseudo, listing] {
        if text.contains("(**(code **)") || text.contains("call qword ptr [r") {
            out.insert(0);
        }
        let bytes = text.as_bytes();
        for needle in ["+ 0x", "+0x"] {
            let mut at = 0usize;
            while let Some(rel) = text[at..].find(needle) {
                let start = at + rel + needle.len();
                let mut end = start;
                while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
                    end += 1;
                }
                if end > start
                    && let Ok(off) = u64::from_str_radix(&text[start..end], 16)
                    && off <= 0x4000
                    && off % 8 == 0
                {
                    out.insert(off);
                }
                at = end.max(start);
            }
        }
    }
    out
}

fn parse_vtable_slot_offset(line: &str) -> Option<u64> {
    let start = line.find("(+0x")? + 4;
    let end = line[start..].find(')')? + start;
    u64::from_str_radix(&line[start..end], 16).ok()
}

fn parse_vtable_slot_va_hex(line: &str) -> Option<&str> {
    line.split_whitespace()
        .find(|tok| tok.starts_with("0x14"))
        .and_then(|va| va.strip_prefix("0x"))
}

/// Compacts `class_layout` for a specific target function: keeps the RTTI
/// inheritance chain, vtable headers, the target's own vtable slot, every slot
/// whose VA or vtable byte offset (`+0x...`) is referenced in `pseudo` or `listing`,
/// plus up to 12 contextual slots per vtable.
pub fn compact_class_layout_for_target(
    layout: &str,
    target_address: u64,
    pseudo: &str,
    listing: &str,
) -> String {
    if layout.len() <= 2400 {
        return layout.to_string();
    }
    let target_hex = if target_address != 0 {
        Some(format!("{target_address:x}"))
    } else {
        None
    };
    let vt_offsets = extract_vtable_offsets(pseudo, listing);
    let mut out = Vec::new();
    let mut slot_count = 0usize;
    let mut omitted = 0usize;
    for line in layout.lines() {
        if !line.starts_with("  slot ") {
            if omitted > 0 {
                out.push(format!("  ... ({omitted} vtable slots omitted)"));
                omitted = 0;
            }
            out.push(line.to_string());
            slot_count = 0;
            continue;
        }
        let va_hex = parse_vtable_slot_va_hex(line);
        let is_target = target_hex.as_deref().is_some_and(|hex| va_hex == Some(hex));
        let mentions_va = va_hex.is_some_and(|hex| pseudo.contains(hex) || listing.contains(hex));
        let mentions_offset =
            parse_vtable_slot_offset(line).is_some_and(|off| vt_offsets.contains(&off));
        if is_target || mentions_va || mentions_offset || slot_count < 12 {
            if omitted > 0 {
                out.push(format!("  ... ({omitted} vtable slots omitted)"));
                omitted = 0;
            }
            out.push(line.to_string());
            slot_count += 1;
        } else {
            omitted += 1;
        }
    }
    if omitted > 0 {
        out.push(format!("  ... ({omitted} vtable slots omitted)"));
    }
    out.join("\n")
}

/// Extracts only the vtable slot lines directly relevant to `target_address` or
/// virtual-call offsets in `pseudo`/`listing` (for concise resumed-session deltas).
pub fn extract_relevant_vtable_slots(
    layout: &str,
    target_address: u64,
    pseudo: &str,
    listing: &str,
) -> String {
    let target_hex = format!("{target_address:x}");
    let vt_offsets = extract_vtable_offsets(pseudo, listing);
    let mut out = Vec::new();
    let mut current_header = String::new();
    let mut header_emitted = false;
    for line in layout.lines() {
        if line.starts_with("vftable at ") {
            current_header = line.to_string();
            header_emitted = false;
            continue;
        }
        if !line.starts_with("  slot ") {
            continue;
        }
        let va_hex = parse_vtable_slot_va_hex(line);
        let is_target = va_hex == Some(target_hex.as_str());
        let mentions_va = va_hex.is_some_and(|hex| pseudo.contains(hex) || listing.contains(hex));
        let mentions_offset =
            parse_vtable_slot_offset(line).is_some_and(|off| vt_offsets.contains(&off));
        if is_target || mentions_va || mentions_offset {
            if !header_emitted && !current_header.is_empty() {
                out.push(current_header.clone());
                header_emitted = true;
            }
            out.push(line.to_string());
        }
    }
    out.join("\n")
}
