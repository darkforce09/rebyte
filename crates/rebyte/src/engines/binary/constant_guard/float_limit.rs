//! A float that is greater in magnitude than a limit is not zero.
//!
//! MSVC compiles `if (fabs(x) > limit) x = sign(x) * limit` with the three cases of the
//! inlined `sign` behind the test of the magnitude:
//!
//! ```text
//!     movaps  copy, x
//!     andps   copy, mask      ; |x|
//!     comiss  copy, limit
//!     jbe     skip            ; only a magnitude above the limit comes through
//!     comiss  x, zero
//!     jbe     not_above
//!     ...                     ; x above zero
//! not_above:
//!     jae     equal           ; never taken
//!     ...                     ; x below zero
//! equal:
//!     ...                     ; x equal to zero
//! ```
//!
//! A number whose masked copy is greater than a limit that is not negative has a bit set
//! below its sign bit, so the second compare cannot find it equal to zero. With that outcome
//! gone, the proof of settled flags leaves the `jae` one way to go.
//!
//! What is read from the code, for the compare of the number with zero:
//! - its right side holds zero on every path;
//! - the one way to it leads through the jump of a compare before it, on the side where that
//!   compare found its left side above its right;
//! - that left side is the number itself or a copy of it with nothing but `and`s applied, and
//!   the number's register is not written from the copy to the compare with zero;
//! - that right side has its sign bit clear on every path: zero, a constant of the image, or
//!   what an `and` with such a constant leaves.
//!
//! A not-a-number comes through as well, and no compare finds it equal to anything. Where
//! the processor reads denormals as zero it does so in both compares, so a number the first
//! one let through is not one of them.

use iced_x86::{
    ConditionCode, FlowControl, Instruction, InstructionInfoFactory, Mnemonic, OpAccess, OpKind,
    Register,
};

use super::{ConstantGuards, is_conditional_jump};

/// Reads the four bytes of the image at an address, when nothing can change them while the
/// program runs.
pub type Constant<'a> = &'a dyn Fn(u64) -> Option<u32>;

/// The vector registers a call may change: `xmm0` to `xmm5`, as bits by number.
const VOLATILE: u16 = 0b11_1111;
/// How many register copies one question follows back.
const COPY_DEPTH: u8 = 3;
/// How many instructions above a compare its operands are followed.
const MAX_BACK: usize = 32;
/// The sign bit of a single-precision float.
const SIGN: u32 = 0x8000_0000;

/// What is asked of the low four bytes of a vector register.
#[derive(Clone, Copy)]
enum Low {
    /// Zero, of either sign.
    Zero,
    /// The sign bit clear: a number that is not negative, or a not-a-number.
    SignClear,
}

impl Low {
    fn holds(self, bits: u32) -> bool {
        match self {
            Self::Zero => bits & !SIGN == 0,
            Self::SignClear => bits & SIGN == 0,
        }
    }
}

/// What the proof knows of the function's vector registers.
pub(super) struct Floats<'a> {
    /// Per instruction, the registers `xmm0` to `xmm15` it may change, as bits by number.
    writes: Vec<u16>,
    constant: Constant<'a>,
}

/// Number (0 to 15) of the vector register `register` is part of.
fn vector_number(register: Register) -> Option<usize> {
    (register.is_vector_register() && register.number() < 16).then(|| register.number())
}

/// Number of the vector register that is operand `operand` of `insn`.
fn register_operand(insn: &Instruction, operand: u32) -> Option<usize> {
    (insn.op_kind(operand) == OpKind::Register)
        .then(|| insn.op_register(operand))
        .and_then(vector_number)
}

fn is_single_compare(insn: &Instruction) -> bool {
    matches!(insn.mnemonic(), Mnemonic::Comiss | Mnemonic::Ucomiss)
}

/// Whether `insn` copies its second operand's low four bytes into its first.
fn is_copy(insn: &Instruction) -> bool {
    matches!(
        insn.mnemonic(),
        Mnemonic::Movss | Mnemonic::Movaps | Mnemonic::Movups | Mnemonic::Movdqa | Mnemonic::Movdqu
    )
}

/// Whether `insn` leaves in its first operand only bits both operands had.
fn is_and(insn: &Instruction) -> bool {
    matches!(
        insn.mnemonic(),
        Mnemonic::Andps | Mnemonic::Andpd | Mnemonic::Pand
    )
}

fn is_call(insn: &Instruction) -> bool {
    matches!(
        insn.flow_control(),
        FlowControl::Call | FlowControl::IndirectCall
    )
}

impl<'a> Floats<'a> {
    pub(super) fn scan(insns: &[Instruction], constant: Constant<'a>) -> Self {
        let mut factory = InstructionInfoFactory::new();
        let writes = insns
            .iter()
            .map(|insn| {
                // A new float mode or a restored register file: nothing is known after it.
                if matches!(
                    insn.mnemonic(),
                    Mnemonic::Ldmxcsr
                        | Mnemonic::Vldmxcsr
                        | Mnemonic::Fxrstor
                        | Mnemonic::Fxrstor64
                        | Mnemonic::Xrstor
                        | Mnemonic::Xrstor64
                ) {
                    return u16::MAX;
                }
                let mut changed = if is_call(insn) { VOLATILE } else { 0 };
                for used in factory.info(insn).used_registers() {
                    let writes_it = matches!(
                        used.access(),
                        OpAccess::Write
                            | OpAccess::CondWrite
                            | OpAccess::ReadWrite
                            | OpAccess::ReadCondWrite
                    );
                    if let (true, Some(number)) = (writes_it, vector_number(used.register())) {
                        changed |= 1 << number;
                    }
                }
                changed
            })
            .collect();
        Self { writes, constant }
    }

    /// The four constant bytes operand 1 of `insn` reads from the image, if it reads such.
    fn constant_read(&self, insn: &Instruction) -> Option<u32> {
        if insn.op1_kind() != OpKind::Memory || !insn.is_ip_rel_memory_operand() {
            return None;
        }
        (self.constant)(insn.ip_rel_memory_address())
    }
}

impl ConstantGuards {
    /// Whether the low four bytes of vector register `number` are `low` just before
    /// instruction `index`, on every path from the function's entry.
    fn low_before(
        &self,
        floats: &Floats,
        number: usize,
        index: usize,
        low: Low,
        depth: u8,
    ) -> bool {
        let bit = 1u16 << number;
        let mut seen = vec![false; self.insns.len()];
        let Some(mut work) = self.before(index) else {
            return false;
        };
        for &start in &work {
            seen[start] = true;
        }
        while let Some(at) = work.pop() {
            if floats.writes[at] & bit != 0 {
                if !self.writes_low(floats, at, number, low, depth) {
                    return false;
                }
                continue;
            }
            let Some(sources) = self.before(at) else {
                return false;
            };
            for source in sources {
                if !seen[source] {
                    seen[source] = true;
                    work.push(source);
                }
            }
        }
        true
    }

    /// Whether instruction `at`, which writes vector register `number`, leaves its low four
    /// bytes `low`.
    fn writes_low(&self, floats: &Floats, at: usize, number: usize, low: Low, depth: u8) -> bool {
        let insn = &self.insns[at];
        if insn.op_count() != 2 || register_operand(insn, 0) != Some(number) {
            return false;
        }
        let source = register_operand(insn, 1);
        if matches!(
            insn.mnemonic(),
            Mnemonic::Xorps | Mnemonic::Xorpd | Mnemonic::Pxor
        ) {
            return source == Some(number);
        }
        // A copy takes what its source holds, and the bits an `and` leaves its source had.
        if !is_copy(insn) && !is_and(insn) {
            return false;
        }
        match source {
            Some(source) => depth > 0 && self.low_before(floats, source, at, low, depth - 1),
            None => floats
                .constant_read(insn)
                .is_some_and(|bits| low.holds(bits)),
        }
    }

    /// Whether the float compare at `second` cannot find its pair equal: it sets against zero
    /// a number that the compare before it found greater in magnitude than a limit that is
    /// not negative.
    pub(super) fn unequal_to_zero(&self, floats: &Floats, second: usize) -> bool {
        let compare = &self.insns[second];
        let (true, Some(number), Some(zero)) = (
            is_single_compare(compare),
            register_operand(compare, 0),
            register_operand(compare, 1),
        ) else {
            return false;
        };
        if !self.low_before(floats, zero, second, Low::Zero, COPY_DEPTH) {
            return false;
        }
        let kept = 1u16 << number;
        // The one way here, up to the jump that let the number through.
        let mut at = second;
        let mut gate = None;
        for _ in 0..MAX_BACK {
            let (above, jumped) = match (self.falls_in[at], self.jumps_in[at].as_slice()) {
                (true, []) if at > 0 => (at - 1, false),
                (false, &[only]) => (only, true),
                _ => return false,
            };
            let insn = &self.insns[above];
            if is_conditional_jump(insn) {
                gate = Some((above, jumped));
                break;
            }
            let other_way_in = jumped && insn.flow_control() != FlowControl::UnconditionalBranch;
            if other_way_in || is_call(insn) || floats.writes[above] & kept != 0 {
                return false;
            }
            at = above;
        }
        let Some((gate, jumped)) = gate else {
            return false;
        };
        // On this side of the gate the first compare found its left side above its right.
        let above = match self.insns[gate].condition_code() {
            ConditionCode::a => jumped,
            ConditionCode::be => !jumped,
            _ => false,
        };
        let Some(first) = self.flag_setter(gate).filter(|_| above) else {
            return false;
        };
        let limit_test = &self.insns[first];
        let (true, Some(copy)) = (
            is_single_compare(limit_test),
            register_operand(limit_test, 0),
        ) else {
            return false;
        };
        if (first + 1..gate).any(|between| floats.writes[between] & kept != 0) {
            return false;
        }
        let limit_is_not_negative = match register_operand(limit_test, 1) {
            Some(limit) => self.low_before(floats, limit, first, Low::SignClear, COPY_DEPTH),
            None => floats
                .constant_read(limit_test)
                .is_some_and(|bits| Low::SignClear.holds(bits)),
        };
        limit_is_not_negative && (copy == number || self.masked_copy(floats, first, copy, number))
    }

    /// Whether vector register `copy` holds, at instruction `first`, a copy of register
    /// `number` with nothing but `and`s applied: made in the straight line of code above
    /// `first`, which leaves `number` as it is.
    fn masked_copy(&self, floats: &Floats, first: usize, copy: usize, number: usize) -> bool {
        let (copied, kept) = (1u16 << copy, 1u16 << number);
        let mut at = first;
        for _ in 0..MAX_BACK {
            if at == 0 || !self.falls_in[at] || !self.jumps_in[at].is_empty() {
                return false;
            }
            at -= 1;
            let insn = &self.insns[at];
            let writes = floats.writes[at];
            if writes & kept != 0 || is_call(insn) {
                return false;
            }
            if writes & copied == 0 {
                continue;
            }
            if insn.op_count() != 2 || register_operand(insn, 0) != Some(copy) {
                return false;
            }
            if is_copy(insn) {
                return register_operand(insn, 1) == Some(number);
            }
            if !is_and(insn) {
                return false;
            }
        }
        false
    }
}
