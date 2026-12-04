//! Register-family, Win64 volatility, and register-state helpers for composite pattern recognisers.

use std::collections::{BTreeSet, HashMap};

use crate::systems::pattern_generator::decoded_insn::{
    REG_AL, REG_AX, REG_BL, REG_BP, REG_BPL, REG_BX, REG_CL, REG_CX, REG_DI, REG_DIL, REG_DL,
    REG_DX, REG_EAX, REG_EBP, REG_EBX, REG_ECX, REG_EDI, REG_EDX, REG_ESI, REG_R8, REG_R8B,
    REG_R8D, REG_R8W, REG_R9, REG_R9B, REG_R9D, REG_R9W, REG_R10, REG_R10B, REG_R10D, REG_R10W,
    REG_R11, REG_R11B, REG_R11D, REG_R11W, REG_R12, REG_R12B, REG_R12D, REG_R12W, REG_R13,
    REG_R13B, REG_R13D, REG_R13W, REG_R14, REG_R14B, REG_R14D, REG_R14W, REG_R15, REG_R15B,
    REG_R15D, REG_R15W, REG_RAX, REG_RBP, REG_RBX, REG_RCX, REG_RDI, REG_RDX, REG_RSI, REG_SI,
    REG_SIL, RegId,
};

pub(in crate::systems::pattern_generator::patterns) fn byte_reg_of(reg: RegId) -> Option<RegId> {
    match reg {
        REG_EBX | REG_RBX => Some(REG_BL),
        REG_EDX | REG_RDX => Some(REG_DL),
        REG_ESI | REG_RSI => Some(REG_SIL),
        REG_EDI | REG_RDI => Some(REG_DIL),
        REG_EBP | REG_RBP => Some(REG_BPL),
        REG_R12D | REG_R12 => Some(REG_R12B),
        REG_R13D | REG_R13 => Some(REG_R13B),
        REG_R14D | REG_R14 => Some(REG_R14B),
        REG_R15D | REG_R15 => Some(REG_R15B),
        _ => None,
    }
}

pub(in crate::systems::pattern_generator::patterns) fn reg_family(
    reg: RegId,
) -> Option<&'static [RegId]> {
    match reg {
        REG_RAX | REG_EAX | REG_AX | REG_AL => Some(&[REG_RAX, REG_EAX, REG_AX, REG_AL]),
        REG_RCX | REG_ECX | REG_CX | REG_CL => Some(&[REG_RCX, REG_ECX, REG_CX, REG_CL]),
        REG_RDX | REG_EDX | REG_DX | REG_DL => Some(&[REG_RDX, REG_EDX, REG_DX, REG_DL]),
        REG_RBX | REG_EBX | REG_BX | REG_BL => Some(&[REG_RBX, REG_EBX, REG_BX, REG_BL]),
        REG_RSI | REG_ESI | REG_SI | REG_SIL => Some(&[REG_RSI, REG_ESI, REG_SI, REG_SIL]),
        REG_RDI | REG_EDI | REG_DI | REG_DIL => Some(&[REG_RDI, REG_EDI, REG_DI, REG_DIL]),
        REG_RBP | REG_EBP | REG_BP | REG_BPL => Some(&[REG_RBP, REG_EBP, REG_BP, REG_BPL]),
        REG_R8 | REG_R8D | REG_R8W | REG_R8B => Some(&[REG_R8, REG_R8D, REG_R8W, REG_R8B]),
        REG_R9 | REG_R9D | REG_R9W | REG_R9B => Some(&[REG_R9, REG_R9D, REG_R9W, REG_R9B]),
        REG_R10 | REG_R10D | REG_R10W | REG_R10B => Some(&[REG_R10, REG_R10D, REG_R10W, REG_R10B]),
        REG_R11 | REG_R11D | REG_R11W | REG_R11B => Some(&[REG_R11, REG_R11D, REG_R11W, REG_R11B]),
        REG_R12 | REG_R12D | REG_R12W | REG_R12B => Some(&[REG_R12, REG_R12D, REG_R12W, REG_R12B]),
        REG_R13 | REG_R13D | REG_R13W | REG_R13B => Some(&[REG_R13, REG_R13D, REG_R13W, REG_R13B]),
        REG_R14 | REG_R14D | REG_R14W | REG_R14B => Some(&[REG_R14, REG_R14D, REG_R14W, REG_R14B]),
        REG_R15 | REG_R15D | REG_R15W | REG_R15B => Some(&[REG_R15, REG_R15D, REG_R15W, REG_R15B]),
        _ => None,
    }
}

pub(in crate::systems::pattern_generator::patterns) fn is_volatile_reg(reg: RegId) -> bool {
    matches!(
        reg,
        REG_RAX
            | REG_EAX
            | REG_AX
            | REG_AL
            | REG_RCX
            | REG_ECX
            | REG_CX
            | REG_CL
            | REG_RDX
            | REG_EDX
            | REG_DX
            | REG_DL
            | REG_R8
            | REG_R8D
            | REG_R8W
            | REG_R8B
            | REG_R9
            | REG_R9D
            | REG_R9W
            | REG_R9B
            | REG_R10
            | REG_R10D
            | REG_R10W
            | REG_R10B
            | REG_R11
            | REG_R11D
            | REG_R11W
            | REG_R11B
    )
}

pub(in crate::systems::pattern_generator::patterns) fn is_callee_saved_64(reg: RegId) -> bool {
    matches!(
        reg,
        REG_RBX | REG_RSI | REG_RDI | REG_RBP | REG_R12 | REG_R13 | REG_R14 | REG_R15
    )
}

pub(in crate::systems::pattern_generator::patterns) fn clear_reg_state(
    reg: RegId,
    zero_regs: &mut BTreeSet<RegId>,
    neg1_regs: &mut BTreeSet<RegId>,
    lea_regs: &mut HashMap<RegId, u64>,
    loaded_ptrs: &mut HashMap<RegId, u64>,
) {
    if let Some(fam) = reg_family(reg) {
        for &r in fam {
            zero_regs.remove(&r);
            neg1_regs.remove(&r);
            lea_regs.remove(&r);
            loaded_ptrs.remove(&r);
        }
    } else {
        zero_regs.remove(&reg);
        neg1_regs.remove(&reg);
        lea_regs.remove(&reg);
        loaded_ptrs.remove(&reg);
    }
}

pub(in crate::systems::pattern_generator::patterns) fn clobber_volatiles(
    zero_regs: &mut BTreeSet<RegId>,
    neg1_regs: &mut BTreeSet<RegId>,
    lea_regs: &mut HashMap<RegId, u64>,
    loaded_ptrs: &mut HashMap<RegId, u64>,
    rcx_offset: &mut Option<u64>,
) {
    zero_regs.retain(|&r| !is_volatile_reg(r));
    neg1_regs.retain(|&r| !is_volatile_reg(r));
    lea_regs.retain(|&r, _| !is_volatile_reg(r));
    loaded_ptrs.retain(|&r, _| !is_volatile_reg(r));
    *rcx_offset = None;
}
