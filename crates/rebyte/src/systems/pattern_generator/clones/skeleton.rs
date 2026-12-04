//! Normalized instruction and control-flow skeletons for exact and constant-varying clone matching.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use super::super::MAX_CLONE_BYTES;
use super::super::decoded_insn::{
    self as decode, DecodedInsn, INS_ADDSD, INS_ADDSS, INS_ANDPD, INS_ANDPS, INS_CALL, INS_COMISD,
    INS_COMISS, INS_CVTSD2SS, INS_CVTSS2SD, INS_DIVSD, INS_DIVSS, INS_INT, INS_INT3, INS_JA,
    INS_JAE, INS_JB, INS_JBE, INS_JCXZ, INS_JE, INS_JECXZ, INS_JG, INS_JGE, INS_JL, INS_JLE,
    INS_JMP, INS_JNE, INS_JNO, INS_JNP, INS_JNS, INS_JO, INS_JP, INS_JRCXZ, INS_JS, INS_LEA,
    INS_LOOP, INS_LOOPE, INS_LOOPNE, INS_MAXSD, INS_MAXSS, INS_MINSD, INS_MINSS, INS_MOVAPD,
    INS_MOVAPS, INS_MOVD, INS_MOVDQA, INS_MOVDQU, INS_MOVQ, INS_MOVSD, INS_MOVSS, INS_MOVUPD,
    INS_MOVUPS, INS_MULSD, INS_MULSS, INS_ORPD, INS_ORPS, INS_RET, INS_RETF, INS_RETFQ, INS_ROL,
    INS_ROR, INS_SAL, INS_SAR, INS_SHL, INS_SHR, INS_SUBSD, INS_SUBSS, INS_UCOMISD, INS_UCOMISS,
    INS_XORPD, INS_XORPS, Op, REG_EBP, REG_ESP, REG_RBP, REG_RSP, RegId, is_code_va,
};
use super::skeleton_match::{hash_t3_key, hash_t23_key, is_stack_base};
use crate::engines::binary::orig_image::OrigImage;

/// Minimum function byte size eligible for clone propagation (tiny `<16 B` functions
/// are already handled by pattern recognisers and carry too little CFG signal).
pub(super) const MIN_CLONE_BYTES: usize = 16;

/// Normalized operand inside a parameterized function skeleton (`Copy`, zero heap allocations).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum NormOp {
    Reg(RegId),
    Imm(i64),
    /// Internal jump target normalized to the destination instruction index.
    RelTarget(usize),
    /// Direct `call` or external tail-`jmp` target parameterized by first-seen slot.
    FnSlot(u16),
    /// RIP-relative reference parameterized by `(slot, size, section_writable)`.
    DatSlot(u16, u8, bool),
    /// Exact non-parameterizable read-only scalar/vector constant bytes `(padded_bytes, len)`.
    ConstBytes([u8; 16], u8),
    /// Constant-varying parameterized distinctive integer immediate (`|imm| >= 3`, non-stack).
    ImmSlot(u16),
    /// Constant-varying parameterized read-only scalar float/double constant `(slot, size)`.
    ConstSlot(u16, u8),
    Mem {
        base: RegId,
        index: RegId,
        scale: i32,
        disp: i64,
        size: u8,
        segment: RegId,
    },
    Other(u64),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct NormInsn {
    pub(super) mnemonic: u32,
    pub(super) prefix0: u8,
    pub(super) ops: Vec<NormOp>,
}

/// Canonical parameterized structural skeleton plus ordered slot tables.
///
/// `insns` stores one T2-parameterized instruction stream (`ImmSlot` / `ConstSlot`).
/// Exact-clone matching requires `insns`, `imm_slots`, and `const_slots` to all match
/// (keyed by `key_hash`); constant-varying (T2) matching requires `insns` to match with
/// differing `imm_slots` or `const_slots` (keyed by `t2_key_hash`).
#[derive(Debug, Clone)]
pub(super) struct FunctionSkeleton {
    pub(super) key_hash: u64,
    pub(super) t2_key_hash: u64,
    /// T3 skeleton hash: zeroes non-stack memory displacements so struct-offset-shifted clones match.
    pub(super) t3_key_hash: u64,
    /// T2+T3 skeleton hash: zeroes non-stack displacements AND leaves constant slots unpinned.
    pub(super) t23_key_hash: u64,
    pub(super) insns: Vec<NormInsn>,
    pub(super) fn_slots: Vec<u64>,
    pub(super) dat_slots: Vec<u64>,
    pub(super) imm_slots: Vec<i64>,
    pub(super) const_slots: Vec<Vec<u8>>,
    /// Ordered non-stack memory displacements (`base` not RSP/RBP/ESP/EBP, `disp >= 4`).
    pub(super) disp_slots: Vec<i64>,
}

fn hash_skeleton(insns: &[NormInsn]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    insns.hash(&mut hasher);
    hasher.finish()
}

fn hash_exact_key(t2_key_hash: u64, imm_slots: &[i64], const_slots: &[Vec<u8>]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    t2_key_hash.hash(&mut hasher);
    imm_slots.hash(&mut hasher);
    const_slots.hash(&mut hasher);
    hasher.finish()
}

fn is_branch_mnemonic(insn: &DecodedInsn) -> bool {
    insn.prefix0 == 0
        && matches!(
            insn.mnemonic,
            INS_JMP
                | INS_JA
                | INS_JAE
                | INS_JB
                | INS_JBE
                | INS_JCXZ
                | INS_JECXZ
                | INS_JRCXZ
                | INS_JE
                | INS_JG
                | INS_JGE
                | INS_JL
                | INS_JLE
                | INS_JNE
                | INS_JNO
                | INS_JNP
                | INS_JNS
                | INS_JO
                | INS_JP
                | INS_JS
                | INS_LOOP
                | INS_LOOPE
                | INS_LOOPNE
        )
}

/// Returns true when a RIP-relative load from read-only memory fetches a literal
/// scalar/vector constant (e.g. `movss xmm0, [rip+f]`) whose numeric value must
/// match byte-for-byte rather than being parameterized as a `DAT_*` slot.
fn is_ro_scalar_const_load(
    insn: &DecodedInsn,
    op_idx: usize,
    mem_size: u8,
    writable: bool,
) -> bool {
    if writable
        || op_idx == 0
        || insn.prefix0 != 0
        || insn.mnemonic == INS_LEA
        || mem_size == 0
        || mem_size > 16
    {
        return false;
    }
    matches!(
        insn.mnemonic,
        INS_MOVSS
            | INS_MOVSD
            | INS_MOVAPS
            | INS_MOVUPS
            | INS_MOVAPD
            | INS_MOVUPD
            | INS_MOVDQA
            | INS_MOVDQU
            | INS_ADDSS
            | INS_SUBSS
            | INS_MULSS
            | INS_DIVSS
            | INS_ADDSD
            | INS_SUBSD
            | INS_MULSD
            | INS_DIVSD
            | INS_MAXSS
            | INS_MINSS
            | INS_MAXSD
            | INS_MINSD
            | INS_COMISS
            | INS_UCOMISS
            | INS_COMISD
            | INS_UCOMISD
            | INS_XORPS
            | INS_ANDPS
            | INS_ORPS
            | INS_XORPD
            | INS_ANDPD
            | INS_ORPD
            | INS_CVTSS2SD
            | INS_CVTSD2SS
            | INS_MOVD
            | INS_MOVQ
    )
}

/// Returns true when an integer immediate is safe to parameterize in constant-varying clones
/// (distinctive non-trivial constants, never stack frame sizes or tiny 0/1/2 literals).
fn is_parameterizable_imm(insn: &DecodedInsn, imm: i64) -> bool {
    if (-2..=2).contains(&imm) {
        return false;
    }
    if insn.prefix0 == 0
        && matches!(
            insn.mnemonic,
            INS_RET
                | INS_RETF
                | INS_RETFQ
                | INS_INT
                | INS_INT3
                | INS_SHL
                | INS_SHR
                | INS_SAR
                | INS_ROL
                | INS_ROR
                | INS_SAL
        )
    {
        return false;
    }
    if matches!(
        insn.ops.first(),
        Some(Op::Reg(REG_RSP | REG_ESP | REG_RBP | REG_EBP))
    ) {
        return false;
    }
    true
}

fn is_parameterizable_ro_float(raw: &[u8]) -> bool {
    if let Ok(arr) = <[u8; 4]>::try_from(raw) {
        let v = f32::from_le_bytes(arr);
        v.is_finite() && v != 0.0
    } else if let Ok(arr) = <[u8; 8]>::try_from(raw) {
        let v = f64::from_le_bytes(arr);
        v.is_finite() && v != 0.0
    } else {
        false
    }
}

/// Computes the canonical exact- and constant-varying-clone skeleton from already-decoded instructions.
pub(super) fn compute_skeleton_from_insns(
    image: &OrigImage,
    address: u64,
    size: usize,
    decoded: &[DecodedInsn],
) -> Option<FunctionSkeleton> {
    if !(MIN_CLONE_BYTES..=MAX_CLONE_BYTES as usize).contains(&size) || decoded.len() < 3 {
        return None;
    }
    let fn_end = decoded.last()?.end();
    let addr_to_idx: HashMap<u64, usize> = decoded
        .iter()
        .enumerate()
        .map(|(i, insn)| (insn.address, i))
        .collect();

    let mut fn_slots: Vec<u64> = Vec::new();
    let mut fn_map: HashMap<u64, u16> = HashMap::new();
    let mut dat_slots: Vec<u64> = Vec::new();
    let mut dat_map: HashMap<u64, u16> = HashMap::new();
    let mut imm_slots: Vec<i64> = Vec::new();
    let mut imm_map: HashMap<i64, u16> = HashMap::new();
    let mut const_slots: Vec<Vec<u8>> = Vec::new();
    let mut const_map: HashMap<Vec<u8>, u16> = HashMap::new();
    let mut disp_slots: Vec<i64> = Vec::new();

    let mut insns = Vec::with_capacity(decoded.len());
    for insn in decoded {
        let mut ops = Vec::with_capacity(insn.ops.len());
        for (op_idx, &op) in insn.ops.iter().enumerate() {
            let nop = match op {
                Op::Reg(r) => NormOp::Reg(r),
                Op::Imm(imm) => {
                    let target = imm as u64;
                    if insn.is_plain(INS_CALL) && op_idx == 0 && is_code_va(image, target) {
                        let slot = *fn_map.entry(target).or_insert_with(|| {
                            let id = fn_slots.len() as u16;
                            fn_slots.push(target);
                            id
                        });
                        NormOp::FnSlot(slot)
                    } else if is_branch_mnemonic(insn) && op_idx == 0 {
                        if target >= address && target < fn_end {
                            let dest_idx = *addr_to_idx.get(&target)?;
                            NormOp::RelTarget(dest_idx)
                        } else if insn.is_plain(INS_JMP) && is_code_va(image, target) {
                            let slot = *fn_map.entry(target).or_insert_with(|| {
                                let id = fn_slots.len() as u16;
                                fn_slots.push(target);
                                id
                            });
                            NormOp::FnSlot(slot)
                        } else {
                            return None;
                        }
                    } else if is_parameterizable_imm(insn, imm) {
                        let slot = *imm_map.entry(imm).or_insert_with(|| {
                            let id = imm_slots.len() as u16;
                            imm_slots.push(imm);
                            id
                        });
                        NormOp::ImmSlot(slot)
                    } else {
                        NormOp::Imm(imm)
                    }
                }
                Op::RipMem {
                    target,
                    size: mem_sz,
                } => {
                    let sec = image.section_of(target)?;
                    if is_ro_scalar_const_load(insn, op_idx, mem_sz, sec.writable) {
                        let raw = image.read(target, mem_sz as usize);
                        if is_parameterizable_ro_float(&raw) {
                            let slot = *const_map.entry(raw.clone()).or_insert_with(|| {
                                let id = const_slots.len() as u16;
                                const_slots.push(raw);
                                id
                            });
                            NormOp::ConstSlot(slot, mem_sz)
                        } else {
                            let mut buf = [0u8; 16];
                            let n = raw.len().min(16);
                            buf[..n].copy_from_slice(&raw[..n]);
                            NormOp::ConstBytes(buf, n as u8)
                        }
                    } else {
                        let slot = *dat_map.entry(target).or_insert_with(|| {
                            let id = dat_slots.len() as u16;
                            dat_slots.push(target);
                            id
                        });
                        NormOp::DatSlot(slot, mem_sz, sec.writable)
                    }
                }
                Op::Mem {
                    base,
                    index,
                    scale,
                    disp,
                    size: mem_sz,
                    segment,
                } => {
                    if !is_stack_base(base) && disp >= 4 {
                        disp_slots.push(disp);
                    }
                    NormOp::Mem {
                        base,
                        index,
                        scale,
                        disp,
                        size: mem_sz,
                        segment,
                    }
                }
                Op::Other(hash) => NormOp::Other(hash),
            };
            ops.push(nop);
        }
        insns.push(NormInsn {
            mnemonic: insn.mnemonic,
            prefix0: insn.prefix0,
            ops,
        });
    }

    let t2_key_hash = hash_skeleton(&insns);
    let key_hash = hash_exact_key(t2_key_hash, &imm_slots, &const_slots);
    let t3_key_hash = hash_t3_key(&insns, &imm_slots, &const_slots);
    let t23_key_hash = hash_t23_key(&insns);
    Some(FunctionSkeleton {
        key_hash,
        t2_key_hash,
        t3_key_hash,
        t23_key_hash,
        insns,
        fn_slots,
        dat_slots,
        imm_slots,
        const_slots,
        disp_slots,
    })
}

/// Computes the canonical exact-clone and constant-varying-clone skeleton of `(address, size)`.
pub(super) fn compute_skeleton(
    image: &OrigImage,
    address: u64,
    size: usize,
) -> Option<FunctionSkeleton> {
    if !(MIN_CLONE_BYTES..=MAX_CLONE_BYTES as usize).contains(&size) {
        return None;
    }
    let decoded = decode::decode(image, address, size)?;
    compute_skeleton_from_insns(image, address, size, &decoded)
}
