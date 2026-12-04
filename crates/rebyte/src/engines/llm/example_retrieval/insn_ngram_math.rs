//! Instruction tokenization and early-exit banded Levenshtein similarity for the local
//! `coddog`-style instruction 3-gram index.

use iced_x86::{Decoder, DecoderOptions, Instruction, MemorySize, OpKind, Register};

/// Maximum tokenized instruction length per function (keeps Levenshtein bounded).
pub(super) const MAX_TOKENS: usize = 1_600;

/// Tokenizes raw x86-64 machine code into normalized `(mnemonic, operand-kinds)` token keys.
pub(super) fn decode_instruction_keys(bytes: &[u8], base_ip: u64) -> Vec<u64> {
    let mut decoder = Decoder::with_ip(64, bytes, base_ip, DecoderOptions::NONE);
    let mut insn = Instruction::default();
    let mut out = Vec::with_capacity((bytes.len() / 4).min(MAX_TOKENS));
    while decoder.can_decode() && out.len() < MAX_TOKENS {
        decoder.decode_out(&mut insn);
        if insn.is_invalid() {
            continue;
        }
        out.push(pack_instruction_key(&insn));
    }
    out
}

pub(super) fn pack_instruction_key(insn: &Instruction) -> u64 {
    let mut key = insn.mnemonic() as u64;
    let count = insn.op_count().min(4);
    for i in 0..count {
        let tag = operand_kind_tag(insn, i) as u64;
        key |= tag << (16 + i * 8);
    }
    key
}

fn operand_kind_tag(insn: &Instruction, idx: u32) -> u8 {
    match insn.op_kind(idx) {
        OpKind::Register => {
            let r = insn.op_register(idx);
            if r.is_xmm() || r.is_ymm() || r.is_zmm() {
                2
            } else if r.is_st() {
                3
            } else {
                1
            }
        }
        OpKind::Memory => {
            let base = insn.memory_base();
            let base_class: u8 = if base == Register::RIP || base == Register::None {
                0x10 // global / RIP-relative / import
            } else if matches!(
                base,
                Register::RSP | Register::RBP | Register::ESP | Register::EBP
            ) {
                0x20 // stack arg or local
            } else {
                0x30 // pointer / member dereference (`this` or struct ptr)
            };
            let size_code: u8 = match insn.memory_size() {
                MemorySize::UInt8 | MemorySize::Int8 => 1,
                MemorySize::UInt16 | MemorySize::Int16 => 2,
                MemorySize::UInt32 | MemorySize::Int32 | MemorySize::Float32 => 3,
                MemorySize::UInt64 | MemorySize::Int64 | MemorySize::Float64 => 4,
                MemorySize::UInt128
                | MemorySize::Int128
                | MemorySize::Packed128_Float32
                | MemorySize::Packed128_Float64 => 5,
                _ => 0,
            };
            base_class | size_code
        }
        OpKind::NearBranch16
        | OpKind::NearBranch32
        | OpKind::NearBranch64
        | OpKind::FarBranch16
        | OpKind::FarBranch32 => 4,
        _ => 5, // immediate
    }
}

pub(super) fn pack_gram(a: u16, b: u16, c: u16) -> u64 {
    ((a as u64) << 32) | ((b as u64) << 16) | (c as u64)
}

pub(super) fn seq_digest(seq: &[u16]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &t in seq {
        h ^= t as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub(super) fn length_compatible(a: usize, b: usize, floor: f32) -> bool {
    let hi = a.max(b);
    if hi == 0 {
        return true;
    }
    (a.min(b) as f32) >= floor * (hi as f32)
}

/// Early-exit banded Levenshtein similarity in `[0.0, 1.0]`, returning `0.0` if below `floor`.
pub fn normalized_similarity(a: &[u16], b: &[u16], floor: f32) -> f32 {
    let max_len = a.len().max(b.len());
    if max_len == 0 {
        return 1.0;
    }
    let limit = ((max_len as f32) * (1.0 - floor)).floor().max(0.0) as usize;
    let dist = bounded_levenshtein(a, b, limit);
    if dist > limit {
        0.0
    } else {
        1.0 - (dist as f32) / (max_len as f32)
    }
}

fn bounded_levenshtein(a: &[u16], b: &[u16], limit: usize) -> usize {
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let diff = long.len() - short.len();
    if diff > limit {
        return limit + 1;
    }
    let m = short.len();
    let mut prev: Vec<usize> = (0..=m).collect();
    let mut cur = vec![0usize; m + 1];
    for (i, &lx) in long.iter().enumerate() {
        let row = i + 1;
        let lo = row.saturating_sub(limit).max(1);
        let hi = (row + limit).min(m);
        if lo > hi {
            return limit + 1;
        }
        cur[0] = row;
        if lo > 1 {
            cur[lo - 1] = limit + 1;
        }
        let mut row_min = limit + 1;
        for j in lo..=hi {
            let cost = usize::from(lx != short[j - 1]);
            let del = prev[j].saturating_add(1);
            let ins = cur[j - 1].saturating_add(1);
            let sub = prev[j - 1].saturating_add(cost);
            let best = del.min(ins).min(sub);
            cur[j] = best;
            if best < row_min {
                row_min = best;
            }
        }
        if hi < m {
            cur[hi + 1] = limit + 1;
        }
        if row_min > limit {
            return limit + 1;
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[m]
}
