//! `mov` instruction handler on [`DtorScanState`].

use super::DtorScanState;
use super::cleanup_actions::CompStep;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, Op, REG_EDX, REG_INVALID, REG_RAX, REG_RCX, REG_RDX, REG_RSP, reg_is,
};
use crate::systems::pattern_generator::patterns::registers::{byte_reg_of, is_callee_saved_64};

impl DtorScanState {
    pub(super) fn scan_mov(&mut self, insn: &DecodedInsn) -> Option<()> {
        // Prologue stack save `mov [rsp + ...], reg`
        if matches!(insn.ops[0], Op::Mem { base: REG_RSP, .. }) {
            return Some(());
        }
        // Epilogue callee-saved restore `mov reg, [rsp + ...]`
        if let (Op::Reg(dst), Op::Mem { base: REG_RSP, .. }) = (insn.ops[0], insn.ops[1])
            && is_callee_saved_64(dst)
        {
            self.clear_reg(dst);
            if self.saved_this == Some(dst) {
                self.saved_this = None;
            }
            return Some(());
        }
        // Return `this`: `mov rax, saved_this` (or `rcx` at offset 0)
        if reg_is(&insn.ops[0], REG_RAX)
            && let Op::Reg(src) = insn.ops[1]
            && (self.saved_this == Some(src) || (src == REG_RCX && self.rcx_offset == Some(0)))
        {
            self.clear_reg(REG_RAX);
            self.returns_this = true;
            return Some(());
        }
        // Save `this`: `mov reg, rcx`
        if reg_is(&insn.ops[1], REG_RCX)
            && self.rcx_offset == Some(0)
            && self.saved_this.is_none()
            && let Op::Reg(dst) = insn.ops[0]
            && is_callee_saved_64(dst)
        {
            self.clear_reg(dst);
            self.saved_this = Some(dst);
            return Some(());
        }
        // Reload `rcx` from `saved_this`
        if let (Op::Reg(REG_RCX), Op::Reg(src)) = (insn.ops[0], insn.ops[1])
            && self.saved_this == Some(src)
        {
            self.clear_reg(REG_RCX);
            self.rcx_offset = Some(0);
            return Some(());
        }
        // Save `flags`: `mov reg, edx/rdx`
        if self.flags_live_in_dl
            && self.saved_flags_byte.is_none()
            && (reg_is(&insn.ops[1], REG_EDX) || reg_is(&insn.ops[1], REG_RDX))
            && let Op::Reg(dst) = insn.ops[0]
            && let Some(b) = byte_reg_of(dst)
        {
            self.clear_reg(dst);
            self.saved_flags_byte = Some(b);
            return Some(());
        }
        // Load constant `-1`: `mov reg, 0xffffffff` / `-1`
        if let (Op::Reg(dst), Op::Imm(v)) = (insn.ops[0], insn.ops[1])
            && (v == -1 || v as u32 == 0xffff_ffff)
        {
            self.clear_reg(dst);
            if dst == REG_RDX || dst == REG_EDX {
                self.flags_live_in_dl = false;
            }
            self.neg1_regs.insert(dst);
            return Some(());
        }
        // Copy constant `-1` between registers: `mov dst, src`
        if let (Op::Reg(dst), Op::Reg(src)) = (insn.ops[0], insn.ops[1])
            && self.neg1_regs.contains(&src)
        {
            self.clear_reg(dst);
            self.neg1_regs.insert(dst);
            return Some(());
        }
        // Load 8-byte member pointer from `this + off`: `mov reg, [this + off]`
        if let (
            Op::Reg(dst),
            Op::Mem {
                base,
                index: REG_INVALID,
                disp,
                size: 8,
                segment: REG_INVALID,
                ..
            },
        ) = (insn.ops[0], insn.ops[1])
            && let Some(base_off) = self.is_this_base(base)
            && self.saved_this != Some(dst)
        {
            let total_off = (base_off as i64).checked_add(disp)?;
            if !(0..0x10000).contains(&total_off) {
                return None;
            }
            self.clear_reg(dst);
            if dst == REG_RCX {
                self.rcx_offset = None;
            }
            if dst == REG_RDX {
                self.flags_live_in_dl = false;
            }
            self.loaded_ptrs.insert(dst, total_off as u64);
            return Some(());
        }
        // Store vftable or zero to `[this + off]`
        if let Op::Mem {
            base,
            index: REG_INVALID,
            disp,
            size,
            segment: REG_INVALID,
            ..
        } = insn.ops[0]
            && let Some(base_off) = self.is_this_base(base)
        {
            let total_off = (base_off as i64).checked_add(disp)?;
            if !(0..0x10000).contains(&total_off) {
                return None;
            }
            let offset = total_off as u64;
            match insn.ops[1] {
                Op::Reg(src) if size == 8 && self.lea_regs.contains_key(&src) => {
                    self.steps.push(CompStep::WriteVft {
                        offset,
                        vft_va: self.lea_regs[&src],
                    });
                    return Some(());
                }
                Op::Reg(src) if matches!(size, 1 | 2 | 4 | 8) && self.zero_regs.contains(&src) => {
                    self.steps.push(CompStep::WriteZero { offset, size });
                    return Some(());
                }
                Op::Imm(0) if matches!(size, 1 | 2 | 4 | 8) => {
                    self.steps.push(CompStep::WriteZero { offset, size });
                    return Some(());
                }
                _ => return None,
            }
        }
        None
    }
}
