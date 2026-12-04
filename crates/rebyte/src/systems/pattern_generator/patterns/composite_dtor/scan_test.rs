//! `test` instruction handler (null-checked release/free and scalar-delete guard) on [`DtorScanState`].

use super::DtorScanState;
use super::cleanup_actions::{CompStep, parse_delete_action, parse_free_action, parse_post_zeros};
use crate::engines::binary::orig_image::OrigImage;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, INS_CMP, INS_JE, INS_JNE, INS_MOV, INS_OR, INS_XADD, Op, REG_DL, REG_INVALID,
    imm_of, reg_is,
};
use crate::systems::pattern_generator::patterns::registers::is_volatile_reg;

impl DtorScanState {
    pub(super) fn scan_test(
        &mut self,
        image: &OrigImage,
        insns: &[DecodedInsn],
        i: usize,
        last_idx: usize,
    ) -> Option<usize> {
        let insn = &insns[i];
        // Case 1: `test ptr_reg, ptr_reg; je skip_target` -> RefRelease or NullCheckFree
        if insn.ops[0] == insn.ops[1]
            && let Op::Reg(ptr_reg) = insn.ops[0]
            && let Some(&field_off) = self.loaded_ptrs.get(&ptr_reg)
        {
            let je = insns.get(i + 1)?;
            if !je.is_plain(INS_JE) || je.ops.len() != 1 {
                return None;
            }
            let skip_addr = imm_of(&je.ops[0])? as u64;
            let skip_idx = insns.iter().position(|x| x.address == skip_addr)?;
            if skip_idx <= i + 2 || skip_idx > last_idx {
                return None;
            }
            let body = &insns[i + 2..skip_idx];

            // Try Case 1a: atomic ref-counted release (`[mov tmp, -1/neg1]; lock xadd [ptr + ref_off], tmp; cmp tmp, 1; jne after_free; <FreeAction>; <post_zeros>`)
            let mut matched_ref = false;
            let mut bpos = 0usize;
            let mut local_neg1 = self.neg1_regs.clone();
            if bpos < body.len() && body[bpos].is_plain(INS_MOV) && body[bpos].ops.len() == 2 {
                match (body[bpos].ops[0], body[bpos].ops[1]) {
                    (Op::Reg(dst), Op::Imm(v)) if v == -1 || v as u32 == 0xffff_ffff => {
                        local_neg1.insert(dst);
                        bpos += 1;
                    }
                    (Op::Reg(dst), Op::Reg(src)) if local_neg1.contains(&src) => {
                        local_neg1.insert(dst);
                        bpos += 1;
                    }
                    _ => {}
                }
            } else if bpos < body.len()
                && body[bpos].is_plain(INS_OR)
                && body[bpos].ops.len() == 2
                && imm_of(&body[bpos].ops[1]) == Some(-1)
                && let Op::Reg(dst) = body[bpos].ops[0]
            {
                local_neg1.insert(dst);
                bpos += 1;
            }

            if bpos + 2 < body.len()
                && body[bpos].is_lock(INS_XADD)
                && body[bpos].ops.len() == 2
                && let Op::Mem {
                    base,
                    index: REG_INVALID,
                    disp: ref_off,
                    size: 4,
                    segment: REG_INVALID,
                    ..
                } = body[bpos].ops[0]
                && base == ptr_reg
                && matches!(ref_off, 0 | 8)
                && let Op::Reg(xreg) = body[bpos].ops[1]
                && local_neg1.contains(&xreg)
                && body[bpos + 1].is_plain(INS_CMP)
                && body[bpos + 1].ops.len() == 2
                && reg_is(&body[bpos + 1].ops[0], xreg)
                && imm_of(&body[bpos + 1].ops[1]) == Some(1)
                && body[bpos + 2].is_plain(INS_JNE)
                && body[bpos + 2].ops.len() == 1
            {
                let jne_addr = imm_of(&body[bpos + 2].ops[0])? as u64;
                let after_free_rel = if jne_addr == skip_addr {
                    body.len()
                } else {
                    body.iter().position(|x| x.address == jne_addr)?
                };
                if after_free_rel <= bpos + 3 {
                    return None;
                }
                let free_slice = &body[bpos + 3..after_free_rel];
                let post_slice = &body[after_free_rel..];
                let action = parse_free_action(image, free_slice, ptr_reg)?;
                // Callee-saved `neg1` reg used directly in `lock xadd` is modified!
                if !is_volatile_reg(xreg) {
                    self.neg1_regs.remove(&xreg);
                }
                let mut post_zeros = Vec::new();
                if !post_slice.is_empty() {
                    post_zeros = parse_post_zeros(post_slice, self.saved_this, &self.zero_regs)?;
                }
                self.steps.push(CompStep::RefRelease {
                    field_off,
                    ref_off,
                    action,
                    post_zeros,
                });
                self.has_cleanup_block = true;
                matched_ref = true;
            }

            if !matched_ref {
                // Case 1b: direct null-checked member free (`<FreeAction>; <post_zeros>`)
                let mut found = None;
                for split in 1..=body.len().min(4) {
                    if let Some(action) = parse_free_action(image, &body[..split], ptr_reg) {
                        let post_slice = &body[split..];
                        let post_zeros = if post_slice.is_empty() {
                            Vec::new()
                        } else if let Some(pz) =
                            parse_post_zeros(post_slice, self.saved_this, &self.zero_regs)
                        {
                            pz
                        } else {
                            continue;
                        };
                        found = Some((action, post_zeros));
                        break;
                    }
                }
                let (action, post_zeros) = found?;
                self.steps.push(CompStep::NullCheckFree {
                    field_off,
                    action,
                    post_zeros,
                });
                self.has_cleanup_block = true;
            }

            self.clobber_volatiles();
            self.flags_live_in_dl = false;
            return Some(skip_idx);
        }

        // Case 2: trailing scalar-deleting guard `test flag_byte, 1; je done`
        if imm_of(&insn.ops[1]) == Some(1)
            && !self.has_delete_guard
            && let Op::Reg(flag_reg) = insn.ops[0]
            && (self.saved_flags_byte == Some(flag_reg)
                || (self.flags_live_in_dl && flag_reg == REG_DL))
        {
            let je = insns.get(i + 1)?;
            if !je.is_plain(INS_JE) || je.ops.len() != 1 {
                return None;
            }
            let done_addr = imm_of(&je.ops[0])? as u64;
            let done_idx = insns.iter().position(|x| x.address == done_addr)?;
            if done_idx <= i + 2 || done_idx > last_idx {
                return None;
            }
            let this_reg = self.saved_this?;
            let del =
                parse_delete_action(image, &insns[i + 2..done_idx], this_reg, self.rcx_offset)?;
            self.steps.push(CompStep::ScalarDelete(del));
            self.has_delete_guard = true;
            self.clobber_volatiles();
            self.flags_live_in_dl = false;
            return Some(done_idx);
        }

        None
    }
}
