//! Thread-local Capstone x86-64 disassembly engine and operand-target helpers.

use std::borrow::Cow;
use std::cell::RefCell;

use capstone::Insn;
use capstone::arch::x86::{X86OperandType, X86Reg};
use capstone::prelude::*;

use crate::engines::binary::orig_image::OrigImage;

fn engine() -> Result<Capstone, capstone::Error> {
    Capstone::new()
        .x86()
        .mode(arch::x86::ArchMode::Mode64)
        .detail(true)
        .build()
}

thread_local! {
    static THREAD_ENGINE: RefCell<Option<Capstone>> = const { RefCell::new(None) };
}

pub(crate) fn with_engine<T>(
    f: impl FnOnce(&Capstone) -> Result<T, crate::Error>,
) -> Result<T, crate::Error> {
    THREAD_ENGINE.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some(engine()?);
        }
        f(slot.as_ref().expect("thread capstone engine"))
    })
}

/// Borrows raw bytes from `orig` without copying when `[address, address + size)` lies inside
/// one section's in-file data, falling back to zero-padded [`OrigImage::read`].
pub(super) fn read_orig_bytes(orig: &OrigImage, address: u64, size: usize) -> Cow<'_, [u8]> {
    match orig.slice_at(address, size) {
        Some(slice) => Cow::Borrowed(slice),
        None => Cow::Owned(orig.read(address, size)),
    }
}

/// The target of a rip-relative operand, if the instruction has one.
pub(super) fn rip_target(engine: &Capstone, instruction: &Insn<'_>) -> Option<u64> {
    const RIP_REG: RegId = RegId(X86Reg::X86_REG_RIP as u16);
    let detail = engine.insn_detail(instruction).ok()?;
    for operand in detail.arch_detail().x86()?.operands() {
        if let X86OperandType::Mem(memory) = operand.op_type
            && memory.base() == RIP_REG
        {
            return Some(
                instruction
                    .address()
                    .wrapping_add(instruction.bytes().len() as u64)
                    .wrapping_add(memory.disp() as u64),
            );
        }
    }
    None
}

/// The target of a direct jump or call, if the instruction is one.
pub(crate) fn branch_target(engine: &Capstone, instruction: &Insn<'_>) -> Option<i64> {
    let mnemonic = instruction.mnemonic().unwrap_or("");
    let direct = mnemonic == "call" || mnemonic.starts_with('j') || mnemonic.starts_with("loop");
    if !direct {
        return None;
    }
    let detail = engine.insn_detail(instruction).ok()?;
    let first = detail.arch_detail().x86()?.operands().next()?;
    match first.op_type {
        X86OperandType::Imm(target) => Some(target),
        _ => None,
    }
}
