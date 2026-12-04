//! Pattern recogniser for straight-line composite constructors (`composite-ctor`).

mod emit;
mod field_layout;
mod scan_mov;
mod scan_simd_stores;
mod scan_simple;
mod state;

use state::{CVal, CtorScanState, CtorStep, SlotKind};

use crate::engines::binary::orig_image::OrigImage;
use crate::systems::pattern_generator::GeneratedFn;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, INS_ADD, INS_CALL, INS_LEA, INS_MOV, INS_MOVAPS, INS_MOVDQA, INS_MOVDQU, INS_MOVQ,
    INS_MOVSD, INS_MOVSS, INS_MOVUPS, INS_POP, INS_PUSH, INS_PXOR, INS_RET, INS_SUB, INS_TEST,
    INS_XCHG, INS_XOR, INS_XORPD, INS_XORPS, REG_R8, REG_R9, REG_RCX, REG_RDX, REG_RSP, REG_XMM0,
    REG_XMM1, REG_XMM2, REG_XMM3, REG_XMM4, REG_XMM5, imm_of, is_code_va, reg_is,
};
use crate::systems::pattern_generator::patterns::registers::is_volatile_reg;

/// Recognizes straight-line composite constructors that combine base/member constructor calls
/// (`FUN_ctor(&self->m_off, ...)`) with vftable writes, constant/zero/SSE-zero stores, and
/// incoming Win64 parameter forwarding, returning `this`.
pub(in crate::systems::pattern_generator) fn recognize_composite_ctor(
    image: &OrigImage,
    address: u64,
    insns: &[DecodedInsn],
) -> Option<GeneratedFn> {
    if insns.len() < 8 || insns.len() > 96 || !insns.last()?.is_plain(INS_RET) {
        return None;
    }

    let mut state = CtorScanState::new();
    let mut i = 0usize;
    let last_idx = insns.len() - 1;
    while i < last_idx {
        let insn = &insns[i];
        match insn.plain_mnemonic()? {
            INS_PUSH | INS_POP => {
                i += 1;
            }
            INS_SUB | INS_ADD if insn.ops.len() == 2 && reg_is(&insn.ops[0], REG_RSP) => {
                i += 1;
            }
            INS_XCHG if insn.ops.len() == 2 => {
                state.scan_xchg(insn)?;
                i += 1;
            }
            INS_TEST if insn.ops.len() == 2 && insn.ops[0] == insn.ops[1] => {
                state.scan_test_ref_inc(insns, i)?;
                i += 3;
            }
            INS_ADD if insn.ops.len() == 2 => {
                state.scan_add(insn)?;
                i += 1;
            }
            INS_XOR if insn.ops.len() == 2 && insn.ops[0] == insn.ops[1] => {
                state.scan_xor(insn)?;
                i += 1;
            }
            INS_XORPS | INS_XORPD | INS_PXOR
                if insn.ops.len() == 2 && insn.ops[0] == insn.ops[1] =>
            {
                state.scan_xor_xmm(insn)?;
                i += 1;
            }
            INS_LEA if insn.ops.len() == 2 => {
                state.scan_lea(image, insn)?;
                i += 1;
            }
            INS_MOVUPS | INS_MOVDQU | INS_MOVAPS | INS_MOVDQA | INS_MOVQ | INS_MOVSS
            | INS_MOVSD
                if insn.ops.len() == 2 =>
            {
                state.scan_simd(image, insn)?;
                i += 1;
            }
            INS_MOV if insn.ops.len() == 2 => {
                state.scan_mov(image, insn)?;
                i += 1;
            }
            INS_CALL if insn.ops.len() == 1 => {
                scan_call(&mut state, image, insn)?;
                i += 1;
            }
            _ => return None,
        }
    }

    if !state.returns_this
        || (state.call_count == 0 && state.ref_copy_count == 0)
        || state.write_count == 0
    {
        return None;
    }

    let layout = field_layout::build_field_layout(&state.steps)?;
    emit::emit_composite_ctor(address, &state.steps, &layout, &mut state.used_slots)
}

fn scan_call(state: &mut CtorScanState, image: &OrigImage, insn: &DecodedInsn) -> Option<()> {
    let target = imm_of(&insn.ops[0])? as u64;
    if !is_code_va(image, target) {
        return None;
    }
    let Some(CVal::ThisPlus(this_off)) = state.regs.get(&REG_RCX).copied() else {
        return None;
    };
    let mut extra_args: Vec<(usize, CVal)> = Vec::new();
    for (slot, reg_id) in [(2usize, REG_RDX), (3, REG_R8), (4, REG_R9)] {
        if state.call_arg_written[slot] {
            let v = *state.regs.get(&reg_id)?;
            if let CVal::ArgInt { slot: s, size: asz } = v
                && !state.record_slot(s, SlotKind::Int(asz))
            {
                return None;
            }
            extra_args.push((slot, v));
        }
    }
    state.steps.push(CtorStep::Call {
        target,
        this_off,
        extra_args,
    });
    state.call_count += 1;
    // Clobber volatile registers after call.
    state.regs.retain(|&r, _| {
        !is_volatile_reg(r)
            && !matches!(
                r,
                REG_XMM0 | REG_XMM1 | REG_XMM2 | REG_XMM3 | REG_XMM4 | REG_XMM5
            )
    });
    state.call_arg_written = [false; 5];
    Some(())
}
