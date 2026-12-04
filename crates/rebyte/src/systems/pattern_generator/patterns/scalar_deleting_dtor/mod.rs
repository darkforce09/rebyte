//! Pattern recogniser for MSVC scalar deleting destructors (`scalar-deleting-dtor-*`).

mod delete_kind;
mod emit;
mod scan;

use super::super::GeneratedFn;
use super::super::decoded_insn::{
    DecodedInsn, INS_JE, INS_RET, INS_TEST, Op, REG_BL, REG_BPL, REG_DIL, REG_DL, REG_EBP, REG_EBX,
    REG_EDI, REG_EDX, REG_ESI, REG_RBP, REG_RBX, REG_RDI, REG_RDX, REG_RSI, REG_SIL, RegId, imm_of,
};
use crate::engines::binary::orig_image::OrigImage;

/// Maps 32- or 64-bit register IDs accepted by scalar deleting destructors to their low byte register.
/// Kept private to this recogniser (does not accept `r12`..`r15` like `patterns::registers::byte_reg_of`).
pub(super) fn byte_reg_of(reg32: RegId) -> Option<RegId> {
    match reg32 {
        REG_EBX | REG_RBX => Some(REG_BL),
        REG_EDX | REG_RDX => Some(REG_DL),
        REG_ESI | REG_RSI => Some(REG_SIL),
        REG_EDI | REG_RDI => Some(REG_DIL),
        REG_EBP | REG_RBP => Some(REG_BPL),
        _ => None,
    }
}

/// Recognizes MSVC scalar deleting destructors:
/// - `scalar-deleting-dtor-call`: `dtor(this); if (flags & 1) delete(this, size); return this;`
/// - `scalar-deleting-dtor-vtable`: `this->vft = &vft; if (flags & 1) delete(this, size); return this;`
/// - `scalar-deleting-dtor-seq`: any straight-line sequence of vftable stores, zero writes, and
///   member/base destructor calls at arbitrary offsets, followed by `if (flags & 1) delete(...)`
///   (size-arg delete, 1-arg delete, or engine `MemAlloc` vtable `Free`) and `return this;`.
pub(in crate::systems::pattern_generator) fn recognize_scalar_deleting_dtor(
    image: &OrigImage,
    address: u64,
    insns: &[DecodedInsn],
) -> Option<GeneratedFn> {
    if insns.len() < 10 || insns.len() > 56 || !insns.last()?.is_plain(INS_RET) {
        return None;
    }
    // Locate the LAST `test <flag_byte>, 1` followed by `je <done_target>` (the outer delete guard).
    let test_idx = insns
        .iter()
        .rposition(|i| i.is_plain(INS_TEST) && i.ops.len() == 2 && imm_of(&i.ops[1]) == Some(1))?;
    let Op::Reg(flag_byte_reg) = insns[test_idx].ops[0] else {
        return None;
    };
    let je = insns.get(test_idx + 1)?;
    if !je.is_plain(INS_JE) || je.ops.len() != 1 {
        return None;
    }
    let done_addr = imm_of(&je.ops[0])? as u64;
    let done_idx = insns.iter().position(|i| i.address == done_addr)?;
    if done_idx <= test_idx + 2 {
        return None;
    }

    let scanned = scan::scan_prefix(image, &insns[..test_idx], flag_byte_reg)?;
    let delete_kind = delete_kind::parse_delete_kind(
        image,
        &insns[test_idx + 2..done_idx],
        scanned.saved_this,
        scanned.rcx_offset,
    )?;
    if !emit::verify_epilogue(&insns[done_idx..insns.len() - 1], scanned.saved_this) {
        return None;
    }

    emit::emit_scalar_deleting_dtor(address, &scanned.steps, delete_kind)
}
