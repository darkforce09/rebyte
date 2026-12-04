//! The flags a compare leaves, as the conditional jumps read them.

use iced_x86::{ConditionCode, Instruction, Mnemonic, OpKind};

/// Flags of a compare as the conditional jumps read them.
#[derive(Clone, Copy)]
pub(super) struct Flags {
    pub(super) zero: bool,
    pub(super) sign: bool,
    pub(super) carry: bool,
    pub(super) overflow: bool,
    pub(super) parity: bool,
}

impl Flags {
    pub(super) fn of(result: u64, bits: u32, carry: bool, overflow: bool) -> Self {
        Self {
            zero: result == 0,
            sign: (result >> (bits - 1)) & 1 == 1,
            carry,
            overflow,
            parity: (result as u8).count_ones().is_multiple_of(2),
        }
    }

    pub(super) fn holds(self, condition: ConditionCode) -> Option<bool> {
        Some(match condition {
            ConditionCode::o => self.overflow,
            ConditionCode::no => !self.overflow,
            ConditionCode::b => self.carry,
            ConditionCode::ae => !self.carry,
            ConditionCode::e => self.zero,
            ConditionCode::ne => !self.zero,
            ConditionCode::be => self.carry || self.zero,
            ConditionCode::a => !self.carry && !self.zero,
            ConditionCode::s => self.sign,
            ConditionCode::ns => !self.sign,
            ConditionCode::p => self.parity,
            ConditionCode::np => !self.parity,
            ConditionCode::l => self.sign != self.overflow,
            ConditionCode::ge => self.sign == self.overflow,
            ConditionCode::le => self.zero || self.sign != self.overflow,
            ConditionCode::g => !self.zero && self.sign == self.overflow,
            ConditionCode::None => return None,
        })
    }
}

pub(super) fn mask(bits: u32) -> u64 {
    if bits == 64 {
        u64::MAX
    } else {
        (1 << bits) - 1
    }
}

/// Whether operand 1 of `insn` is an immediate a `cmp` takes.
pub(super) fn has_immediate(insn: &Instruction) -> bool {
    matches!(
        insn.op1_kind(),
        OpKind::Immediate8
            | OpKind::Immediate32
            | OpKind::Immediate8to32
            | OpKind::Immediate8to64
            | OpKind::Immediate32to64
    )
}

/// The flags `compare` leaves when its left side, `bits` wide, holds `left`: for a register
/// tested against itself, and for a left side compared with an immediate.
pub(super) fn compare_flags(compare: &Instruction, left: u64, bits: u32) -> Option<Flags> {
    match compare.mnemonic() {
        Mnemonic::Test
            if compare.op0_kind() == OpKind::Register
                && compare.op1_kind() == OpKind::Register
                && compare.op1_register() == compare.op0_register() =>
        {
            Some(Flags::of(left, bits, false, false))
        }
        Mnemonic::Cmp if has_immediate(compare) => {
            let right = compare.immediate(1) & mask(bits);
            let result = left.wrapping_sub(right) & mask(bits);
            let overflow = ((left ^ right) & (left ^ result)) >> (bits - 1) & 1 == 1;
            Some(Flags::of(result, bits, left < right, overflow))
        }
        _ => None,
    }
}
