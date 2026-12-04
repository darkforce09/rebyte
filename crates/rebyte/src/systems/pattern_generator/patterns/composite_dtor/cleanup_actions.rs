//! Step types and free/post-zero/delete sequence parsers for composite destructors.

use std::collections::BTreeSet;

use crate::engines::binary::orig_image::OrigImage;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, INS_CALL, INS_MOV, Op, REG_EDX, REG_INVALID, REG_RAX, REG_RCX, REG_RDX, RegId,
    imm_of, is_code_va, reg_is,
};
use crate::systems::pattern_generator::engine_mem_alloc_ptr;

#[derive(Clone, Debug)]
pub(super) enum FreeAction {
    MemFree,
    DestroyVcall { vslot_off: u64 },
    DirectCall(u64),
}

#[derive(Clone, Debug)]
pub(super) enum DeleteAction {
    DirectSized { target: u64, size: u64 },
    DirectUnsized { target: u64 },
    MemFreeSelf,
}

#[derive(Clone, Debug)]
pub(super) enum CompStep {
    WriteVft {
        offset: u64,
        vft_va: u64,
    },
    WriteZero {
        offset: u64,
        size: u8,
    },
    CallDtor {
        offset: u64,
        target: u64,
    },
    RefRelease {
        field_off: u64,
        ref_off: i64,
        action: FreeAction,
        post_zeros: Vec<(u64, u8)>,
    },
    NullCheckFree {
        field_off: u64,
        action: FreeAction,
        post_zeros: Vec<(u64, u8)>,
    },
    ScalarDelete(DeleteAction),
}

pub(super) fn parse_free_action(
    image: &OrigImage,
    slice: &[DecodedInsn],
    ptr_reg: RegId,
) -> Option<FreeAction> {
    // Pattern 1: `MemFree(ptr_reg)` when ptr is in `rdx` (or moved to `rdx`):
    // `[mov rdx, ptr_reg]; mov rcx, [rip + ENGINE_MEM_ALLOC_PTR]; mov rax, [rcx]; call [rax + 0x18]`
    {
        let mut idx = 0usize;
        let mut ptr_in_rdx = ptr_reg == REG_RDX;
        if !ptr_in_rdx
            && idx < slice.len()
            && slice[idx].is_plain(INS_MOV)
            && slice[idx].ops.len() == 2
            && reg_is(&slice[idx].ops[0], REG_RDX)
            && reg_is(&slice[idx].ops[1], ptr_reg)
        {
            ptr_in_rdx = true;
            idx += 1;
        }
        if let Some(alloc_ptr) = engine_mem_alloc_ptr()
            && ptr_in_rdx
            && slice.len() == idx + 3
            && slice[idx].is_plain(INS_MOV)
            && matches!(
                slice[idx].ops.as_slice(),
                [Op::Reg(REG_RCX), Op::RipMem { target, size: 8 }]
                    if *target == alloc_ptr
            )
            && slice[idx + 1].is_plain(INS_MOV)
            && matches!(
                slice[idx + 1].ops.as_slice(),
                [
                    Op::Reg(REG_RAX),
                    Op::Mem {
                        base: REG_RCX,
                        index: REG_INVALID,
                        disp: 0,
                        size: 8,
                        segment: REG_INVALID,
                        ..
                    }
                ]
            )
            && slice[idx + 2].is_plain(INS_CALL)
            && matches!(
                slice[idx + 2].ops.as_slice(),
                [Op::Mem {
                    base: REG_RAX,
                    index: REG_INVALID,
                    disp: 0x18,
                    size: 8,
                    segment: REG_INVALID,
                    ..
                }]
            )
        {
            return Some(FreeAction::MemFree);
        }
    }

    // Pattern 2: virtual destroy call `[mov rcx, ptr_reg]; mov rax, [rcx]; call [rax + vslot]`
    {
        let mut idx = 0usize;
        let mut ptr_in_rcx = ptr_reg == REG_RCX;
        if !ptr_in_rcx
            && idx < slice.len()
            && slice[idx].is_plain(INS_MOV)
            && slice[idx].ops.len() == 2
            && reg_is(&slice[idx].ops[0], REG_RCX)
            && reg_is(&slice[idx].ops[1], ptr_reg)
        {
            ptr_in_rcx = true;
            idx += 1;
        }
        if ptr_in_rcx
            && slice.len() == idx + 2
            && slice[idx].is_plain(INS_MOV)
            && matches!(
                slice[idx].ops.as_slice(),
                [
                    Op::Reg(REG_RAX),
                    Op::Mem {
                        base: REG_RCX,
                        index: REG_INVALID,
                        disp: 0,
                        size: 8,
                        segment: REG_INVALID,
                        ..
                    }
                ]
            )
            && slice[idx + 1].is_plain(INS_CALL)
            && let [
                Op::Mem {
                    base: REG_RAX,
                    index: REG_INVALID,
                    disp,
                    size: 8,
                    segment: REG_INVALID,
                    ..
                },
            ] = slice[idx + 1].ops.as_slice()
            && matches!(*disp, 0 | 8)
        {
            return Some(FreeAction::DestroyVcall {
                vslot_off: *disp as u64,
            });
        }
    }

    // Pattern 3: direct `[mov rcx, ptr_reg]; call FUN_free`
    {
        let mut idx = 0usize;
        let mut ptr_in_rcx = ptr_reg == REG_RCX;
        if !ptr_in_rcx
            && idx < slice.len()
            && slice[idx].is_plain(INS_MOV)
            && slice[idx].ops.len() == 2
            && reg_is(&slice[idx].ops[0], REG_RCX)
            && reg_is(&slice[idx].ops[1], ptr_reg)
        {
            ptr_in_rcx = true;
            idx += 1;
        }
        if ptr_in_rcx
            && slice.len() == idx + 1
            && slice[idx].is_plain(INS_CALL)
            && slice[idx].ops.len() == 1
            && let Some(raw) = imm_of(&slice[idx].ops[0])
            && is_code_va(image, raw as u64)
        {
            return Some(FreeAction::DirectCall(raw as u64));
        }
    }

    None
}

pub(super) fn parse_post_zeros(
    slice: &[DecodedInsn],
    saved_this: Option<RegId>,
    zero_regs: &BTreeSet<RegId>,
) -> Option<Vec<(u64, u8)>> {
    let mut out = Vec::new();
    for insn in slice {
        if !insn.is_plain(INS_MOV) || insn.ops.len() != 2 {
            return None;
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
        if saved_this != Some(base)
            || !(0..0x10000).contains(&disp)
            || !matches!(size, 1 | 2 | 4 | 8)
        {
            return None;
        }
        match insn.ops[1] {
            Op::Imm(0) => out.push((disp as u64, size)),
            Op::Reg(r) if zero_regs.contains(&r) => out.push((disp as u64, size)),
            _ => return None,
        }
    }
    Some(out)
}

pub(super) fn parse_delete_action(
    image: &OrigImage,
    slice: &[DecodedInsn],
    saved_this: RegId,
    rcx_offset: Option<u64>,
) -> Option<DeleteAction> {
    let mut del_size: Option<u64> = None;
    let mut del_call: Option<u64> = None;
    let mut direct_ok = true;
    let mut saw_rcx = rcx_offset == Some(0);
    for insn in slice {
        match insn.plain_mnemonic() {
            Some(INS_MOV) if insn.ops.len() == 2 => {
                if (reg_is(&insn.ops[0], REG_EDX) || reg_is(&insn.ops[0], REG_RDX))
                    && let Some(sz) = imm_of(&insn.ops[1])
                    && sz > 0
                {
                    del_size = Some(sz as u64);
                } else if reg_is(&insn.ops[0], REG_RCX) && reg_is(&insn.ops[1], saved_this) {
                    saw_rcx = true;
                } else {
                    direct_ok = false;
                    break;
                }
            }
            Some(INS_CALL) if insn.ops.len() == 1 => {
                if let Some(raw) = imm_of(&insn.ops[0])
                    && del_call.is_none()
                    && is_code_va(image, raw as u64)
                {
                    del_call = Some(raw as u64);
                } else {
                    direct_ok = false;
                    break;
                }
            }
            _ => {
                direct_ok = false;
                break;
            }
        }
    }
    if direct_ok
        && saw_rcx
        && let Some(target) = del_call
    {
        return Some(match del_size {
            Some(size) => DeleteAction::DirectSized { target, size },
            None => DeleteAction::DirectUnsized { target },
        });
    }

    // Engine `MemFree(self)` (`(*alloc_ptr)->Free(self)`)
    let alloc_ptr = engine_mem_alloc_ptr()?;
    let mut loaded_alloc = false;
    let mut moved_rdx = false;
    let mut loaded_vft = false;
    let mut called_free = false;
    for insn in slice {
        match (insn.plain_mnemonic(), insn.ops.as_slice()) {
            (Some(INS_MOV), [Op::Reg(REG_RCX), Op::RipMem { target, size: 8 }])
                if *target == alloc_ptr =>
            {
                loaded_alloc = true;
            }
            (Some(INS_MOV), [Op::Reg(REG_RDX), Op::Reg(src)]) if *src == saved_this => {
                moved_rdx = true;
            }
            (
                Some(INS_MOV),
                [
                    Op::Reg(REG_RAX),
                    Op::Mem {
                        base: REG_RCX,
                        index: REG_INVALID,
                        disp: 0,
                        size: 8,
                        segment: REG_INVALID,
                        ..
                    },
                ],
            ) => {
                loaded_vft = true;
            }
            (
                Some(INS_CALL),
                [
                    Op::Mem {
                        base: REG_RAX,
                        index: REG_INVALID,
                        disp: 0x18,
                        size: 8,
                        segment: REG_INVALID,
                        ..
                    },
                ],
            ) if !called_free => {
                called_free = true;
            }
            _ => return None,
        }
    }
    if loaded_alloc && moved_rdx && loaded_vft && called_free {
        return Some(DeleteAction::MemFreeSelf);
    }
    None
}
