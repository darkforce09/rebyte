//! Proof that a compare of two pointers can only come out unequal: one side is the address of
//! a local of the running call, the other a pointer from before the call had locals.
//!
//! MSVC inlines an assignment as "unless the target is the source itself"; when the source is
//! a temporary of the function and the target one of its arguments, the two can never be the
//! same object. The proof rests on the calling convention: memory below the stack pointer a
//! function is entered with belongs to nobody, so no pointer a caller hands over (in a
//! register, moved or offset by a constant since) can be the address of a local the callee
//! creates there. The same holds for a pointer the function reads from memory before it has
//! taken the address of anything on its stack: nothing can have stored such an address yet. A
//! value read from memory later is never taken for such a pointer.

use iced_x86::{ConditionCode, FlowControl, Instruction, Mnemonic, OpKind, Register};

use super::{ConstantGuards, ConstantJump, GuardKind, general_number};

/// Number of `rsp` among the general registers.
const RSP: usize = 4;
/// Number of `rbp` among the general registers.
const RBP: usize = 5;

/// Where the function keeps its locals, read from its first instructions.
#[derive(Debug, Clone, Copy)]
pub(super) struct Frame {
    /// Bytes the entry code moves `rsp` down by.
    size: i64,
    /// What `rbp` is when it serves as frame pointer: its distance from the `rsp` at entry.
    rbp: Option<i64>,
    /// Whether the entry code made `rbp` an address of the stack, frame pointer throughout or
    /// not.
    rbp_from_rsp: bool,
    /// Index of the first instruction after the entry code.
    body: usize,
}

/// Where a register's value comes from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    /// The address of a local of the running call.
    OwnLocal,
    /// What was there before the call had locals: a register's value at entry or a pointer
    /// read from memory before any address of the stack was taken, moved or offset by a
    /// constant.
    Caller,
}

fn is_memory_base(insn: &Instruction, base: Register) -> bool {
    insn.memory_base() == base
        && insn.memory_index() == Register::None
        && insn.segment_prefix() == Register::None
}

impl Frame {
    /// Reads the entry code: pushes, `sub rsp, n` (also after a stack probe), saves of
    /// registers, and the one instruction that makes `rbp` a frame pointer. `None` when `rsp`
    /// moves anywhere else than in that entry code, at calls, or on the way out.
    pub(super) fn scan(insns: &[Instruction], writes: &[u16]) -> Option<Self> {
        let mut size = 0i64;
        let mut rbp = None;
        let mut probe: Option<i64> = None;
        // Where `rax` points while it holds a copy of `rsp` (`mov rax, rsp` at the top).
        let mut alias: Option<i64> = None;
        let mut end = 0;
        for (index, insn) in insns.iter().enumerate() {
            let two_registers = insn.op_count() == 2 && insn.op0_kind() == OpKind::Register;
            match insn.mnemonic() {
                Mnemonic::Push if insn.op0_kind() == OpKind::Register => size += 8,
                Mnemonic::Sub if two_registers && insn.op0_register() == Register::RSP => {
                    size += match insn.op1_kind() {
                        OpKind::Immediate8to64 | OpKind::Immediate32to64 => {
                            insn.immediate(1) as i64
                        }
                        OpKind::Register if insn.op1_register() == Register::RAX => probe?,
                        _ => return None,
                    };
                    end = index + 1;
                    break;
                }
                // The size a stack probe is called with, and the probe itself.
                Mnemonic::Mov
                    if two_registers
                        && insn.op0_register() == Register::EAX
                        && insn.op1_kind() == OpKind::Immediate32 =>
                {
                    probe = Some(i64::from(insn.immediate32()));
                    alias = None;
                }
                Mnemonic::Call if probe.is_some() => {}
                Mnemonic::Lea
                    if two_registers
                        && insn.op0_register() == Register::RBP
                        && is_memory_base(insn, Register::RSP) =>
                {
                    rbp = Some(-size + insn.memory_displacement64() as i64);
                }
                Mnemonic::Mov
                    if two_registers
                        && insn.op0_register() == Register::RBP
                        && insn.op1_kind() == OpKind::Register
                        && insn.op1_register() == Register::RSP =>
                {
                    rbp = Some(-size);
                }
                Mnemonic::Lea
                    if two_registers
                        && insn.op0_register() == Register::RBP
                        && is_memory_base(insn, Register::RAX)
                        && alias.is_some() =>
                {
                    rbp = alias.map(|at| at + insn.memory_displacement64() as i64);
                }
                Mnemonic::Mov
                    if two_registers
                        && insn.op0_register() == Register::RAX
                        && insn.op1_kind() == OpKind::Register
                        && insn.op1_register() == Register::RSP =>
                {
                    alias = Some(-size);
                }
                // Saves of registers and arguments into the frame or the home space.
                Mnemonic::Mov | Mnemonic::Movaps | Mnemonic::Movss | Mnemonic::Movsd
                    if insn.op0_kind() == OpKind::Memory =>
                {
                    if !is_memory_base(insn, Register::RSP) && insn.memory_base() != Register::RAX {
                        return None;
                    }
                }
                Mnemonic::Mov
                    if two_registers
                        && insn.op1_kind() == OpKind::Register
                        && insn.op0_register() != Register::RBP =>
                {
                    // A copy of an argument or of `rsp` (`mov rax, rsp`) into another register.
                }
                _ => return None,
            }
        }
        if end == 0 {
            return None;
        }
        // After the entry code `rsp` may change only at calls and where the function leaves.
        let stable = |index: usize, register: usize| {
            let insn = &insns[index];
            writes[index] & (1 << register) == 0
                || matches!(
                    insn.flow_control(),
                    FlowControl::Call | FlowControl::IndirectCall | FlowControl::Return
                )
                || leaves(insns, index)
        };
        if !(end..insns.len()).all(|index| stable(index, RSP)) {
            return None;
        }
        let rbp_from_rsp = rbp.is_some();
        if rbp_from_rsp && !(end..insns.len()).all(|index| stable(index, RBP)) {
            rbp = None;
        }
        Some(Self {
            size,
            rbp,
            rbp_from_rsp,
            body: end,
        })
    }

    /// Bytes the entry code moves `rsp` down by.
    pub(super) fn size(&self) -> i64 {
        self.size
    }

    /// Index of the first instruction after the entry code.
    pub(super) fn body(&self) -> usize {
        self.body
    }

    /// Whether `register` is an address of the stack throughout the function's body: `rsp`,
    /// or `rbp` as frame pointer.
    pub(super) fn names_stack(&self, register: Register) -> bool {
        register == Register::RSP || (register == Register::RBP && self.rbp.is_some())
    }

    /// Whether every address of the stack the body forms off `rbp` can be placed: `rbp` is
    /// the frame pointer throughout, or the entry code never made it an address of the stack.
    pub(super) fn places_rbp(&self) -> bool {
        self.rbp.is_some() || !self.rbp_from_rsp
    }

    /// Where `[base + displacement]` lies from the `rsp` the function was entered with, for
    /// an instruction of the body whose `base` is `rsp` or the frame pointer.
    pub(super) fn above_entry(&self, base: Register, displacement: i64) -> Option<i64> {
        match base {
            Register::RSP => Some(displacement - self.size),
            Register::RBP => self.rbp.map(|rbp| rbp + displacement),
            _ => None,
        }
    }

    /// Whether the instructions right before `index` give the whole frame back: the pops of the
    /// way out and the `add rsp, n` before them. An indirect jump there is a tail call. The
    /// targets of a jump table are code of the function, which runs with the frame in place.
    pub(super) fn undone_before(&self, insns: &[Instruction], index: usize) -> bool {
        let mut given_back = 0i64;
        for insn in insns[..index].iter().rev() {
            let to_register = insn.op0_kind() == OpKind::Register;
            match insn.mnemonic() {
                Mnemonic::Pop if to_register => given_back += 8,
                Mnemonic::Add
                    if to_register
                        && insn.op0_register() == Register::RSP
                        && matches!(
                            insn.op1_kind(),
                            OpKind::Immediate8to64 | OpKind::Immediate32to64
                        ) =>
                {
                    given_back += insn.immediate(1) as i64;
                    break;
                }
                _ => break,
            }
        }
        self.size > 0 && given_back == self.size
    }

    /// Whether `insn` puts an address of the stack into a register or into memory: a `lea` off
    /// `rsp`, a copy of `rsp`, and the same for `rbp` where the entry code set it from `rsp`.
    /// The instructions that only move `rsp` (the frame's `sub` and `add`, pops, calls) do not.
    pub(super) fn takes_address(&self, insn: &Instruction) -> bool {
        let of_stack = |register: Register| {
            register == Register::RSP || (self.rbp_from_rsp && register == Register::RBP)
        };
        let names = |operand: u32| {
            insn.op_kind(operand) == OpKind::Register && of_stack(insn.op_register(operand))
        };
        match insn.mnemonic() {
            Mnemonic::Lea => of_stack(insn.memory_base()) || of_stack(insn.memory_index()),
            Mnemonic::Pop | Mnemonic::Call | Mnemonic::Ret => false,
            Mnemonic::Add | Mnemonic::Sub if names(0) => insn.op1_kind() == OpKind::Register,
            _ => (0..insn.op_count()).any(names),
        }
    }

    /// Whether `lea`'s address is that of a local: below the `rsp` the function was entered
    /// with and inside what its entry code set aside.
    fn holds(&self, insn: &Instruction) -> bool {
        let displacement = insn.memory_displacement64() as i64;
        let from_entry = if is_memory_base(insn, Register::RSP) {
            -self.size + displacement
        } else if is_memory_base(insn, Register::RBP) {
            match self.rbp {
                Some(rbp) => rbp + displacement,
                None => return false,
            }
        } else {
            return false;
        };
        (-self.size..0).contains(&from_entry)
    }
}

/// Whether only instructions that undo the frame follow `index` up to a `ret` or a jump away.
fn leaves(insns: &[Instruction], index: usize) -> bool {
    for insn in insns.iter().skip(index).take(24) {
        match insn.mnemonic() {
            Mnemonic::Ret | Mnemonic::Jmp => return true,
            Mnemonic::Mov
            | Mnemonic::Movaps
            | Mnemonic::Movups
            | Mnemonic::Lea
            | Mnemonic::Add
            | Mnemonic::Pop => {}
            _ => return false,
        }
    }
    false
}

impl ConstantGuards {
    /// The origin instruction `index`, which writes general register `number`, gives it.
    fn written_origin(&self, index: usize, number: usize, depth: u8) -> Option<Origin> {
        let insn = &self.insns[index];
        let frame = self.frame.as_ref()?;
        if insn.op_count() != 2 || insn.op0_kind() != OpKind::Register || depth == 0 {
            return None;
        }
        let target = insn.op0_register();
        if general_number(target) != Some(number) || target.size() != 8 {
            return None;
        }
        match insn.mnemonic() {
            Mnemonic::Lea if frame.holds(insn) => Some(Origin::OwnLocal),
            // A constant added to a pointer: the same object as before, or one beside it.
            Mnemonic::Lea
                if insn.memory_index() == Register::None
                    && insn.segment_prefix() == Register::None =>
            {
                let base = general_number(insn.memory_base())?;
                let frame_pointer = base == RSP || (base == RBP && frame.rbp.is_some());
                match self.origin_before(base, index, depth - 1)? {
                    Origin::Caller if !frame_pointer => Some(Origin::Caller),
                    _ => None,
                }
            }
            // The same in place: `add rdi, 0x1bf8` for the address of a member.
            Mnemonic::Add | Mnemonic::Sub
                if matches!(
                    insn.op1_kind(),
                    OpKind::Immediate8to64 | OpKind::Immediate32to64
                ) =>
            {
                let frame_pointer = number == RSP || (number == RBP && frame.rbp.is_some());
                match self.origin_before(number, index, depth - 1)? {
                    Origin::Caller if !frame_pointer => Some(Origin::Caller),
                    _ => None,
                }
            }
            Mnemonic::Mov if insn.op1_kind() == OpKind::Register => {
                let source = insn.op1_register();
                if source.size() != 8 || source == Register::RSP {
                    return None;
                }
                self.origin_before(general_number(source)?, index, depth - 1)
            }
            // A pointer read while no address of the stack exists outside `rsp` itself.
            Mnemonic::Mov
                if insn.op1_kind() == OpKind::Memory
                    && self.no_stack_address_before(index, frame) =>
            {
                Some(Origin::Caller)
            }
            _ => None,
        }
    }

    /// Whether no instruction that can run before instruction `index` takes an address of the
    /// stack. Memory read at `index` then holds no pointer to a local of this call: no register
    /// and no cell has been given one.
    fn no_stack_address_before(&self, index: usize, frame: &Frame) -> bool {
        let mut seen = vec![false; self.insns.len()];
        let mut work = vec![index];
        while let Some(at) = work.pop() {
            let mut sources = self.jumps_in[at].clone();
            if at > 0 && self.falls_in[at] {
                sources.push(at - 1);
            }
            for source in sources {
                if seen[source] {
                    continue;
                }
                seen[source] = true;
                if frame.takes_address(&self.insns[source]) {
                    return false;
                }
                work.push(source);
            }
        }
        true
    }

    /// The one origin general register `number` has just before instruction `index`, when every
    /// path from the function's entry gives it the same.
    fn origin_before(&self, number: usize, index: usize, depth: u8) -> Option<Origin> {
        let bit = 1u16 << number;
        let mut found: Option<Origin> = None;
        let mut merge = |origin: Origin| match found {
            Some(known) if known != origin => None,
            _ => {
                found = Some(origin);
                Some(())
            }
        };
        let mut seen = vec![false; self.insns.len()];
        let mut work = vec![index];
        while let Some(start) = work.pop() {
            // Scan back from the instruction above `start`.
            let mut at = start;
            loop {
                if at == 0 {
                    // The function's entry: what the caller left in the register.
                    if number == RSP {
                        return None;
                    }
                    merge(Origin::Caller)?;
                }
                let mut sources = self.jumps_in[at].clone();
                if at > 0 && self.falls_in[at] {
                    sources.push(at - 1);
                }
                if sources.is_empty() {
                    if at == 0 {
                        break;
                    }
                    return None;
                }
                let mut next = None;
                for source in sources {
                    if self.writes[source] & bit != 0 {
                        merge(self.written_origin(source, number, depth)?)?;
                    } else if !seen[source] {
                        seen[source] = true;
                        if next.is_none() {
                            next = Some(source);
                        } else {
                            work.push(source);
                        }
                    }
                }
                match next {
                    Some(source) => at = source,
                    None => break,
                }
            }
        }
        found
    }

    /// The proof for the jump at `index`, if it follows a compare of the address of an own
    /// local with a pointer from before the call had locals.
    pub(super) fn own_frame_jump(&self, index: usize) -> Option<ConstantJump> {
        let jump = &self.insns[index];
        let taken = match jump.condition_code() {
            ConditionCode::ne => true,
            ConditionCode::e => false,
            _ => return None,
        };
        let setter = self.flag_setter(index)?;
        let compare = &self.insns[setter];
        if compare.mnemonic() != Mnemonic::Cmp
            || compare.op0_kind() != OpKind::Register
            || compare.op1_kind() != OpKind::Register
        {
            return None;
        }
        let (left, right) = (compare.op0_register(), compare.op1_register());
        if left.size() != 8 || right.size() != 8 {
            return None;
        }
        let depth = 4;
        let left_origin = self.origin_before(general_number(left)?, setter, depth)?;
        let right_origin = self.origin_before(general_number(right)?, setter, depth)?;
        let local = match (left_origin, right_origin) {
            (Origin::OwnLocal, Origin::Caller) => left,
            (Origin::Caller, Origin::OwnLocal) => right,
            _ => return None,
        };
        Some(ConstantJump {
            address: jump.ip(),
            register: local,
            value: 0,
            taken,
            kind: GuardKind::OwnFrame,
        })
    }
}
