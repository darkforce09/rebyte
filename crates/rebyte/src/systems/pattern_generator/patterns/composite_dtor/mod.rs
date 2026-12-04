//! Pattern recogniser for composite Arma 3 destructors (`composite-dtor`).

mod cleanup_actions;
mod emit;
mod field_layout;
mod scan_mov;
mod scan_simple;
mod scan_test;

use std::collections::{BTreeSet, HashMap};

use cleanup_actions::CompStep;

use crate::engines::binary::orig_image::OrigImage;
use crate::systems::pattern_generator::GeneratedFn;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, INS_ADD, INS_CALL, INS_JMP, INS_LEA, INS_MOV, INS_OR, INS_POP, INS_PUSH, INS_RET,
    INS_SUB, INS_TEST, INS_XOR, REG_RCX, REG_RSP, RegId, imm_of, is_code_va, reg_is,
};

struct DtorScanState {
    saved_this: Option<RegId>,
    saved_flags_byte: Option<RegId>,
    flags_live_in_dl: bool,
    zero_regs: BTreeSet<RegId>,
    neg1_regs: BTreeSet<RegId>,
    lea_regs: HashMap<RegId, u64>,
    loaded_ptrs: HashMap<RegId, u64>,
    rcx_offset: Option<u64>,
    returns_this: bool,
    has_delete_guard: bool,
    has_cleanup_block: bool,
    steps: Vec<CompStep>,
}

/// Recognizes composite Arma 3 destructors and scalar deleting destructors composed of
/// any sequence of:
/// - Inlined `RString` / `RefCountBase` atomic release blocks (`test p, p; je; lock xadd -1; cmp 1; jne; free; [clear]`)
/// - Inlined `AutoArray` / null-checked member free blocks (`test p, p; je; MemFree/FUN_free(p); [clear]`)
/// - Member/base destructor calls (`FUN_dtor(&self->m_off)`)
/// - Vftable writes and zero stores (`self->m_off = DAT_vft` / `0`)
/// - Optional trailing scalar deleting guard (`if (flags & 1) delete(self, size); return self;`).
pub(in crate::systems::pattern_generator) fn recognize_composite_dtor(
    image: &OrigImage,
    address: u64,
    insns: &[DecodedInsn],
) -> Option<GeneratedFn> {
    if insns.len() < 12 || insns.len() > 110 {
        return None;
    }
    let last = insns.last()?;
    let tail_jmp_target: Option<u64> = if last.is_plain(INS_RET) {
        None
    } else if last.is_plain(INS_JMP)
        && last.ops.len() == 1
        && let Some(raw) = imm_of(&last.ops[0])
        && is_code_va(image, raw as u64)
    {
        Some(raw as u64)
    } else {
        return None;
    };

    let mut state = DtorScanState::new();
    let mut i = 0usize;
    let last_idx = insns.len() - 1; // `ret` or tail `jmp`
    while i < last_idx {
        let insn = &insns[i];
        match insn.plain_mnemonic()? {
            INS_PUSH | INS_POP => {
                i += 1;
            }
            INS_SUB if insn.ops.len() == 2 && reg_is(&insn.ops[0], REG_RSP) => {
                i += 1;
            }
            INS_ADD if insn.ops.len() == 2 && reg_is(&insn.ops[0], REG_RSP) => {
                i += 1;
            }
            INS_ADD if insn.ops.len() == 2 && reg_is(&insn.ops[0], REG_RCX) => {
                state.scan_add_rcx(insn)?;
                i += 1;
            }
            INS_XOR if insn.ops.len() == 2 && insn.ops[0] == insn.ops[1] => {
                state.scan_xor(insn)?;
                i += 1;
            }
            INS_OR if insn.ops.len() == 2 && imm_of(&insn.ops[1]) == Some(-1) => {
                state.scan_or_neg1(insn)?;
                i += 1;
            }
            INS_LEA if insn.ops.len() == 2 => {
                state.scan_lea(image, insn)?;
                i += 1;
            }
            INS_MOV if insn.ops.len() == 2 => {
                state.scan_mov(insn)?;
                i += 1;
            }
            INS_CALL if insn.ops.len() == 1 => {
                state.scan_call(image, insn)?;
                i += 1;
            }
            INS_TEST if insn.ops.len() == 2 => {
                i = state.scan_test(image, insns, i, last_idx)?;
            }
            _ => return None,
        }
    }

    if let Some(target) = tail_jmp_target {
        if state.has_delete_guard || state.returns_this {
            return None;
        }
        let offset = state.rcx_offset?;
        state.steps.push(CompStep::CallDtor { offset, target });
    }

    if !state.has_cleanup_block {
        return None;
    }
    if state.has_delete_guard && !state.returns_this {
        return None;
    }

    let layout = field_layout::build_field_layout(&state.steps)?;
    emit::emit_composite_dtor(
        address,
        &state.steps,
        &layout,
        state.has_delete_guard,
        state.returns_this,
    )
}
