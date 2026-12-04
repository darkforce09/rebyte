//! A jump whose compare tests a local of the running call that the function filled with a
//! constant and that nothing since can have changed.
//!
//! MSVC inlines the assignment to a counted pointer as "release the old value, if any", also
//! where the variable was set to null some calls before and handed to nobody: the "if any"
//! cannot hold. [`stored`](super::stored) proves that in a straight line without calls; this
//! proof follows every way from the local's stores to the compare and lets calls through.
//!
//! Three things can change a local between its store and its read:
//! - A store of the function itself to its stack. Each is placed against the local; one that
//!   cannot be placed (an indexed one, one through a copy of `rsp`) ends the proof.
//! - A store through a pointer, by the function or by a function it calls. The local's own
//!   address is never taken, so a pointer leads to it only from another object of the frame
//!   whose address is taken. An object above the local does not reach it: an object is
//!   written from its address upward. An object below it does not reach it when it ends
//!   before the local: its address must go straight to calls, and by our declaration each
//!   called function must get or return that object by value, with a size that fits
//!   ([`HandedObjects`]). A pointer or a reference says nothing of where an object ends: an
//!   array may stand behind it.
//! - A called function that writes its own arguments on the stack. Arguments lie below every
//!   object of the frame, so the local must lie above one.
//!
//! The proof holds while called functions, and stores through pointers, stay inside the object
//! they were handed. Where an object ends the game's code does not say: the sizes are those of
//! our own declarations, and the proof is as good as they are.

use std::collections::HashMap;

use iced_x86::{
    FlowControl, Instruction, InstructionInfoFactory, Mnemonic, OpAccess, OpKind, Register,
};

use super::own_frame::Frame;
use super::stored::Cell;
use super::{
    ConstantGuards, ConstantJump, GuardKind, compare_flags, general_number, is_conditional_jump,
    mask,
};
use crate::engines::binary::signature::{Signature, SlotKind, WIDEST_STACK_WRITE};

/// The general registers that carry the first four arguments, by number: `rcx`, `rdx`, `r8`
/// and `r9`.
const ARGUMENTS: [usize; 4] = [1, 2, 8, 9];
/// Number of `rsp` among the general registers.
const RSP: usize = 4;
/// Bytes above the stack pointer that a call leaves to the function it calls.
const HOME: i64 = 0x20;

/// Per argument register, the size of the object a call is handed there, where it is known.
type Sizes = [Option<u8>; 4];

/// How far the calls of a function write through the addresses they are handed, as far as
/// the declarations of the called functions in our source say: the size of the object behind
/// each of the first four arguments, where the called function gets or returns that object
/// by value. An object behind a pointer or a reference, and one of 24 bytes or more, has no
/// size here.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HandedObjects {
    /// By the address a direct call goes to.
    direct: HashMap<u64, Sizes>,
    /// By the displacement at which an indirect call reads its target from a table.
    through: HashMap<i64, Sizes>,
}

impl HandedObjects {
    fn sizes(signature: &Signature) -> Sizes {
        std::array::from_fn(|position| {
            let object = signature.slots.get(position).is_some_and(|slot| {
                slot.bits == 64 && matches!(slot.kind, SlotKind::Int | SlotKind::Aggregate)
            });
            let by_value = signature.by_value.get(position).copied().unwrap_or(false);
            let cap = signature.stack_write_caps.get(position).copied()?;
            (object && by_value && cap < WIDEST_STACK_WRITE).then_some(cap)
        })
    }

    /// Notes our declaration of the function at `target`.
    pub fn note_direct(&mut self, target: u64, signature: &Signature) {
        self.direct.insert(target, Self::sizes(signature));
    }

    /// Notes the type of one indirect call of our code that reads its target at `displacement`
    /// in a table. Where several calls read at one displacement, the game's call there may be
    /// any of them: an argument keeps a size only if each gives it one, and then the largest.
    pub fn note_through(&mut self, displacement: i64, signature: &Signature) {
        let sizes = Self::sizes(signature);
        self.through
            .entry(displacement)
            .and_modify(|known| {
                for (known, new) in known.iter_mut().zip(sizes) {
                    *known = known.zip(new).map(|(one, other)| one.max(other));
                }
            })
            .or_insert(sizes);
    }

    /// The size of the object `call` is handed in argument `position`, when a declaration
    /// gives one.
    fn size(&self, call: &Instruction, position: usize) -> Option<u8> {
        let sizes = match call.op0_kind() {
            OpKind::NearBranch64 => self.direct.get(&call.near_branch_target())?,
            OpKind::Memory
                if call.memory_index() == Register::None
                    && call.segment_prefix() == Register::None
                    && general_number(call.memory_base()).is_some() =>
            {
                self.through.get(&(call.memory_displacement64() as i64))?
            }
            _ => return None,
        };
        sizes[position]
    }
}

/// A local of the running call: where it starts and ends, from the `rsp` the function was
/// entered with.
#[derive(Clone, Copy)]
struct Local {
    start: i64,
    end: i64,
}

fn is_call(insn: &Instruction) -> bool {
    matches!(
        insn.flow_control(),
        FlowControl::Call | FlowControl::IndirectCall
    )
}

fn writes(access: OpAccess) -> bool {
    matches!(
        access,
        OpAccess::Write | OpAccess::CondWrite | OpAccess::ReadWrite | OpAccess::ReadCondWrite
    )
}

impl ConstantGuards {
    /// The instructions that can run right after instruction `at`. `None` where control leaves
    /// the function other than by returning, or goes where it cannot be followed.
    fn after(&self, at: usize) -> Option<Vec<usize>> {
        let insn = &self.insns[at];
        let below = (at + 1 < self.insns.len()).then_some(at + 1);
        let target = || self.index_of.get(&insn.near_branch_target()).copied();
        match insn.flow_control() {
            FlowControl::Return => Some(Vec::new()),
            FlowControl::UnconditionalBranch => Some(vec![target()?]),
            FlowControl::ConditionalBranch => Some(vec![target()?, below?]),
            FlowControl::Next | FlowControl::Call | FlowControl::IndirectCall => Some(vec![below?]),
            _ => None,
        }
    }

    /// What instruction `at` does to `local`: `Some(Some(value))` when it fills all of it with
    /// a constant, `Some(None)` when it leaves it as it is, `None` when it may change it in a
    /// way this proof does not place.
    fn fills(
        &self,
        factory: &mut InstructionInfoFactory,
        frame: &Frame,
        local: Local,
        at: usize,
    ) -> Option<Option<u64>> {
        let insn = &self.insns[at];
        // Between the entry code and the way out only a call moves `rsp`, and gives it back.
        if self.writes[at] & (1 << RSP) != 0 && !is_call(insn) {
            return None;
        }
        let mut touched = false;
        for memory in factory.info(insn).used_memory() {
            if !writes(memory.access()) {
                continue;
            }
            let (base, index) = (memory.base(), memory.index());
            let thread_local = matches!(memory.segment(), Register::FS | Register::GS);
            if thread_local || !(frame.names_stack(base) || frame.names_stack(index)) {
                // A store through a pointer: it stays inside the object the pointer names.
                continue;
            }
            let bytes = memory.memory_size().size() as i64;
            if index != Register::None || bytes == 0 {
                return None;
            }
            let start = frame.above_entry(base, memory.displacement() as i64)?;
            touched |= start < local.end && local.start < start + bytes;
        }
        if !touched {
            return Some(None);
        }
        let cell = Cell::of(insn, 0)?;
        let start = frame.above_entry(cell.base, cell.displacement)?;
        let whole = start == local.start && start + i64::from(cell.bytes) == local.end;
        whole
            .then(|| self.stored_value(at, cell))
            .flatten()
            .map(Some)
    }

    /// The one constant `local` holds just before instruction `read`, when on every way there
    /// the function's last store that touches the local fills all of it with that constant.
    /// With it, the instructions that can run from such a store up to `read`.
    fn kept_value(&self, frame: &Frame, local: Local, read: usize) -> Option<(u64, Vec<bool>)> {
        let mut factory = InstructionInfoFactory::new();
        let mut between = vec![false; self.insns.len()];
        let mut found: Option<u64> = None;
        let mut work = self.before(read)?;
        while let Some(at) = work.pop() {
            if std::mem::replace(&mut between[at], true) {
                continue;
            }
            // In the entry code `rsp` still moves, and the local holds nothing yet.
            if at < frame.body() {
                return None;
            }
            match self.fills(&mut factory, frame, local, at)? {
                Some(value) if found.is_some_and(|known| known != value) => return None,
                Some(value) => found = Some(value),
                None => work.extend(self.before(at)?),
            }
        }
        Some((found?, between))
    }

    /// Whether the address that instruction `taken` puts into general register `number`, of an
    /// object that ends `room` bytes further up, goes nowhere but into calls that are handed
    /// an object of at most `room` bytes there. The register must be an argument register,
    /// which every call discards, and nothing may read it on the way.
    fn handed_within(
        &self,
        taken: usize,
        number: usize,
        room: i64,
        handed: &HandedObjects,
    ) -> Option<()> {
        let position = ARGUMENTS.iter().position(|&argument| argument == number)?;
        let mut factory = InstructionInfoFactory::new();
        let mut seen = vec![false; self.insns.len()];
        let mut work = self.after(taken)?;
        while let Some(at) = work.pop() {
            if std::mem::replace(&mut seen[at], true) {
                continue;
            }
            let insn = &self.insns[at];
            if is_call(insn) {
                if i64::from(handed.size(insn, position)?) > room {
                    return None;
                }
                continue;
            }
            let mut overwritten = false;
            for used in factory.info(insn).used_registers() {
                if general_number(used.register()) != Some(number) {
                    continue;
                }
                // A copy, a store of the address, a use as base: where it goes is not followed.
                // A write to part of the register leaves the rest of the address in it.
                if used.access() != OpAccess::Write || used.register().size() < 4 {
                    return None;
                }
                overwritten = true;
            }
            if !overwritten {
                work.extend(self.after(at)?);
            }
        }
        Some(())
    }

    /// Whether the copy of `rsp` that instruction `taken` puts into a register stays apart
    /// from the local's stores and its read. Stores through such a copy are stores to the
    /// stack that this proof does not place, so the copy may serve only as the base of memory
    /// operands (in the entry code also to set the frame pointer), in a straight line that
    /// ends where the register is overwritten or a call discards it, and none of that may run
    /// `between` the local's stores and its read.
    fn copy_kept_apart(&self, frame: &Frame, taken: usize, between: &[bool]) -> Option<()> {
        let copy = &self.insns[taken];
        let copies = copy.mnemonic() == Mnemonic::Mov
            && copy.op_count() == 2
            && copy.op0_kind() == OpKind::Register
            && copy.op1_kind() == OpKind::Register
            && copy.op1_register() == Register::RSP;
        if !copies || between[taken] {
            return None;
        }
        let register = copy.op0_register();
        let number = general_number(register)?;
        let bit = 1u16 << number;
        let mut factory = InstructionInfoFactory::new();
        for at in taken + 1..self.insns.len() {
            let insn = &self.insns[at];
            if between[at] || !self.straight(at) {
                return None;
            }
            let info = factory.info(insn);
            let read_as_value = (0..insn.op_count()).any(|operand| {
                insn.op_kind(operand) == OpKind::Register
                    && insn.op_register(operand).full_register() == register
                    && info.op_access(operand) != OpAccess::Write
            });
            // A use the instruction does not spell out (a string instruction's) counts too.
            let reads = info
                .used_registers()
                .iter()
                .filter(|used| {
                    general_number(used.register()) == Some(number)
                        && used.access() != OpAccess::Write
                })
                .count();
            let as_base = usize::from(insn.memory_base() == register);
            let led_on = insn.mnemonic() == Mnemonic::Lea && as_base == 1 && at >= frame.body();
            if read_as_value || reads > as_base || insn.memory_index() == register || led_on {
                return None;
            }
            if self.writes[at] & bit != 0 {
                // A call discards the copy, unless the copy is one of its arguments.
                return (!(is_call(insn) && ARGUMENTS.contains(&number))).then_some(());
            }
            if insn.flow_control() != FlowControl::Next && !is_call(insn) {
                return None;
            }
        }
        None
    }

    /// Whether nothing but the function's own placed stores can write `local` before
    /// instruction `read`, as the module's text sets out. `between` marks the instructions
    /// that can run from the local's stores up to `read`.
    fn handed_to_no_call(
        &self,
        frame: &Frame,
        local: Local,
        read: usize,
        between: &[bool],
        handed: &HandedObjects,
    ) -> Option<()> {
        // What can run before the read at all: an address taken before the local's store may
        // be kept by the function that got it and written through later.
        let mut earlier = vec![false; self.insns.len()];
        let mut work = vec![read];
        while let Some(at) = work.pop() {
            for source in self.before(at).unwrap_or_default() {
                if !std::mem::replace(&mut earlier[source], true) {
                    work.push(source);
                }
            }
        }
        let mut object_below = false;
        for (at, insn) in self.insns.iter().enumerate() {
            if !earlier[at] || !frame.takes_address(insn) {
                continue;
            }
            let entry_code = at < frame.body();
            if insn.mnemonic() != Mnemonic::Lea {
                let copies_rsp = insn.mnemonic() == Mnemonic::Mov
                    && insn.op1_kind() == OpKind::Register
                    && insn.op1_register() == Register::RSP
                    && insn.op0_register() != Register::RBP;
                // The entry code's other uses of `rsp` and `rbp` push, save and set the frame
                // pointer, which the frame's own reading has checked.
                if copies_rsp || !entry_code {
                    self.copy_kept_apart(frame, at, between)?;
                }
                continue;
            }
            if entry_code {
                continue;
            }
            if insn.memory_index() != Register::None {
                return None;
            }
            let start =
                frame.above_entry(insn.memory_base(), insn.memory_displacement64() as i64)?;
            if start >= local.end {
                continue;
            }
            let register = insn.op0_register();
            if start >= local.start || register.size() != 8 {
                return None;
            }
            self.handed_within(at, general_number(register)?, local.start - start, handed)?;
            object_below = true;
        }
        let calls_between = between
            .iter()
            .zip(&self.insns)
            .any(|(&runs, insn)| runs && is_call(insn));
        (object_below || !calls_between).then_some(())
    }

    /// The proof for the conditional jump at `index`, if its compare tests a local that holds
    /// one constant whenever the compare runs: the local itself against an immediate, or a
    /// register loaded from it. Without `handed` the proof is not tried.
    pub(super) fn kept_local_jump(
        &self,
        index: usize,
        handed: Option<&HandedObjects>,
    ) -> Option<ConstantJump> {
        let handed = handed?;
        let frame = self.frame.as_ref().filter(|frame| frame.places_rbp())?;
        let jump = &self.insns[index];
        if !is_conditional_jump(jump) {
            return None;
        }
        let setter = self.flag_setter(index)?;
        let compare = &self.insns[setter];
        if compare.op_count() != 2 {
            return None;
        }
        let (read, cell, bits) = match compare.op0_kind() {
            OpKind::Memory => {
                let cell = Cell::of(compare, 0)?;
                (setter, cell, cell.bytes * 8)
            }
            OpKind::Register => {
                let tested = compare.op0_register();
                let bits = (tested.size() * 8) as u32;
                if bits < 32 {
                    return None;
                }
                let (load, cell) = self.load_above(general_number(tested)?, setter)?;
                (load, cell, bits)
            }
            _ => return None,
        };
        let start = frame.above_entry(cell.base, cell.displacement)?;
        let local = Local {
            start,
            end: start + i64::from(cell.bytes),
        };
        // A local lies in the frame above what belongs to the functions this one calls, or in
        // the home area the caller left this function.
        let in_frame = local.start >= HOME - frame.size() && local.end <= 0;
        let in_home = local.start >= 8 && local.end <= 8 + HOME;
        if !(in_frame || in_home) {
            return None;
        }
        let (value, between) = self.kept_value(frame, local, read)?;
        self.handed_to_no_call(frame, local, read, &between, handed)?;
        let flags = compare_flags(compare, value & mask(bits), bits)?;
        Some(ConstantJump {
            address: jump.ip(),
            register: cell.base,
            value: value & mask(bits),
            taken: flags.holds(jump.condition_code())?,
            kind: GuardKind::KeptLocal,
        })
    }
}
