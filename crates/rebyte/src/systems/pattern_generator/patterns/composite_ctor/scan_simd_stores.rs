//! SIMD constant load and store handlers on [`CtorScanState`].

use super::state::{CVal, CtorScanState, CtorStep, SlotKind};
use crate::engines::binary::orig_image::OrigImage;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, INS_MOVAPS, INS_MOVDQA, INS_MOVDQU, INS_MOVQ, INS_MOVSD, INS_MOVSS, INS_MOVUPS,
    Op, REG_INVALID, REG_XMM0, REG_XMM1, REG_XMM2, REG_XMM3, REG_XMM4, REG_XMM5,
};

impl CtorScanState {
    pub(super) fn scan_simd(&mut self, image: &OrigImage, insn: &DecodedInsn) -> Option<()> {
        // Load constant float/double from `.rdata` into `xmm0..5`
        if let (Op::Reg(dst), Op::RipMem { target, size }) = (insn.ops[0], insn.ops[1])
            && matches!(
                dst,
                REG_XMM0 | REG_XMM1 | REG_XMM2 | REG_XMM3 | REG_XMM4 | REG_XMM5
            )
            && matches!(size, 4 | 8)
            && image.section_of(target).is_some_and(|s| !s.writable)
        {
            let raw = image.read(target, size as usize);
            let bits = if size == 4 && raw.len() == 4 {
                u64::from(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
            } else if size == 8 && raw.len() == 8 {
                u64::from_le_bytes([
                    raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7],
                ])
            } else {
                return None;
            };
            self.regs.insert(dst, CVal::Imm(bits));
            return Some(());
        }
        let Op::Mem {
            base,
            index: REG_INVALID,
            disp,
            size,
            segment: REG_INVALID,
            ..
        } = insn.ops[0]
        else {
            return None;
        };
        let Some(CVal::ThisPlus(base_off)) = self.regs.get(&base).copied() else {
            return None;
        };
        let total = (base_off as i64).checked_add(disp)?;
        if !(0..0x10000).contains(&total) {
            return None;
        }
        let off = total as u64;
        let Op::Reg(src) = insn.ops[1] else {
            return None;
        };
        let val = *self.regs.get(&src)?;
        match (insn.plain_mnemonic()?, val) {
            (INS_MOVUPS | INS_MOVDQU | INS_MOVAPS | INS_MOVDQA, CVal::Zero) if size == 16 => {
                if off.is_multiple_of(8) {
                    self.steps.push(CtorStep::Write {
                        offset: off,
                        size: 8,
                        val: CVal::Zero,
                    });
                    self.steps.push(CtorStep::Write {
                        offset: off + 8,
                        size: 8,
                        val: CVal::Zero,
                    });
                    self.write_count += 2;
                } else if off.is_multiple_of(4) {
                    for k in 0..4u64 {
                        self.steps.push(CtorStep::Write {
                            offset: off + k * 4,
                            size: 4,
                            val: CVal::Zero,
                        });
                    }
                    self.write_count += 4;
                } else {
                    return None;
                }
            }
            (INS_MOVQ | INS_MOVSD, CVal::Zero) if size == 8 => {
                if off.is_multiple_of(8) {
                    self.steps.push(CtorStep::Write {
                        offset: off,
                        size: 8,
                        val: CVal::Zero,
                    });
                    self.write_count += 1;
                } else if off.is_multiple_of(4) {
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
                    return None;
                }
            }
            (INS_MOVSS, CVal::Zero) if size == 4 => {
                self.steps.push(CtorStep::Write {
                    offset: off,
                    size: 4,
                    val: CVal::Zero,
                });
                self.write_count += 1;
            }
            (INS_MOVSS, CVal::Imm(bits)) if size == 4 => {
                self.steps.push(CtorStep::Write {
                    offset: off,
                    size: 4,
                    val: CVal::Imm(bits),
                });
                self.write_count += 1;
            }
            (INS_MOVSD, CVal::Imm(bits)) if size == 8 => {
                self.steps.push(CtorStep::Write {
                    offset: off,
                    size: 8,
                    val: CVal::Imm(bits),
                });
                self.write_count += 1;
            }
            (INS_MOVSS, CVal::ArgFloat { slot, .. }) if size == 4 => {
                if !self.record_slot(slot, SlotKind::Float(4)) {
                    return None;
                }
                self.steps.push(CtorStep::Write {
                    offset: off,
                    size: 4,
                    val: CVal::ArgFloat { slot, size: 4 },
                });
                self.write_count += 1;
            }
            (INS_MOVSD, CVal::ArgFloat { slot, .. }) if size == 8 => {
                if !self.record_slot(slot, SlotKind::Float(8)) {
                    return None;
                }
                self.steps.push(CtorStep::Write {
                    offset: off,
                    size: 8,
                    val: CVal::ArgFloat { slot, size: 8 },
                });
                self.write_count += 1;
            }
            _ => return None,
        }
        Some(())
    }
}
