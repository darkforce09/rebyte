//! A jump that asks whether a count has room for one more, behind a jump that said it has none.
//!
//! MSVC's inlined array growth reads `count` and `capacity` and goes on only where the array is
//! full: `cmp r8d, ecx; jl done`. It then works out the new capacity and asks again in another
//! form: `lea eax, [r8 + 1]; cmp ecx, eax; jl grow`. With `count >= capacity`, `capacity <
//! count + 1` holds for every count but one: at 2,147,483,647 the sum wraps to the smallest
//! number and the jump is not taken. The code on the jump's other way therefore runs only for
//! an array that already holds 2,147,483,647 elements.
//!
//! The proof is read off one straight line, from the first jump's way past it down to the
//! second compare, with nothing between that writes the count or the capacity.

use iced_x86::{ConditionCode, Mnemonic, OpKind, Register};

use super::{ConstantGuards, ConstantJump, GuardKind, general_number, is_conditional_jump};

/// How many instructions above the second compare the first jump is looked for.
const MAX_BACK: usize = 24;

/// The largest count: one more wraps to the smallest number.
const LARGEST_COUNT: u64 = 0x7fff_ffff;

impl ConstantGuards {
    /// The proof for the conditional jump at `index`, if it reads `capacity < count + 1` behind
    /// a jump that let through only `count >= capacity`.
    pub(super) fn growth_jump(&self, index: usize) -> Option<ConstantJump> {
        let jump = &self.insns[index];
        if !is_conditional_jump(jump) || jump.condition_code() != ConditionCode::l {
            return None;
        }
        let second = self.flag_setter(index)?;
        let (capacity, sum) = registers_compared(&self.insns[second])?;
        let capacity_bit = 1u16 << general_number(capacity)?;
        let sum_bit = 1u16 << general_number(sum)?;
        // Up the straight line: first to where the sum was made, then to the first jump.
        let mut count: Option<Register> = None;
        let mut at = second;
        for _ in 0..MAX_BACK {
            if !self.falls_in[at] || !self.jumps_in[at].is_empty() || at == 0 {
                return None;
            }
            at -= 1;
            let insn = &self.insns[at];
            let Some(counted) = count else {
                if let Some(base) = one_more_than(insn, sum) {
                    count = Some(base);
                } else if self.writes[at] & (sum_bit | capacity_bit) != 0 {
                    return None;
                }
                continue;
            };
            let count_bit = 1u16 << general_number(counted)?;
            if is_conditional_jump(insn) {
                // The way past `cmp count, capacity; jl` is the one with `count >= capacity`.
                let first = self.flag_setter(at)?;
                let full = insn.condition_code() == ConditionCode::l
                    && registers_compared(&self.insns[first]).is_some_and(|(left, right)| {
                        left.full_register() == counted.full_register() && right == capacity
                    })
                    && !(first + 1..at)
                        .any(|between| self.writes[between] & (count_bit | capacity_bit) != 0);
                return full.then_some(ConstantJump {
                    address: jump.ip(),
                    register: counted.full_register(),
                    value: LARGEST_COUNT,
                    taken: true,
                    kind: GuardKind::CountAtLimit,
                });
            }
            if self.writes[at] & (count_bit | capacity_bit) != 0 {
                return None;
            }
        }
        None
    }
}

/// The two 32-bit registers of `cmp left, right`.
fn registers_compared(insn: &iced_x86::Instruction) -> Option<(Register, Register)> {
    let both = insn.mnemonic() == Mnemonic::Cmp
        && insn.op_count() == 2
        && insn.op0_kind() == OpKind::Register
        && insn.op1_kind() == OpKind::Register
        && insn.op0_register().size() == 4
        && insn.op1_register().size() == 4;
    both.then(|| (insn.op0_register(), insn.op1_register()))
}

/// The register `base` of `lea sum, [base + 1]`, when `insn` is that with a 32-bit `sum`.
fn one_more_than(insn: &iced_x86::Instruction, sum: Register) -> Option<Register> {
    let made = insn.mnemonic() == Mnemonic::Lea
        && insn.op0_kind() == OpKind::Register
        && insn.op0_register() == sum
        && insn.memory_index() == Register::None
        && insn.memory_base() != Register::None
        && insn.memory_base() != Register::RIP
        && insn.memory_displacement64() == 1;
    made.then(|| insn.memory_base())
}
