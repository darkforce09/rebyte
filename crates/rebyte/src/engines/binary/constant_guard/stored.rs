//! A jump whose compare tests a memory cell the function filled with a constant just before.
//!
//! MSVC writes a constructor's stores and the first use of the new object one after the other
//! without folding the load: `mov [rcx+0x20], rdi` with `rdi` zero, a few more stores, then
//! `mov rdx, [rcx+0x20]; test rdx, rdx; je`. The proof holds only in a straight line: from the
//! store to the compare no jump comes in, nothing is called, the register that holds the cell's
//! address keeps its value, and every other store goes through that same register to bytes
//! that do not overlap the cell.

use iced_x86::{
    FlowControl, Instruction, InstructionInfoFactory, Mnemonic, OpAccess, OpKind, Register,
};

use super::{
    COPY_DEPTH, ConstantGuards, ConstantJump, GuardKind, compare_flags, general_number,
    is_conditional_jump, mask,
};

/// How many instructions above a compare its store is looked for.
const MAX_BACK: usize = 48;

/// A memory cell named by a general register and a displacement.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Cell {
    pub(super) base: Register,
    pub(super) displacement: i64,
    pub(super) bytes: u32,
}

impl Cell {
    /// The cell operand `operand` of `insn` names, when it is `[register + displacement]` of
    /// one, two, four or eight bytes in the default segment.
    pub(super) fn of(insn: &Instruction, operand: u32) -> Option<Self> {
        if insn.op_kind(operand) != OpKind::Memory
            || insn.memory_index() != Register::None
            || insn.segment_prefix() != Register::None
        {
            return None;
        }
        let base = insn.memory_base();
        // Leaves out `rip`: a global can be written through any pointer.
        general_number(base)?;
        let bytes = insn.memory_size().size() as u32;
        (base.size() == 8 && matches!(bytes, 1 | 2 | 4 | 8)).then_some(Self {
            base,
            displacement: insn.memory_displacement64() as i64,
            bytes,
        })
    }

    fn overlaps(self, displacement: i64, bytes: u64) -> bool {
        let (start, end) = (
            i128::from(self.displacement),
            i128::from(self.displacement) + i128::from(self.bytes),
        );
        let other = i128::from(displacement);
        other < end && start < other + i128::from(bytes)
    }
}

impl ConstantGuards {
    /// Whether control reaches instruction `index` only from the instruction above it.
    pub(super) fn straight(&self, index: usize) -> bool {
        index > 0 && self.jumps_in[index].is_empty() && self.falls_in[index]
    }

    /// The constant `cell` holds just before instruction `index`, when an instruction in the
    /// straight line above stored it there and nothing after that can have written the cell.
    fn stored_constant(&self, cell: Cell, index: usize) -> Option<u64> {
        let base_bit = 1u16 << general_number(cell.base)?;
        let mut factory = InstructionInfoFactory::new();
        let mut at = index;
        for _ in 0..MAX_BACK {
            if !self.straight(at) {
                return None;
            }
            at -= 1;
            let insn = &self.insns[at];
            let calls = matches!(
                insn.flow_control(),
                FlowControl::Call | FlowControl::IndirectCall
            );
            if calls || insn.has_rep_prefix() || insn.has_repne_prefix() {
                return None;
            }
            let mut fills = false;
            for memory in factory.info(insn).used_memory() {
                let writes = matches!(
                    memory.access(),
                    OpAccess::Write
                        | OpAccess::CondWrite
                        | OpAccess::ReadWrite
                        | OpAccess::ReadCondWrite
                );
                if !writes {
                    continue;
                }
                // A store through another register, or one this proof cannot place, may hit
                // the cell.
                let bytes = memory.memory_size().size() as u64;
                if memory.base() != cell.base
                    || memory.index() != Register::None
                    || matches!(memory.segment(), Register::FS | Register::GS)
                    || bytes == 0
                {
                    return None;
                }
                if cell.overlaps(memory.displacement() as i64, bytes) {
                    fills = true;
                }
            }
            if fills {
                return self.stored_value(at, cell);
            }
            if self.writes[at] & base_bit != 0 {
                return None;
            }
        }
        None
    }

    /// The constant the instruction at `index` stores into exactly `cell`: `mov` of an
    /// immediate, or of a register that holds one constant on every path.
    pub(super) fn stored_value(&self, index: usize, cell: Cell) -> Option<u64> {
        let insn = &self.insns[index];
        if insn.mnemonic() != Mnemonic::Mov || insn.op_count() != 2 || Cell::of(insn, 0)? != cell {
            return None;
        }
        let bits = cell.bytes * 8;
        match insn.op1_kind() {
            OpKind::Register => {
                let source = insn.op1_register();
                // `ah` to `dh` are not the low byte of their register.
                let high_byte = matches!(
                    source,
                    Register::AH | Register::BH | Register::CH | Register::DH
                );
                if source.size() as u32 != cell.bytes || high_byte {
                    return None;
                }
                let value = self.value_before(general_number(source)?, index, COPY_DEPTH)?;
                Some(value & mask(bits))
            }
            OpKind::Immediate8
            | OpKind::Immediate16
            | OpKind::Immediate32
            | OpKind::Immediate32to64 => Some(insn.immediate(1) & mask(bits)),
            _ => None,
        }
    }

    /// The load `mov register, [cell]` that last set general register `number` above
    /// instruction `index`, in a straight line: its index and the cell.
    pub(super) fn load_above(&self, number: usize, index: usize) -> Option<(usize, Cell)> {
        let bit = 1u16 << number;
        let mut at = index;
        for _ in 0..MAX_BACK {
            if !self.straight(at) {
                return None;
            }
            at -= 1;
            if self.writes[at] & bit == 0 {
                continue;
            }
            let insn = &self.insns[at];
            let loads = insn.mnemonic() == Mnemonic::Mov
                && insn.op_count() == 2
                && insn.op0_kind() == OpKind::Register
                && general_number(insn.op0_register()) == Some(number);
            let cell = loads.then(|| Cell::of(insn, 1)).flatten()?;
            // A load of four bytes clears the upper half; a narrower one keeps what was there.
            return (insn.op0_register().size() as u32 == cell.bytes && cell.bytes >= 4)
                .then_some((at, cell));
        }
        None
    }

    /// The proof for the conditional jump at `index`, if its compare tests a cell the
    /// instructions above filled with a constant: the cell itself against an immediate, or a
    /// register loaded from it.
    pub(super) fn stored_jump(&self, index: usize) -> Option<ConstantJump> {
        let jump = &self.insns[index];
        if !is_conditional_jump(jump) {
            return None;
        }
        let setter = self.flag_setter(index)?;
        let compare = &self.insns[setter];
        if compare.op_count() != 2 {
            return None;
        }
        let (cell, value, bits) = match compare.op0_kind() {
            OpKind::Memory => {
                let cell = Cell::of(compare, 0)?;
                let value = self.stored_constant(cell, setter)?;
                (cell, value, cell.bytes * 8)
            }
            OpKind::Register => {
                let tested = compare.op0_register();
                let bits = (tested.size() * 8) as u32;
                if bits < 32 {
                    return None;
                }
                let (load, cell) = self.load_above(general_number(tested)?, setter)?;
                let value = self.stored_constant(cell, load)?;
                (cell, value & mask(bits), bits)
            }
            _ => return None,
        };
        let flags = compare_flags(compare, value, bits)?;
        Some(ConstantJump {
            address: jump.ip(),
            register: cell.base,
            value,
            taken: flags.holds(jump.condition_code())?,
            kind: GuardKind::StoredConstant,
        })
    }
}
