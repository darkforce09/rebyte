//! A jump whose compare sets a register of known sign against a constant of the other sign.
//!
//! MSVC's inlined array growth reads a count that carries a flag in its sign bit: `test eax,
//! eax; jns skip; sar eax, 1; cmp eax, 0x20; jl small`. Behind the `jns` the register is
//! negative, an arithmetic shift keeps it so, and the compare with a positive constant can go
//! only one way. The sign is taken from one conditional jump and followed down a straight line,
//! where nothing but such a shift may write the register.

use iced_x86::{ConditionCode, FlowControl, Mnemonic, OpKind};

use super::{
    ConstantGuards, ConstantJump, GuardKind, general_number, has_immediate, is_conditional_jump,
    mask,
};

/// How many instructions above a compare the jump that fixes the sign is looked for.
const MAX_BACK: usize = 32;

impl ConstantGuards {
    /// Whether general register `number`, read `bits` wide, is negative just before
    /// instruction `index`: `Some(true)` or `Some(false)` when the one conditional jump that
    /// leads there tells, `None` otherwise.
    fn sign_before(&self, number: usize, bits: u32, index: usize) -> Option<bool> {
        let bit = 1u16 << number;
        let mut at = index;
        for _ in 0..MAX_BACK {
            // The one instruction control comes from, and whether by its jump.
            let (above, jumped) = match (self.falls_in[at], self.jumps_in[at].as_slice()) {
                (true, []) if at > 0 => (at - 1, false),
                (false, &[only]) => (only, true),
                _ => return None,
            };
            let insn = &self.insns[above];
            if is_conditional_jump(insn) {
                return self.sign_from_jump(above, jumped, number, bits);
            }
            if jumped && insn.flow_control() != FlowControl::UnconditionalBranch {
                return None;
            }
            if self.writes[above] & bit != 0 {
                // Only an arithmetic shift right of the whole register keeps its sign.
                let keeps = insn.mnemonic() == Mnemonic::Sar
                    && insn.op0_kind() == OpKind::Register
                    && general_number(insn.op0_register()) == Some(number)
                    && (insn.op0_register().size() * 8) as u32 == bits;
                if !keeps {
                    return None;
                }
            }
            at = above;
        }
        None
    }

    /// The sign of general register `number`, `bits` wide, behind the conditional jump at
    /// `jump`, on its taken way (`jumped`) or on the way past it: known when the jump reads a
    /// test of that register against itself or zero, and nothing between wrote the register.
    fn sign_from_jump(&self, jump: usize, jumped: bool, number: usize, bits: u32) -> Option<bool> {
        let setter = self.flag_setter(jump)?;
        let compare = &self.insns[setter];
        if compare.op_count() != 2
            || compare.op0_kind() != OpKind::Register
            || general_number(compare.op0_register()) != Some(number)
            || (compare.op0_register().size() * 8) as u32 != bits
        {
            return None;
        }
        let against_zero = match compare.mnemonic() {
            Mnemonic::Test => {
                compare.op1_kind() == OpKind::Register
                    && compare.op1_register() == compare.op0_register()
            }
            Mnemonic::Cmp => has_immediate(compare) && compare.immediate(1) & mask(bits) == 0,
            _ => false,
        };
        let bit = 1u16 << number;
        if !against_zero || (setter + 1..jump).any(|between| self.writes[between] & bit != 0) {
            return None;
        }
        // Against zero the overflow flag is clear: `l` reads the sign alone, `g` means above
        // zero, `e` means zero.
        match (self.insns[jump].condition_code(), jumped) {
            (ConditionCode::s | ConditionCode::l, holds) => Some(holds),
            (ConditionCode::ns | ConditionCode::ge, holds) => Some(!holds),
            (ConditionCode::g | ConditionCode::e, true) => Some(false),
            (ConditionCode::le | ConditionCode::ne, false) => Some(false),
            _ => None,
        }
    }

    /// The proof for the conditional jump at `index`, if its compare sets a register of known
    /// sign against an immediate of the other sign.
    pub(super) fn sign_jump(&self, index: usize) -> Option<ConstantJump> {
        let jump = &self.insns[index];
        if !is_conditional_jump(jump) {
            return None;
        }
        let setter = self.flag_setter(index)?;
        let compare = &self.insns[setter];
        if compare.mnemonic() != Mnemonic::Cmp
            || compare.op_count() != 2
            || compare.op0_kind() != OpKind::Register
            || !has_immediate(compare)
        {
            return None;
        }
        let tested = compare.op0_register();
        let bits = (tested.size() * 8) as u32;
        if bits < 32 {
            return None;
        }
        let right = compare.immediate(1) & mask(bits);
        let right_negative = (right >> (bits - 1)) & 1 == 1;
        let negative = self.sign_before(general_number(tested)?, bits, setter)?;
        if negative == right_negative {
            return None;
        }
        // A negative left side is the smaller as signed numbers and the larger as unsigned.
        let taken = match jump.condition_code() {
            ConditionCode::l | ConditionCode::le | ConditionCode::a | ConditionCode::ae => negative,
            ConditionCode::ge | ConditionCode::g | ConditionCode::b | ConditionCode::be => {
                !negative
            }
            ConditionCode::e => false,
            ConditionCode::ne => true,
            _ => return None,
        };
        Some(ConstantJump {
            address: jump.ip(),
            register: tested.full_register(),
            value: right,
            taken,
            kind: GuardKind::KnownSign,
        })
    }
}
