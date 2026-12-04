//! Straight-line prologue and destructor-body scan before the scalar-delete guard.

use std::collections::{BTreeSet, HashMap};

use super::byte_reg_of;
use crate::engines::binary::orig_image::OrigImage;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, INS_ADD, INS_CALL, INS_LEA, INS_MOV, INS_PUSH, INS_SUB, INS_XOR, Op, REG_AL,
    REG_AX, REG_DL, REG_EAX, REG_EDX, REG_INVALID, REG_R8, REG_R8B, REG_R8D, REG_R8W, REG_R9,
    REG_R9B, REG_R9D, REG_R9W, REG_R10, REG_R10B, REG_R10D, REG_R10W, REG_R11, REG_R11B, REG_R11D,
    REG_R11W, REG_RAX, REG_RCX, REG_RDX, REG_RSP, RegId, imm_of, is_code_va, is_image_va, reg_is,
};

#[derive(Clone, Debug)]
pub(super) enum DtorStep {
    WriteVft { offset: u64, vft_va: u64 },
    CallDtor { offset: u64, target: u64 },
    WriteZero { offset: u64, size: u8 },
}

pub(super) struct ScanResult {
    pub(super) saved_this: RegId,
    pub(super) rcx_offset: Option<u64>,
    pub(super) steps: Vec<DtorStep>,
}

fn is_this_base(base: RegId, saved_this: Option<RegId>, rcx_off: Option<u64>) -> Option<u64> {
    if saved_this == Some(base) {
        Some(0)
    } else if base == REG_RCX {
        rcx_off
    } else {
        None
    }
}

pub(super) fn scan_prefix(
    image: &OrigImage,
    prefix_insns: &[DecodedInsn],
    flag_byte_reg: RegId,
) -> Option<ScanResult> {
    // Track `saved_this`, `saved_flags`, RIP-loaded addresses, zeroed regs, and current `rcx` offset.
    let mut saved_this: Option<RegId> = None;
    let mut saved_flags_byte: RegId = REG_DL;
    let mut lea_regs: HashMap<RegId, u64> = HashMap::new();
    let mut zero_regs: BTreeSet<RegId> = BTreeSet::new();
    let mut rcx_offset: Option<u64> = Some(0);
    let mut steps: Vec<DtorStep> = Vec::new();

    for insn in prefix_insns {
        match insn.plain_mnemonic()? {
            INS_PUSH | INS_SUB => {}
            INS_XOR if insn.ops.len() == 2 && insn.ops[0] == insn.ops[1] => {
                if let Op::Reg(r) = insn.ops[0] {
                    lea_regs.remove(&r);
                    match r {
                        REG_EAX | REG_RAX => {
                            for sub in [REG_RAX, REG_EAX, REG_AX, REG_AL] {
                                zero_regs.insert(sub);
                            }
                        }
                        REG_R8D | REG_R8 => {
                            for sub in [REG_R8, REG_R8D, REG_R8W, REG_R8B] {
                                zero_regs.insert(sub);
                            }
                        }
                        REG_R9D | REG_R9 => {
                            for sub in [REG_R9, REG_R9D, REG_R9W, REG_R9B] {
                                zero_regs.insert(sub);
                            }
                        }
                        REG_R10D | REG_R10 => {
                            for sub in [REG_R10, REG_R10D, REG_R10W, REG_R10B] {
                                zero_regs.insert(sub);
                            }
                        }
                        REG_R11D | REG_R11 => {
                            for sub in [REG_R11, REG_R11D, REG_R11W, REG_R11B] {
                                zero_regs.insert(sub);
                            }
                        }
                        _ => return None,
                    }
                } else {
                    return None;
                }
            }
            INS_ADD if insn.ops.len() == 2 && reg_is(&insn.ops[0], REG_RCX) => {
                let delta = imm_of(&insn.ops[1])?;
                let cur = rcx_offset?;
                let next = (cur as i64).checked_add(delta)?;
                if !(0..0x10000).contains(&next) {
                    return None;
                }
                rcx_offset = Some(next as u64);
            }
            INS_MOV if insn.ops.len() == 2 => {
                // Saving callee-saved reg to shadow space `[rsp+...]`
                if matches!(insn.ops[0], Op::Mem { base: REG_RSP, .. }) {
                    continue;
                }
                if reg_is(&insn.ops[1], REG_RCX)
                    && rcx_offset == Some(0)
                    && saved_this.is_none()
                    && let Op::Reg(r) = insn.ops[0]
                {
                    saved_this = Some(r);
                    continue;
                }
                if let (Op::Reg(REG_RCX), Op::Reg(src)) = (insn.ops[0], insn.ops[1])
                    && saved_this == Some(src)
                {
                    rcx_offset = Some(0);
                    continue;
                }
                if (reg_is(&insn.ops[1], REG_EDX) || reg_is(&insn.ops[1], REG_RDX))
                    && let Op::Reg(r) = insn.ops[0]
                    && let Some(b) = byte_reg_of(r)
                {
                    saved_flags_byte = b;
                    continue;
                }
                // `mov [this + off], reg/0`
                if let Op::Mem {
                    base,
                    index: REG_INVALID,
                    disp,
                    size,
                    segment: REG_INVALID,
                    ..
                } = insn.ops[0]
                    && let Some(base_off) = is_this_base(base, saved_this, rcx_offset)
                {
                    let total_off = (base_off as i64).checked_add(disp)?;
                    if !(0..0x10000).contains(&total_off) {
                        return None;
                    }
                    let offset = total_off as u64;
                    match insn.ops[1] {
                        Op::Reg(src) if size == 8 && lea_regs.contains_key(&src) => {
                            steps.push(DtorStep::WriteVft {
                                offset,
                                vft_va: lea_regs[&src],
                            });
                            continue;
                        }
                        Op::Reg(src)
                            if matches!(size, 1 | 2 | 4 | 8) && zero_regs.contains(&src) =>
                        {
                            steps.push(DtorStep::WriteZero { offset, size });
                            continue;
                        }
                        Op::Imm(0) if matches!(size, 1 | 2 | 4 | 8) => {
                            steps.push(DtorStep::WriteZero { offset, size });
                            continue;
                        }
                        _ => return None,
                    }
                }
                return None;
            }
            INS_LEA if insn.ops.len() == 2 => {
                if let (Op::Reg(dst), Op::RipMem { target, .. }) = (insn.ops[0], insn.ops[1])
                    && is_image_va(image, target)
                {
                    zero_regs.remove(&dst);
                    lea_regs.insert(dst, target);
                    continue;
                }
                if let (
                    Op::Reg(REG_RCX),
                    Op::Mem {
                        base,
                        index: REG_INVALID,
                        disp,
                        segment: REG_INVALID,
                        ..
                    },
                ) = (insn.ops[0], insn.ops[1])
                    && let Some(base_off) = is_this_base(base, saved_this, rcx_offset)
                {
                    let total_off = (base_off as i64).checked_add(disp)?;
                    if !(0..0x10000).contains(&total_off) {
                        return None;
                    }
                    rcx_offset = Some(total_off as u64);
                    continue;
                }
                return None;
            }
            INS_CALL if insn.ops.len() == 1 => {
                let target = imm_of(&insn.ops[0])? as u64;
                if !is_code_va(image, target) {
                    return None;
                }
                let offset = rcx_offset?;
                steps.push(DtorStep::CallDtor { offset, target });
                // Volatile registers are clobbered by the call.
                rcx_offset = None;
                lea_regs.clear();
                zero_regs.clear();
            }
            _ => return None,
        }
    }

    let saved_this = saved_this?;
    if flag_byte_reg != saved_flags_byte || steps.is_empty() {
        return None;
    }

    Some(ScanResult {
        saved_this,
        rcx_offset,
        steps,
    })
}
