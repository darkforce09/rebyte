//! A jump that reads flags an earlier jump has already settled.
//!
//! MSVC emits a three-way test as one compare and a chain of jumps: `test eax, eax; je zero; jns
//! positive; jg never`. Past the `je` the value is not zero and past the `jns` it is negative,
//! so the `jg` cannot be taken. The proof follows the one way that leads to the jump back to the
//! instruction that set the flags, notes how each conditional jump on that way went, and asks
//! whether any flags that instruction can leave satisfy all of them and still let the jump go
//! both ways. For a float set against zero, [`super::float_limit`] may add that the pair
//! is not equal.

use iced_x86::{ConditionCode, FlowControl, Mnemonic, Register};

use super::float_limit::Floats;
use super::{ConstantGuards, ConstantJump, Flags, GuardKind, is_conditional_jump};

/// How many instructions above a jump its flag setter is looked for.
const MAX_BACK: usize = 32;

/// What the instruction that set the flags allows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Setter {
    /// `test`, `and`, `or`, `xor`: carry and overflow clear, and a zero result is not negative.
    Logical,
    /// `cmp`, `sub`: an equal pair leaves carry, sign and overflow clear.
    Difference,
    /// `comiss`, `ucomiss`, `comisd`, `ucomisd`: sign and overflow clear, and zero, parity and
    /// carry as one of above, below, equal, unordered.
    FloatCompare,
    Other,
}

impl Setter {
    fn of(mnemonic: Mnemonic) -> Self {
        match mnemonic {
            Mnemonic::Test | Mnemonic::And | Mnemonic::Or | Mnemonic::Xor => Self::Logical,
            Mnemonic::Cmp | Mnemonic::Sub => Self::Difference,
            Mnemonic::Comiss | Mnemonic::Ucomiss | Mnemonic::Comisd | Mnemonic::Ucomisd => {
                Self::FloatCompare
            }
            _ => Self::Other,
        }
    }

    fn allows(self, flags: Flags) -> bool {
        match self {
            Self::Logical => !flags.carry && !flags.overflow && !(flags.zero && flags.sign),
            Self::Difference => !flags.zero || !(flags.carry || flags.sign || flags.overflow),
            Self::FloatCompare => {
                !flags.sign
                    && !flags.overflow
                    && matches!(
                        (flags.zero, flags.parity, flags.carry),
                        (false, false, false)
                            | (false, false, true)
                            | (true, false, false)
                            | (true, true, true)
                    )
            }
            Self::Other => true,
        }
    }
}

impl ConstantGuards {
    /// The proof for the conditional jump at `index`, if the conditional jumps on the one way
    /// to it, which read the same flags, leave it only one way to go.
    pub(super) fn retest_jump(&self, index: usize, floats: &Floats) -> Option<ConstantJump> {
        let jump = &self.insns[index];
        if !is_conditional_jump(jump) {
            return None;
        }
        // How each conditional jump on the way here went, back to the flag setter.
        let mut went: Vec<(ConditionCode, bool)> = Vec::new();
        let mut at = index;
        let mut setter = None;
        for _ in 0..MAX_BACK {
            let (above, jumped) = match (self.falls_in[at], self.jumps_in[at].as_slice()) {
                (true, []) if at > 0 => (at - 1, false),
                (false, &[only]) => (only, true),
                _ => return None,
            };
            let insn = &self.insns[above];
            if is_conditional_jump(insn) {
                went.push((insn.condition_code(), jumped));
            } else if (jumped && insn.flow_control() != FlowControl::UnconditionalBranch)
                || matches!(
                    insn.flow_control(),
                    FlowControl::Call | FlowControl::IndirectCall
                )
            {
                // A way in that is no jump of the function's own, or a call, whose flags are
                // its callee's.
                return None;
            } else if insn.rflags_modified() != 0 {
                setter = Some(above);
                break;
            }
            at = above;
        }
        let setter = setter?;
        if went.is_empty() {
            return None;
        }
        let kind = Setter::of(self.insns[setter].mnemonic());
        // The one way the jump goes for all flags that fit; `unequal` leaves out the flags of
        // an equal pair of floats.
        let decide = |unequal: bool| -> Option<bool> {
            let mut ways = [false; 2];
            for bits in 0u8..32 {
                let flags = Flags {
                    zero: bits & 1 != 0,
                    sign: bits & 2 != 0,
                    carry: bits & 4 != 0,
                    overflow: bits & 8 != 0,
                    parity: bits & 16 != 0,
                };
                let equal = flags.zero && !flags.parity && !flags.carry;
                let fits = kind.allows(flags)
                    && !(unequal && equal)
                    && went
                        .iter()
                        .all(|&(condition, holds)| flags.holds(condition) == Some(holds));
                if fits {
                    ways[usize::from(flags.holds(jump.condition_code())?)] = true;
                }
            }
            match ways {
                [false, true] => Some(true),
                [true, false] => Some(false),
                _ => None,
            }
        };
        let (taken, kind) = match decide(false) {
            Some(taken) => (taken, GuardKind::SettledFlags),
            None if kind == Setter::FloatCompare && self.unequal_to_zero(floats, setter) => {
                (decide(true)?, GuardKind::AboveALimit)
            }
            None => return None,
        };
        Some(ConstantJump {
            address: jump.ip(),
            register: Register::None,
            value: 0,
            taken,
            kind,
        })
    }
}
