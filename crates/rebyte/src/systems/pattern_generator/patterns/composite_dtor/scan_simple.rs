//! Simple instruction handlers and register-state helpers on [`DtorScanState`].

use std::collections::{BTreeSet, HashMap};

use super::DtorScanState;
use super::cleanup_actions::CompStep;
use crate::engines::binary::orig_image::OrigImage;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, Op, REG_INVALID, REG_RCX, REG_RDX, RegId, imm_of, is_code_va, is_image_va,
};
use crate::systems::pattern_generator::patterns::registers::{
    clear_reg_state, clobber_volatiles, reg_family,
};

impl DtorScanState {
    pub(super) fn new() -> Self {
        Self {
            saved_this: None,
            saved_flags_byte: None,
            flags_live_in_dl: true,
            zero_regs: BTreeSet::new(),
            neg1_regs: BTreeSet::new(),
            lea_regs: HashMap::new(),
            loaded_ptrs: HashMap::new(),
            rcx_offset: Some(0),
            returns_this: false,
            has_delete_guard: false,
            has_cleanup_block: false,
            steps: Vec::new(),
        }
    }

    pub(super) fn is_this_base(&self, base: RegId) -> Option<u64> {
        if self.saved_this == Some(base) {
            Some(0)
        } else if base == REG_RCX {
            self.rcx_offset
        } else {
            None
        }
    }

    pub(super) fn clear_reg(&mut self, reg: RegId) {
        clear_reg_state(
            reg,
            &mut self.zero_regs,
            &mut self.neg1_regs,
            &mut self.lea_regs,
            &mut self.loaded_ptrs,
        );
    }

    pub(super) fn clobber_volatiles(&mut self) {
        clobber_volatiles(
            &mut self.zero_regs,
            &mut self.neg1_regs,
            &mut self.lea_regs,
            &mut self.loaded_ptrs,
            &mut self.rcx_offset,
        );
    }

    pub(super) fn scan_add_rcx(&mut self, insn: &DecodedInsn) -> Option<()> {
        let delta = imm_of(&insn.ops[1])?;
        let cur = self.rcx_offset?;
        let next = (cur as i64).checked_add(delta)?;
        if !(0..0x10000).contains(&next) {
            return None;
        }
        self.clear_reg(REG_RCX);
        self.rcx_offset = Some(next as u64);
        Some(())
    }

    pub(super) fn scan_xor(&mut self, insn: &DecodedInsn) -> Option<()> {
        let Op::Reg(r) = insn.ops[0] else {
            return None;
        };
        if self.saved_this == Some(r) {
            return None;
        }
        self.clear_reg(r);
        let fam = reg_family(r)?;
        for &sub in fam {
            self.zero_regs.insert(sub);
        }
        if fam.contains(&REG_RDX) {
            self.flags_live_in_dl = false;
        }
        if fam.contains(&REG_RCX) {
            self.rcx_offset = None;
        }
        Some(())
    }

    pub(super) fn scan_or_neg1(&mut self, insn: &DecodedInsn) -> Option<()> {
        let Op::Reg(r) = insn.ops[0] else {
            return None;
        };
        self.clear_reg(r);
        self.neg1_regs.insert(r);
        Some(())
    }

    pub(super) fn scan_lea(&mut self, image: &OrigImage, insn: &DecodedInsn) -> Option<()> {
        if let (Op::Reg(dst), Op::RipMem { target, .. }) = (insn.ops[0], insn.ops[1])
            && is_image_va(image, target)
        {
            self.clear_reg(dst);
            if dst == REG_RCX {
                self.rcx_offset = None;
            }
            if dst == REG_RDX {
                self.flags_live_in_dl = false;
            }
            self.lea_regs.insert(dst, target);
            return Some(());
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
            && let Some(base_off) = self.is_this_base(base)
        {
            let total_off = (base_off as i64).checked_add(disp)?;
            if !(0..0x10000).contains(&total_off) {
                return None;
            }
            self.clear_reg(REG_RCX);
            self.rcx_offset = Some(total_off as u64);
            return Some(());
        }
        None
    }

    pub(super) fn scan_call(&mut self, image: &OrigImage, insn: &DecodedInsn) -> Option<()> {
        let target = imm_of(&insn.ops[0])? as u64;
        if !is_code_va(image, target) {
            return None;
        }
        let offset = self.rcx_offset?;
        self.steps.push(CompStep::CallDtor { offset, target });
        self.clobber_volatiles();
        self.flags_live_in_dl = false;
        Some(())
    }
}
