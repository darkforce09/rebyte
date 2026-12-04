//! Deterministic unrolled-loop detector and machine-code listing collapser (`iced-x86`).
//!
//! Detects `>= 4` consecutive structurally identical instruction blocks advancing by a constant
//! displacement/immediate stride so `3 KB–40 KB` MSVC `/O2`-unrolled functions stay compact in
//! LLM prompt budgets while keeping iterations 1, 2, and the final iteration verbatim.

use iced_x86::{Decoder, DecoderOptions, Mnemonic, OpKind, Register};

use crate::engines::binary::orig_image::OrigImage;

/// Minimum consecutive structurally identical unrolled iterations required to collapse.
pub const MIN_UNROLL_REPEATS: usize = 4;
const MAX_UNROLL_BLOCK_INSNS: usize = 24;

/// One detected unrolled loop span inside a disassembled function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollapsedLoop {
    /// Start offset relative to function entry.
    pub start_offset: u64,
    /// Exclusive end offset relative to function entry.
    pub end_offset: u64,
    /// Start virtual address of iteration 1.
    pub start_va: u64,
    /// Exclusive end virtual address after iteration `repeat_count`.
    pub end_va: u64,
    /// Exclusive end VA of iteration 2 (everything up to here is kept verbatim).
    pub keep_prefix_end_va: u64,
    /// Start VA of the final iteration (kept verbatim).
    pub keep_last_start_va: u64,
    /// Total number of consecutive unrolled iterations (`>= 4`).
    pub repeat_count: usize,
    /// Number of instructions per unrolled iteration.
    pub block_insns: usize,
    /// Constant non-zero stride between consecutive iterations.
    pub stride: i64,
    /// Base displacement/immediate value on iteration 1.
    pub base_disp: i64,
    /// Compact single-line summary (`UNROLLED_LOOP xN (stride +0xS, base offset 0xB)`).
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct InsnShape {
    mnemonic: Mnemonic,
    op_count: u8,
    op_kinds: [OpKind; 4],
    regs: [Register; 4],
    mem_base: Register,
    mem_index: Register,
    mem_scale: u32,
}

struct DecodedItem {
    va: u64,
    end_va: u64,
    shape: InsnShape,
    /// `(is_mem_disp, signed_value)` pairs for each numeric operand slot.
    nums: Vec<(bool, i64)>,
}

fn decode_shapes(bytes: &[u8], address: u64) -> Vec<DecodedItem> {
    let mut decoder = Decoder::with_ip(64, bytes, address, DecoderOptions::NONE);
    let mut items = Vec::with_capacity(bytes.len() / 4);
    while decoder.can_decode() {
        let insn = decoder.decode();
        if insn.is_invalid() {
            break;
        }
        let op_count = insn.op_count().min(4);
        let mut op_kinds = [OpKind::Register; 4];
        let mut regs = [Register::None; 4];
        let mut nums = Vec::new();
        for idx in 0..op_count {
            let kind = insn.op_kind(idx);
            op_kinds[idx as usize] = kind;
            match kind {
                OpKind::Register => regs[idx as usize] = insn.op_register(idx),
                OpKind::Memory => {
                    if insn.memory_base() != Register::RIP {
                        nums.push((true, insn.memory_displacement64() as i64));
                    } else {
                        nums.push((false, insn.memory_displacement64() as i64));
                    }
                }
                OpKind::Immediate8
                | OpKind::Immediate16
                | OpKind::Immediate32
                | OpKind::Immediate64
                | OpKind::Immediate8to16
                | OpKind::Immediate8to32
                | OpKind::Immediate8to64
                | OpKind::Immediate32to64 => {
                    nums.push((false, insn.immediate(idx) as i64));
                }
                OpKind::NearBranch16 | OpKind::NearBranch32 | OpKind::NearBranch64 => {
                    nums.push((false, insn.near_branch_target() as i64));
                }
                _ => {}
            }
        }
        items.push(DecodedItem {
            va: insn.ip(),
            end_va: insn.next_ip(),
            shape: InsnShape {
                mnemonic: insn.mnemonic(),
                op_count: op_count as u8,
                op_kinds,
                regs,
                mem_base: insn.memory_base(),
                mem_index: insn.memory_index(),
                mem_scale: insn.memory_index_scale(),
            },
            nums,
        });
    }
    items
}

fn format_signed_hex(v: i64) -> String {
    if v >= 0 {
        format!("+{v:#x}")
    } else {
        format!("-{:#x}", v.unsigned_abs())
    }
}

fn format_offset_hex(v: i64) -> String {
    if v >= 0 {
        format!("{v:#x}")
    } else {
        format!("-{:#x}", v.unsigned_abs())
    }
}

/// Checks whether `items[start..]` begins with `>= MIN_UNROLL_REPEATS` consecutive blocks of
/// length `block_len` having identical instruction shapes and constant linear stride(s).
fn match_unrolled_at(
    items: &[DecodedItem],
    start: usize,
    block_len: usize,
) -> Option<(usize, i64, i64)> {
    if start + block_len * MIN_UNROLL_REPEATS > items.len() {
        return None;
    }
    // Never treat runs of pure padding/NOPs as an unrolled loop.
    if items[start..start + block_len]
        .iter()
        .all(|it| matches!(it.shape.mnemonic, Mnemonic::Nop | Mnemonic::Int3))
    {
        return None;
    }

    // Collect per-slot `(is_mem, base_val, stride)` from iterations 0 and 1.
    let mut slot_specs: Vec<(bool, i64, i64)> = Vec::new();
    let mut primary: Option<(bool, i64, i64)> = None;
    for off in 0..block_len {
        let a = &items[start + off];
        let b = &items[start + block_len + off];
        if a.shape != b.shape || a.nums.len() != b.nums.len() {
            return None;
        }
        for (&(is_mem, v0), &(_, v1)) in a.nums.iter().zip(&b.nums) {
            let stride = v1.checked_sub(v0)?;
            slot_specs.push((is_mem, v0, stride));
            if stride != 0 {
                match primary {
                    None => primary = Some((is_mem, v0, stride)),
                    Some((was_mem, _, _)) if !was_mem && is_mem => {
                        primary = Some((is_mem, v0, stride));
                    }
                    _ => {}
                }
            }
        }
    }
    let (_, base_disp, stride) = primary?;

    let mut repeats = 2usize;
    while start + (repeats + 1) * block_len <= items.len() {
        let mut slot_idx = 0usize;
        let mut ok = true;
        for off in 0..block_len {
            let a = &items[start + off];
            let cur = &items[start + repeats * block_len + off];
            if a.shape != cur.shape || a.nums.len() != cur.nums.len() {
                ok = false;
                break;
            }
            for &(_, val) in &cur.nums {
                let (_, v0, st) = slot_specs[slot_idx];
                slot_idx += 1;
                let expected = v0.checked_add(st.checked_mul(repeats as i64)?);
                if expected != Some(val) {
                    ok = false;
                    break;
                }
            }
            if !ok {
                break;
            }
        }
        if !ok {
            break;
        }
        repeats += 1;
    }

    (repeats >= MIN_UNROLL_REPEATS).then_some((repeats, stride, base_disp))
}

/// Detects all non-overlapping unrolled instruction loops in `bytes` decoded at `address`.
pub fn detect_unrolled_loops_from_bytes(bytes: &[u8], address: u64) -> Vec<CollapsedLoop> {
    let items = decode_shapes(bytes, address);
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos + MIN_UNROLL_REPEATS <= items.len() {
        let mut best: Option<(usize, usize, i64, i64)> = None;
        for block_len in 1..=MAX_UNROLL_BLOCK_INSNS {
            if let Some((repeats, stride, base_disp)) = match_unrolled_at(&items, pos, block_len) {
                let score = repeats * block_len;
                let better = best.is_none_or(|(b_rep, b_len, _, _)| {
                    score > b_rep * b_len || (score == b_rep * b_len && block_len < b_len)
                });
                if better {
                    best = Some((repeats, block_len, stride, base_disp));
                }
            }
        }
        if let Some((repeats, block_len, stride, base_disp)) = best {
            let total_insns = repeats * block_len;
            let start_va = items[pos].va;
            let end_va = items[pos + total_insns - 1].end_va;
            let keep_prefix_end_va = items[pos + 2 * block_len - 1].end_va;
            let keep_last_start_va = items[pos + (repeats - 1) * block_len].va;
            let summary = format!(
                "UNROLLED_LOOP x{repeats} (stride {}, base offset {})",
                format_signed_hex(stride),
                format_offset_hex(base_disp)
            );
            out.push(CollapsedLoop {
                start_offset: start_va.saturating_sub(address),
                end_offset: end_va.saturating_sub(address),
                start_va,
                end_va,
                keep_prefix_end_va,
                keep_last_start_va,
                repeat_count: repeats,
                block_insns: block_len,
                stride,
                base_disp,
                summary,
            });
            pos += total_insns;
        } else {
            pos += 1;
        }
    }
    out
}

/// Detects unrolled instruction loops inside `[address, address + size)` of `orig`.
pub fn detect_unrolled_loops(orig: &OrigImage, address: u64, size: usize) -> Vec<CollapsedLoop> {
    if size < 16 {
        return Vec::new();
    }
    let bytes = orig.read(address, size.min(65_536));
    detect_unrolled_loops_from_bytes(&bytes, address)
}

fn parse_listing_line_va(line: &str) -> Option<u64> {
    let tok = line.split_whitespace().next()?;
    let trimmed = tok.trim_end_matches(':');
    let hex = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    if hex.len() < 4 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u64::from_str_radix(hex, 16).ok()
}

/// Collapses middle iterations (`3..N-1`) of detected unrolled loops in a disassembly listing,
/// keeping iterations 1, 2, and `N` verbatim plus an inline `UNROLLED_LOOP` marker comment.
pub fn collapse_disasm_listing(listing: &str, loops: &[CollapsedLoop]) -> String {
    if loops.is_empty() {
        return listing.to_string();
    }
    let mut out = Vec::new();
    let mut emitted = vec![false; loops.len()];
    for line in listing.lines() {
        if let Some(va) = parse_listing_line_va(line)
            && let Some((idx, lp)) = loops
                .iter()
                .enumerate()
                .find(|(_, lp)| va >= lp.keep_prefix_end_va && va < lp.keep_last_start_va)
        {
            if !emitted[idx] {
                emitted[idx] = true;
                out.push(format!(
                    "  ; {} — iterations 3..{} elided ({} insns/iter)",
                    lp.summary,
                    lp.repeat_count - 1,
                    lp.block_insns
                ));
            }
            continue;
        }
        out.push(line.to_string());
    }
    out.join("\n")
}

/// Renders a compact markdown summary of all collapsed unrolled loops detected in a function.
pub fn format_unrolled_loop_summary(loops: &[CollapsedLoop]) -> String {
    if loops.is_empty() {
        return String::new();
    }
    let mut lines = vec!["## Unrolled-Loop Collapse Summary".to_string()];
    for lp in loops.iter().take(12) {
        lines.push(format!(
            "- `+{:#x}..+{:#x}`: {} ({} insns/iter)",
            lp.start_offset, lp.end_offset, lp.summary, lp.block_insns
        ));
    }
    lines.join("\n")
}
