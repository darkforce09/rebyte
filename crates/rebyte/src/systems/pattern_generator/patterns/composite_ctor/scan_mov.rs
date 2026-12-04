//! `mov` instruction handler on [`CtorScanState`].

use super::state::{CVal, CtorScanState, CtorStep, SlotKind};
use crate::engines::binary::orig_image::OrigImage;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, Op, REG_INVALID, REG_RAX, REG_RSP, is_image_va,
};
use crate::systems::pattern_generator::patterns::registers::is_callee_saved_64;

impl CtorScanState {
    pub(super) fn scan_mov(&mut self, image: &OrigImage, insn: &DecodedInsn) -> Option<()> {
        // Prologue stack save `mov [rsp + ...], reg`
        if matches!(insn.ops[0], Op::Mem { base: REG_RSP, .. }) {
            return Some(());
        }
        // Epilogue restore `mov reg, [rsp + ...]`
        if let (Op::Reg(dst), Op::Mem { base: REG_RSP, .. }) = (insn.ops[0], insn.ops[1])
            && is_callee_saved_64(dst)
        {
            self.remove_reg_family(dst);
            return Some(());
        }
        // Load 8-byte global pointer `mov reg, [rip + DAT]`
        if let (Op::Reg(dst), Op::RipMem { target, size: 8 }) = (insn.ops[0], insn.ops[1])
            && is_image_va(image, target)
        {
            self.set_reg_family(
                dst,
                CVal::RipLoad {
                    va: target,
                    size: 8,
                },
            );
            if let Some(s) = Self::arg_slot_of_dst(dst) {
                self.call_arg_written[s] = true;
            }
            return Some(());
        }
        // Load 8-byte pointer through incoming arg pointer `mov reg, [arg_reg + disp]`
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
            && (0..0x1000).contains(&disp)
            && let Some(CVal::ArgInt { slot, size: 8 }) = self.regs.get(&base).copied()
        {
            self.set_reg_family(
                dst,
                CVal::ArgDeref {
                    slot,
                    offset: disp as u64,
                },
            );
            if let Some(s) = Self::arg_slot_of_dst(dst) {
                self.call_arg_written[s] = true;
            }
            return Some(());
        }
        // Immediate load `mov reg, imm`
        if let (Op::Reg(dst), Op::Imm(v)) = (insn.ops[0], insn.ops[1]) {
            self.set_reg_family(dst, CVal::Imm(v as u64));
            if let Some(s) = Self::arg_slot_of_dst(dst) {
                self.call_arg_written[s] = true;
            }
            return Some(());
        }
        // Register-to-register move `mov dst, src`
        if let (Op::Reg(dst), Op::Reg(src)) = (insn.ops[0], insn.ops[1]) {
            let val = *self.regs.get(&src)?;
            if dst == REG_RAX && matches!(val, CVal::ThisPlus(0)) {
                self.returns_this = true;
            }
            self.set_reg_family(dst, val);
            if let Some(s) = Self::arg_slot_of_dst(dst) {
                self.call_arg_written[s] = true;
            }
            return Some(());
        }
        // Store into `[this + off]`
        if let Op::Mem {
            base,
            index: REG_INVALID,
            disp,
            size,
            segment: REG_INVALID,
            ..
        } = insn.ops[0]
            && matches!(size, 1 | 2 | 4 | 8)
        {
            let Some(CVal::ThisPlus(base_off)) = self.regs.get(&base).copied() else {
                return None;
            };
            let total = (base_off as i64).checked_add(disp)?;
            if !(0..0x10000).contains(&total) {
                return None;
            }
            let off = total as u64;
            let val = match insn.ops[1] {
                Op::Imm(0) => CVal::Zero,
                Op::Imm(v) => CVal::Imm(v as u64),
                Op::Reg(src) => {
                    let rv = *self.regs.get(&src)?;
                    if let CVal::ArgInt { slot, size: asz } = rv
                        && !self.record_slot(slot, SlotKind::Int(asz.max(size)))
                    {
                        return None;
                    }
                    rv
                }
                _ => return None,
            };
            if size == 8
                && !off.is_multiple_of(8)
                && off.is_multiple_of(4)
                && matches!(val, CVal::Zero)
            {
                self.steps.push(CtorStep::Write {
                    offset: off,
                    size: 4,
                    val: CVal::Zero,
                });
                self.steps.push(CtorStep::Write {
                    offset: off + 4,
                    size: 4,
                    val: CVal::Zero,
                });
                self.write_count += 2;
            } else {
                self.steps.push(CtorStep::Write {
                    offset: off,
                    size,
                    val,
                });
                self.write_count += 1;
            }
            return Some(());
        }
        None
    }
}
