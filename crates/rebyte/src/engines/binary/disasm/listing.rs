//! Assembly listings, data-reference extraction, missed-instruction snippets, and data formatting.

use capstone::{Capstone, Insn};
use rebyte_core::number_text::float_repr;

use super::engine::{branch_target, read_orig_bytes, rip_target, with_engine};
use crate::engines::binary::orig_image::OrigImage;

/// The original function as text, and the data addresses it refers to.
pub fn listing(
    orig: &OrigImage,
    address: u64,
    size: usize,
) -> Result<(String, Vec<u64>), crate::Error> {
    listing_impl(orig, address, size, false, |_| None)
}

/// Like [`listing`], additionally annotating RIP-relative read-only float/string literals and
/// direct external call/tail-jump targets via `annotate_target`.
pub fn listing_annotated(
    orig: &OrigImage,
    address: u64,
    size: usize,
    annotate_target: impl Fn(u64) -> Option<String>,
) -> Result<(String, Vec<u64>), crate::Error> {
    listing_impl(orig, address, size, true, annotate_target)
}

fn listing_impl(
    orig: &OrigImage,
    address: u64,
    size: usize,
    inline_ro: bool,
    annotate_target: impl Fn(u64) -> Option<String>,
) -> Result<(String, Vec<u64>), crate::Error> {
    with_engine(|engine| {
        let bytes = read_orig_bytes(orig, address, size);
        let fn_end = address.saturating_add(size as u64);
        let mut lines = Vec::new();
        let mut references = Vec::new();
        for instruction in engine.disasm_all(&bytes, address)?.iter() {
            let mnemonic = instruction.mnemonic().unwrap_or("");
            let mut text = format!(
                "{:x}: {} {}",
                instruction.address(),
                mnemonic,
                instruction.op_str().unwrap_or("")
            );
            while text.ends_with(' ') {
                text.pop();
            }
            if let Some(target) = rip_target(engine, instruction) {
                references.push(target);
                let mut note = format!("{target:#x}");
                if inline_ro && let Some(extra) = inline_ro_hint(orig, mnemonic, target) {
                    note.push_str(" = ");
                    note.push_str(&extra);
                } else if let Some(extra) = annotate_target(target) {
                    note.push(' ');
                    note.push_str(&extra);
                }
                text += &format!("  # {note}");
            } else if matches!(mnemonic, "call" | "jmp")
                && let Some(target) = branch_target(engine, instruction)
                && target >= 0
            {
                let target_va = target as u64;
                if (target_va < address || target_va >= fn_end)
                    && let Some(extra) = annotate_target(target_va)
                {
                    text += &format!("  # {extra}");
                }
            }
            lines.push(text);
        }
        Ok((lines.join("\n"), references))
    })
}

fn inline_ro_hint(orig: &OrigImage, mnemonic: &str, target: u64) -> Option<String> {
    let sec = orig.section_of(target)?;
    if sec.writable {
        return None;
    }
    let mut raw = [0u8; 48];
    orig.read_into(target, &mut raw);
    if matches!(
        mnemonic,
        "movss" | "addss" | "subss" | "mulss" | "divss" | "maxss" | "minss" | "comiss" | "ucomiss"
    ) {
        let val = f32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
        if val.is_finite() {
            return Some(format!("{}f", float_repr(val as f64)));
        }
    } else if matches!(
        mnemonic,
        "movsd" | "addsd" | "subsd" | "mulsd" | "divsd" | "maxsd" | "minsd" | "comisd" | "ucomisd"
    ) {
        let val = f64::from_le_bytes([
            raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7],
        ]);
        if val.is_finite() {
            return Some(float_repr(val));
        }
    } else if mnemonic == "lea" {
        let nul = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        if nul >= 4 && raw[..nul].iter().all(|&b| (32..127).contains(&b)) {
            let s = String::from_utf8_lossy(&raw[..nul]);
            return Some(format!("\"{s}\""));
        }
    }
    None
}

pub(super) fn references_from_insns(engine: &Capstone, insns: &[Insn<'_>]) -> Vec<u64> {
    let mut refs = Vec::new();
    for instruction in insns {
        if let Some(target) = rip_target(engine, instruction) {
            refs.push(target);
        }
    }
    refs
}

/// The rip-relative data addresses a function refers to (without formatting a listing).
pub fn references(orig: &OrigImage, address: u64, size: usize) -> Result<Vec<u64>, crate::Error> {
    with_engine(|engine| {
        let bytes = read_orig_bytes(orig, address, size);
        let insns = engine.disasm_all(&bytes, address)?;
        Ok(references_from_insns(engine, &insns))
    })
}

/// Offsets of the function's instructions.
pub fn starts(orig: &OrigImage, address: u64, size: usize) -> Result<Vec<u64>, crate::Error> {
    with_engine(|engine| {
        let bytes = read_orig_bytes(orig, address, size);
        Ok(engine
            .disasm_all(&bytes, address)?
            .iter()
            .map(|instruction| instruction.address() - address)
            .collect())
    })
}

/// Formats disassembly snippets around each missed instruction address (with ±5 instructions
/// of context and `>>>` markers on missed lines), for `rebyte waive inspect`.
pub fn inspect_missed(
    orig: &OrigImage,
    address: u64,
    size: usize,
    missed: &[u64],
) -> Result<String, crate::Error> {
    if missed.is_empty() {
        return Ok("(no missed instructions)".to_string());
    }
    let missed_set: std::collections::HashSet<u64> = missed.iter().copied().collect();
    with_engine(|engine| {
        let bytes = read_orig_bytes(orig, address, size);
        let insns = engine.disasm_all(&bytes, address)?;
        let list: &[Insn<'_>] = &insns;
        let mut ranges: Vec<(usize, usize)> = Vec::new();
        for (i, insn) in list.iter().enumerate() {
            if missed_set.contains(&insn.address()) {
                let lo = i.saturating_sub(5);
                let hi = (i + 6).min(list.len());
                if let Some(last) = ranges.last_mut()
                    && lo <= last.1
                {
                    last.1 = last.1.max(hi);
                } else {
                    ranges.push((lo, hi));
                }
            }
        }
        let mut out = Vec::new();
        for (idx, (lo, hi)) in ranges.into_iter().enumerate() {
            if idx > 0 {
                out.push("  ...".to_string());
            }
            for insn in &list[lo..hi] {
                let mark = if missed_set.contains(&insn.address()) {
                    ">>>"
                } else {
                    "   "
                };
                let mut text = format!(
                    "{mark} {:#x}: {} {}",
                    insn.address(),
                    insn.mnemonic().unwrap_or(""),
                    insn.op_str().unwrap_or("")
                );
                while text.ends_with(' ') {
                    text.pop();
                }
                if let Some(target) = rip_target(engine, insn) {
                    text += &format!("  # {target:#x}");
                }
                out.push(text);
            }
        }
        Ok(out.join("\n"))
    })
}

/// What the referenced addresses hold, for the model: bytes, and their reading as float, integer
/// and text.
pub fn describe_data(orig: &OrigImage, targets: &[u64]) -> String {
    let mut unique: Vec<u64> = targets.to_vec();
    unique.sort_unstable();
    unique.dedup();
    let mut rows = Vec::new();
    let mut raw = [0u8; 80];
    for target in unique {
        if orig.section_of(target).is_none() {
            continue;
        }
        orig.read_into(target, &mut raw);
        let text = raw.split(|byte| *byte == 0).next().unwrap_or(&[]);
        let hex = raw
            .iter()
            .take(16)
            .map(|byte| format!("{byte:02x}"))
            .collect::<Vec<_>>()
            .join(" ");
        let head4 = [raw[0], raw[1], raw[2], raw[3]];
        let float = f32::from_le_bytes(head4) as f64;
        let int = i32::from_le_bytes(head4);
        let mut shown = format!("bytes {hex}; as float {}; as int {int}", float_repr(float));
        if text.len() >= 4 && text.iter().all(|byte| (32..127).contains(byte)) {
            shown += &format!("; as text \"{}\"", String::from_utf8_lossy(text));
        }
        rows.push(format!("- {target:#x}: {shown}"));
    }
    if rows.is_empty() {
        "(none)".to_string()
    } else {
        rows.join("\n")
    }
}
