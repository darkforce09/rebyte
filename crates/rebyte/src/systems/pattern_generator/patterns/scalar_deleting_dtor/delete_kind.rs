//! Parses the guarded `if (flags & 1)` deallocation sequence of a scalar deleting destructor.

use crate::engines::binary::orig_image::OrigImage;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, INS_CALL, INS_MOV, Op, REG_EDX, REG_INVALID, REG_RAX, REG_RCX, REG_RDX, RegId,
    imm_of, is_code_va, reg_is,
};
use crate::systems::pattern_generator::engine_mem_alloc_ptr;

pub(super) enum DeleteKind {
    DirectSized { target: u64, size: u64 },
    DirectUnsized { target: u64 },
    EngineMemAlloc { alloc_ptr_va: u64, slot_off: u64 },
}

/// Parses the `if (flags & 1)` branch body (`test_idx + 2 .. done_idx`):
/// - (a) `del_fn(self, size)` (`mov edx/rdx, size; [mov rcx, saved_this]; call del_fn`)
/// - (b) `del_fn(self)` (`[mov rcx, saved_this]; call del_fn`)
/// - (c) `(*PTR_1420c20c8)->Free(self)` (`mov rcx, [rip+PTR_1420c20c8]; mov rdx, saved_this; mov rax, [rcx]; call [rax+0x18]`)
pub(super) fn parse_delete_kind(
    image: &OrigImage,
    del_insns: &[DecodedInsn],
    saved_this: RegId,
    rcx_offset: Option<u64>,
) -> Option<DeleteKind> {
    let mut del_size: Option<u64> = None;
    let mut del_call: Option<u64> = None;
    let mut direct_ok = true;
    let mut saw_rcx_this = rcx_offset == Some(0);
    for insn in del_insns {
        match insn.plain_mnemonic() {
            Some(INS_MOV) if insn.ops.len() == 2 => {
                if (reg_is(&insn.ops[0], REG_EDX) || reg_is(&insn.ops[0], REG_RDX))
                    && let Some(sz) = imm_of(&insn.ops[1])
                    && sz > 0
                {
                    del_size = Some(sz as u64);
                } else if reg_is(&insn.ops[0], REG_RCX) && reg_is(&insn.ops[1], saved_this) {
                    saw_rcx_this = true;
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
        && saw_rcx_this
        && let Some(target) = del_call
    {
        return Some(match del_size {
            Some(size) => DeleteKind::DirectSized { target, size },
            None => DeleteKind::DirectUnsized { target },
        });
    }

    // Check engine MemAlloc vtable Free:
    // `mov rcx, [rip + alloc_ptr]; mov rdx, saved_this; mov rax, [rcx]; call [rax + 0x18]`
    let alloc_ptr = engine_mem_alloc_ptr()?;
    let mut loaded_alloc: Option<u64> = None;
    let mut moved_rdx = false;
    let mut loaded_vft = false;
    let mut free_slot: Option<u64> = None;
    let mut memalloc_ok = true;
    for insn in del_insns {
        match (insn.plain_mnemonic(), insn.ops.as_slice()) {
            (Some(INS_MOV), [Op::Reg(REG_RCX), Op::RipMem { target, size: 8 }])
                if *target == alloc_ptr =>
            {
                loaded_alloc = Some(*target);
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
            ) if free_slot.is_none() => {
                free_slot = Some(0x18);
            }
            _ => {
                memalloc_ok = false;
                break;
            }
        }
    }
    if memalloc_ok
        && moved_rdx
        && loaded_vft
        && let (Some(alloc_ptr_va), Some(slot_off)) = (loaded_alloc, free_slot)
    {
        Some(DeleteKind::EngineMemAlloc {
            alloc_ptr_va,
            slot_off,
        })
    } else {
        None
    }
}
