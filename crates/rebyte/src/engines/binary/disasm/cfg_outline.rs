//! Deterministic `SK²Decompile`-style structural CFG outline for large functions (`>= 1,000 B`).
//!
//! Summarizes stack frame size, saved callee-saved registers, loop back-edges, indirect jump
//! tables, ordered call spine (with verified C++ signatures / Names-as-Data hints), and
//! accessed non-stack field offsets in `< 40` lines so models grasp macro-structure before
//! reading long assembly listings.

use std::collections::{BTreeMap, BTreeSet};

use iced_x86::{Decoder, DecoderOptions, Mnemonic, OpKind, Register};

use crate::engines::binary::orig_image::OrigImage;

/// Minimum function byte size at which [`build_cfg_outline`] activates automatically.
pub const CFG_OUTLINE_MIN_BYTES: usize = 1_000;

/// Minimum consecutive instruction count for a repeated inlined subsequence hint.
pub const REPEATED_BLOCK_MIN_INSNS: usize = 12;

/// One repeated structurally identical instruction subsequence (`>= 12` insns, `>= 2` sites)
/// indicating an inlined helper suitable for a `static __forceinline` local helper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatedBlock {
    /// Start offsets (relative to function entry) of each non-overlapping occurrence.
    pub offsets: Vec<u64>,
    /// Number of instructions in the repeated subsequence.
    pub insn_len: usize,
}

/// Scans `bytes` (decoded at `address`) for `>= 12`-instruction repeated structural subsequences
/// occurring `>= 2` non-overlapping times (up to 4 longest/highest-impact patterns).
pub fn scan_repeated_blocks_from_bytes(bytes: &[u8], address: u64) -> Vec<RepeatedBlock> {
    let mut decoder = Decoder::with_ip(64, bytes, address, DecoderOptions::NONE);
    let mut shapes: Vec<(u64, u64)> = Vec::new();
    while decoder.can_decode() {
        let insn = decoder.decode();
        if insn.is_invalid() {
            break;
        }
        let mut key: u64 = (insn.mnemonic() as u64) << 16 | u64::from(insn.op_count());
        for i in 0..insn.op_count().min(4) {
            key = key.rotate_left(7) ^ (insn.op_kind(i) as u64);
        }
        shapes.push((insn.ip().saturating_sub(address), key));
    }
    let n = shapes.len();
    if n < REPEATED_BLOCK_MIN_INSNS * 2 {
        return Vec::new();
    }

    // Index every 12-instruction window by rolling FNV-1a hash to find candidate repeats in O(n).
    let mut buckets: std::collections::HashMap<u64, Vec<usize>> = std::collections::HashMap::new();
    for start in 0..=n - REPEATED_BLOCK_MIN_INSNS {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for &(_, k) in &shapes[start..start + REPEATED_BLOCK_MIN_INSNS] {
            h ^= k;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        buckets.entry(h).or_default().push(start);
    }

    let mut found: Vec<(usize, Vec<usize>)> = Vec::new();
    let mut covered = vec![false; n];
    let mut start = 0usize;
    while start + REPEATED_BLOCK_MIN_INSNS <= n {
        if covered[start] {
            start += 1;
            continue;
        }
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for &(_, k) in &shapes[start..start + REPEATED_BLOCK_MIN_INSNS] {
            h ^= k;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        let Some(cands) = buckets.get(&h) else {
            start += 1;
            continue;
        };
        if cands.len() < 2 {
            start += 1;
            continue;
        }
        let mut best_len = 0usize;
        let mut best_sites = Vec::new();
        for &other in cands {
            if other < start + REPEATED_BLOCK_MIN_INSNS {
                continue;
            }
            let max_ext = (other - start).min(n - other).min(64);
            let mut l = 0usize;
            while l < max_ext && shapes[start + l].1 == shapes[other + l].1 {
                l += 1;
            }
            if l >= REPEATED_BLOCK_MIN_INSNS && l > best_len {
                // Collect all non-overlapping occurrences of length `l`.
                let mut sites = vec![start];
                let mut scan = start + l;
                while scan + l <= n {
                    if !covered[scan] && (0..l).all(|j| shapes[start + j].1 == shapes[scan + j].1) {
                        sites.push(scan);
                        scan += l;
                    } else {
                        scan += 1;
                    }
                }
                if sites.len() >= 2 {
                    best_len = l;
                    best_sites = sites;
                }
            }
        }
        if best_len >= REPEATED_BLOCK_MIN_INSNS {
            for &s in &best_sites {
                for slot in &mut covered[s..s + best_len] {
                    *slot = true;
                }
            }
            found.push((best_len, best_sites));
            start += best_len;
        } else {
            start += 1;
        }
    }

    found.sort_by(|a, b| {
        (b.0 * b.1.len())
            .cmp(&(a.0 * a.1.len()))
            .then_with(|| a.1[0].cmp(&b.1[0]))
    });
    found
        .into_iter()
        .take(4)
        .map(|(insn_len, sites)| RepeatedBlock {
            offsets: sites.into_iter().map(|i| shapes[i].0).collect(),
            insn_len,
        })
        .collect()
}

/// Scans `[address, address + size)` in `orig` for `>= 12`-instruction repeated inlined bodies.
pub fn scan_repeated_blocks(orig: &OrigImage, address: u64, size: usize) -> Vec<RepeatedBlock> {
    if size < CFG_OUTLINE_MIN_BYTES {
        return Vec::new();
    }
    let bytes = orig.read(address, size.min(32_768));
    scan_repeated_blocks_from_bytes(&bytes, address)
}

/// Builds a concise deterministic structural outline for `(address, size)` using `iced-x86`.
pub fn build_cfg_outline(
    orig: &OrigImage,
    address: u64,
    size: usize,
    annotate_callee: impl Fn(u64) -> Option<String>,
) -> String {
    build_cfg_outline_with_options(orig, address, size, false, annotate_callee)
}

/// Like [`build_cfg_outline`], optionally appending repeated-inlined-block helper hints when
/// `include_repeated_blocks` is `true`.
pub fn build_cfg_outline_with_options(
    orig: &OrigImage,
    address: u64,
    size: usize,
    include_repeated_blocks: bool,
    annotate_callee: impl Fn(u64) -> Option<String>,
) -> String {
    if size < CFG_OUTLINE_MIN_BYTES {
        return String::new();
    }
    let bytes = orig.read(address, size.min(16_384));
    let fn_end = address.saturating_add(bytes.len() as u64);
    let mut decoder = Decoder::with_ip(64, &bytes, address, DecoderOptions::NONE);

    let mut frame_bytes: u64 = 0;
    let mut saved_regs: BTreeSet<&'static str> = BTreeSet::new();
    let mut loops: Vec<(u64, u64)> = Vec::new();
    let mut switches: Vec<u64> = Vec::new();
    let mut calls: Vec<u64> = Vec::new();
    let mut seen_calls: BTreeSet<u64> = BTreeSet::new();
    let mut field_offsets: BTreeMap<&'static str, BTreeSet<i64>> = BTreeMap::new();
    let mut insn_count = 0usize;
    let mut ret_count = 0usize;

    while decoder.can_decode() {
        let insn = decoder.decode();
        if insn.is_invalid() {
            break;
        }
        insn_count += 1;
        let ip = insn.ip();
        let m = insn.mnemonic();

        if m == Mnemonic::Sub
            && insn.op_count() >= 2
            && insn.op0_kind() == OpKind::Register
            && insn.op0_register() == Register::RSP
            && matches!(
                insn.op1_kind(),
                OpKind::Immediate8to64
                    | OpKind::Immediate32to64
                    | OpKind::Immediate8
                    | OpKind::Immediate32
            )
            && frame_bytes == 0
        {
            frame_bytes = insn.immediate64();
        }
        if m == Mnemonic::Push
            && insn.op_count() >= 1
            && insn.op0_kind() == OpKind::Register
            && let Some(name) = callee_saved_name(insn.op0_register())
        {
            saved_regs.insert(name);
        }
        if m == Mnemonic::Ret {
            ret_count += 1;
        }
        if m == Mnemonic::Call && insn.is_call_near() {
            let tgt = insn.near_branch_target();
            if (tgt < address || tgt >= fn_end) && seen_calls.insert(tgt) {
                calls.push(tgt);
            }
        } else if m == Mnemonic::Jmp {
            if insn.op_count() >= 1 && matches!(insn.op0_kind(), OpKind::Register | OpKind::Memory)
            {
                switches.push(ip.saturating_sub(address));
            } else if insn.is_jmp_short_or_near() {
                let tgt = insn.near_branch_target();
                if tgt >= address && tgt < ip {
                    loops.push((tgt - address, ip - address));
                } else if (tgt < address || tgt >= fn_end) && seen_calls.insert(tgt) {
                    calls.push(tgt);
                }
            }
        } else if insn.is_jcc_short_or_near() {
            let tgt = insn.near_branch_target();
            if tgt >= address && tgt < ip {
                loops.push((tgt - address, ip - address));
            }
        }

        for op_idx in 0..insn.op_count() {
            if insn.op_kind(op_idx) == OpKind::Memory {
                let base = insn.memory_base();
                if let Some(bname) = interesting_base_name(base) {
                    let disp = insn.memory_displacement64() as i64;
                    if (0..=0x4000).contains(&disp) {
                        field_offsets.entry(bname).or_default().insert(disp);
                    }
                }
            }
        }
    }

    let mut lines = Vec::new();
    lines.push("# Structural Outline (CFG Skeleton)".to_string());
    let saved_str = if saved_regs.is_empty() {
        "none".to_string()
    } else {
        saved_regs.into_iter().collect::<Vec<_>>().join(", ")
    };
    lines.push(format!(
        "- Size: {size} B ({insn_count} insns, {ret_count} ret), stack frame: {frame_bytes:#x} B, pushed callee-saved: {saved_str}"
    ));
    if !loops.is_empty() {
        let preview: Vec<String> = loops
            .iter()
            .take(8)
            .map(|(hdr, latch)| format!("+{hdr:#x}..+{latch:#x}"))
            .collect();
        lines.push(format!("- Loops ({}): {}", loops.len(), preview.join(", ")));
    }
    if !switches.is_empty() {
        let preview: Vec<String> = switches
            .iter()
            .take(6)
            .map(|off| format!("+{off:#x}"))
            .collect();
        lines.push(format!(
            "- Indirect jumps / switches ({}): {}",
            switches.len(),
            preview.join(", ")
        ));
    }
    if !calls.is_empty() {
        lines.push(format!("- Ordered external calls ({}):", calls.len()));
        for &va in calls.iter().take(14) {
            if let Some(note) = annotate_callee(va) {
                lines.push(format!("  - `FUN_{va:x}` ({note})"));
            } else {
                lines.push(format!("  - `FUN_{va:x}`"));
            }
        }
        if calls.len() > 14 {
            lines.push(format!("  - ... ({} more calls)", calls.len() - 14));
        }
    }
    if !field_offsets.is_empty() {
        lines.push("- Base-register field offsets touched:".to_string());
        for (reg, offs) in field_offsets.into_iter().take(5) {
            let preview: Vec<String> = offs.iter().take(12).map(|o| format!("+{o:#x}")).collect();
            let suffix = if offs.len() > 12 { ", ..." } else { "" };
            lines.push(format!("  - `{reg}`: {}{suffix}", preview.join(", ")));
        }
    }
    if include_repeated_blocks {
        let repeated = scan_repeated_blocks_from_bytes(&bytes, address);
        if !repeated.is_empty() {
            lines.push("- Repeated inlined instruction blocks (consider extracting a `static __forceinline` local helper):".to_string());
            for rb in &repeated {
                let sites: Vec<String> = rb
                    .offsets
                    .iter()
                    .take(6)
                    .map(|o| format!("+{o:#x}"))
                    .collect();
                lines.push(format!(
                    "  - {} insns × {} occurrences at {}",
                    rb.insn_len,
                    rb.offsets.len(),
                    sites.join(", ")
                ));
            }
        }
    }
    lines.join("\n")
}

fn callee_saved_name(reg: Register) -> Option<&'static str> {
    match reg {
        Register::RBX => Some("rbx"),
        Register::RBP => Some("rbp"),
        Register::RSI => Some("rsi"),
        Register::RDI => Some("rdi"),
        Register::R12 => Some("r12"),
        Register::R13 => Some("r13"),
        Register::R14 => Some("r14"),
        Register::R15 => Some("r15"),
        _ => None,
    }
}

fn interesting_base_name(reg: Register) -> Option<&'static str> {
    match reg {
        Register::RCX => Some("rcx/this"),
        Register::RDX => Some("rdx"),
        Register::RBX => Some("rbx"),
        Register::RSI => Some("rsi"),
        Register::RDI => Some("rdi"),
        Register::R12 => Some("r12"),
        Register::R13 => Some("r13"),
        Register::R14 => Some("r14"),
        Register::R15 => Some("r15"),
        _ => None,
    }
}
