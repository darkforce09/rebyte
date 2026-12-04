//! `xchg`, `test` ref-increment copy, `add`, `xor`, SIMD zero, and `lea` handlers on [`CtorScanState`].

use super::state::{CVal, CtorScanState, CtorStep, RefSrc, SlotKind};
use crate::engines::binary::orig_image::OrigImage;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, INS_INC, INS_JE, Op, REG_INVALID, REG_XMM0, REG_XMM1, REG_XMM2, REG_XMM3,
    REG_XMM4, REG_XMM5, imm_of, is_image_va,
};

impl CtorScanState {
    pub(super) fn scan_xchg(&mut self, insn: &DecodedInsn) -> Option<()> {
        let (mem_op, reg_op) = match (insn.ops[0], insn.ops[1]) {
            (m @ Op::Mem { .. }, Op::Reg(r)) | (Op::Reg(r), m @ Op::Mem { .. }) => (m, r),
            _ => return None,
        };
        let Op::Mem {
            base,
            index: REG_INVALID,
            disp,
            size: 4,
            segment: REG_INVALID,
            ..
        } = mem_op
        else {
            return None;
        };
        let Some(CVal::ThisPlus(base_off)) = self.regs.get(&base).copied() else {
            return None;
        };
        if !matches!(self.regs.get(&reg_op), Some(CVal::Zero)) {
            return None;
        }
        let total = (base_off as i64).checked_add(disp)?;
        if !(0..0x10000).contains(&total) {
            return None;
        }
        self.steps.push(CtorStep::InterlockedZero {
            offset: total as u64,
        });
        self.remove_reg_family(reg_op);
        self.write_count += 1;
        Some(())
    }

    pub(super) fn scan_test_ref_inc(&mut self, insns: &[DecodedInsn], i: usize) -> Option<()> {
        let Op::Reg(ptr_reg) = insns[i].ops[0] else {
            return None;
        };
        let je = insns.get(i + 1)?;
        if !je.is_plain(INS_JE) || je.ops.len() != 1 {
            return None;
        }
        let skip_addr = imm_of(&je.ops[0])? as u64;
        let inc_insn = insns.get(i + 2)?;
        if !inc_insn.is_lock(INS_INC) || inc_insn.ops.len() != 1 {
            return None;
        }
        let Op::Mem {
            base,
            index: REG_INVALID,
            disp: ref_off,
            size: 4,
            segment: REG_INVALID,
            ..
        } = inc_insn.ops[0]
        else {
            return None;
        };
        if base != ptr_reg
            || !matches!(ref_off, 0 | 8)
            || insns.get(i + 3).map(|x| x.address) != Some(skip_addr)
        {
            return None;
        }
        let src = match *self.regs.get(&ptr_reg)? {
            CVal::RipLoad { va, size: 8 } => RefSrc::GlobalPtr(va),
            CVal::ArgDeref { slot, offset } => {
                if !self.record_slot(slot, SlotKind::Int(8)) {
                    return None;
                }
                RefSrc::ArgPtrDeref { slot, offset }
            }
            _ => return None,
        };
        let idx = self.ref_copy_count;
        self.ref_copy_count += 1;
        self.steps.push(CtorStep::RefIncCopy { idx, src, ref_off });
        self.set_reg_family(ptr_reg, CVal::RefCopy { idx });
        Some(())
    }

    pub(super) fn scan_add(&mut self, insn: &DecodedInsn) -> Option<()> {
        let Op::Reg(dst) = insn.ops[0] else {
            return None;
        };
        let delta = imm_of(&insn.ops[1])?;
        let Some(CVal::ThisPlus(base_off)) = self.regs.get(&dst).copied() else {
            return None;
        };
        let next = (base_off as i64).checked_add(delta)?;
        if !(0..0x10000).contains(&next) {
            return None;
        }
        self.set_reg_family(dst, CVal::ThisPlus(next as u64));
        if let Some(s) = Self::arg_slot_of_dst(dst) {
            self.call_arg_written[s] = true;
        }
        Some(())
    }

    pub(super) fn scan_xor(&mut self, insn: &DecodedInsn) -> Option<()> {
        let Op::Reg(r) = insn.ops[0] else {
            return None;
        };
        self.set_reg_family(r, CVal::Zero);
        if let Some(s) = Self::arg_slot_of_dst(r) {
            self.call_arg_written[s] = true;
        }
        Some(())
    }

    pub(super) fn scan_xor_xmm(&mut self, insn: &DecodedInsn) -> Option<()> {
        let Op::Reg(r) = insn.ops[0] else {
            return None;
        };
        if matches!(
            r,
            REG_XMM0 | REG_XMM1 | REG_XMM2 | REG_XMM3 | REG_XMM4 | REG_XMM5
        ) {
            self.regs.insert(r, CVal::Zero);
            if let Some(s) = Self::arg_slot_of_dst(r) {
                self.call_arg_written[s] = true;
            }
            Some(())
        } else {
            None
        }
    }

    pub(super) fn scan_lea(&mut self, image: &OrigImage, insn: &DecodedInsn) -> Option<()> {
        let Op::Reg(dst) = insn.ops[0] else {
            return None;
        };
        match insn.ops[1] {
            Op::RipMem { target, .. } if is_image_va(image, target) => {
                self.set_reg_family(dst, CVal::RipAddr(target));
                if let Some(s) = Self::arg_slot_of_dst(dst) {
                    self.call_arg_written[s] = true;
                }
                Some(())
            }
            Op::Mem {
                base,
                index: REG_INVALID,
                disp,
                segment: REG_INVALID,
                ..
            } => {
                let Some(CVal::ThisPlus(base_off)) = self.regs.get(&base).copied() else {
                    return None;
                };
                let total = (base_off as i64).checked_add(disp)?;
                if !(0..0x10000).contains(&total) {
                    return None;
                }
                self.set_reg_family(dst, CVal::ThisPlus(total as u64));
                if let Some(s) = Self::arg_slot_of_dst(dst) {
                    self.call_arg_written[s] = true;
                }
                Some(())
            }
            _ => None,
        }
    }
}
