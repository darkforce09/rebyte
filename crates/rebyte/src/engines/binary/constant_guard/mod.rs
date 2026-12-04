//! Static proof that a conditional jump of a function can only go one way: the register its
//! compare tests holds one constant on every path that leads there, or the cell it tests was
//! filled with a constant just before ([`stored`]), or the register's sign is known from the
//! jump before ([`sign`]), or the jumps on the way to it have settled the flags it reads
//! ([`retest`]), also with what a limit says about a float ([`float_limit`]), or the local it
//! tests was filled with a constant and handed to no call since ([`kept_local`]).
//!
//! MSVC inlines assignments of counted pointers and strings as "release the old value, if any";
//! right after the variable was set to null the "if any" can never hold, yet its code stays in
//! the function. No input reaches such code, so the coverage search cannot either.
//!
//! The proof reads the function's bytes and constants of the image. It follows the direct jumps between the
//! function's own instructions and gives up (`None`) on anything it cannot follow: a jump
//! through a register or table (other than a tail call, which comes after the frame was given
//! back), a jump into the middle of an instruction, or undecodable bytes.
//! A caller must not ask for a function whose `catch` blocks resume inside it: such a function
//! is entered at places no jump shows. Calls are taken to keep the registers the calling
//! convention makes a callee preserve.

use std::collections::HashMap;

use iced_x86::{
    ConditionCode, Decoder, DecoderOptions, FlowControl, Instruction, InstructionInfoFactory,
    Mnemonic, OpAccess, OpKind, Register,
};

mod flags;
mod float_limit;
mod growth;
mod kept_local;
mod own_frame;
mod reach;
mod retest;
mod sign;
mod stored;
#[cfg(test)]
mod tests;

use flags::{Flags, compare_flags, has_immediate, mask};
pub use float_limit::Constant;
pub use kept_local::HandedObjects;

/// The registers a call may change: `rax`, `rcx`, `rdx` and `r8` to `r11`, as bits by number.
const VOLATILE: u16 = 0b0000_1111_0000_0111;
/// How many register copies (`mov a, b`) one question follows back.
const COPY_DEPTH: u8 = 4;

/// Why a jump can only go one way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardKind {
    /// Its compare tests a register that holds one constant on every path.
    Constant,
    /// Its compare tests a memory cell the instructions just above filled with one constant,
    /// with nothing between that can write the cell.
    StoredConstant,
    /// Its compare sets a register whose sign the jump above fixed against a constant of the
    /// other sign.
    KnownSign,
    /// It reads flags that the conditional jumps on the one way to it have already settled.
    SettledFlags,
    /// The same, where the flags are those of a float set against zero and the float is not
    /// zero: a compare before found it greater in magnitude than a limit that is not negative.
    AboveALimit,
    /// Its compare sets the address of a local of the running call against a pointer from
    /// before the call had locals (one the caller supplied, or one read from memory before the
    /// function took an address of its stack): unequal whenever the caller keeps to the calling
    /// convention.
    OwnFrame,
    /// Its compare asks whether a count has room for one more behind a jump that said it has
    /// none: it goes the other way only for a count of 2,147,483,647.
    CountAtLimit,
    /// Its compare tests a local of the running call that the function filled with one
    /// constant on every way there. The local's address is never taken, and each object of the
    /// frame below it whose address is taken goes to calls that our declarations hand an object
    /// which ends before the local: it holds while calls write only into what they are handed.
    KeptLocal,
}

impl GuardKind {
    /// Whether the proof reads the function's bytes alone, with no word about its callers.
    pub fn from_bytes_alone(self) -> bool {
        self.rank() == 0
    }

    /// Whether some input still sends the jump the other way: a count at the largest number
    /// is an input like any other, a pointer into the frame of the call it is passed to is
    /// not one a caller can form.
    pub fn open_to_an_input(self) -> bool {
        self == Self::CountAtLimit
    }

    /// How much a proof of this kind leaves open: nothing, a caller that breaks the calling
    /// convention, also a count at the largest number, or also a called function that writes
    /// outside the object it was handed. A list asked for with one kind holds what the kinds
    /// up to its rank prove.
    fn rank(self) -> u8 {
        match self {
            Self::OwnFrame => 1,
            Self::CountAtLimit => 2,
            Self::KeptLocal => 3,
            _ => 0,
        }
    }
}

/// One conditional jump that can only go one way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConstantJump {
    /// Address of the jump.
    pub address: u64,
    /// The full register its compare tests; for a stored constant, the register that holds
    /// the cell's address; none for settled flags.
    pub register: Register,
    /// The one value the tested register or cell can hold at the compare; for a known sign,
    /// the constant the register is compared with; zero for settled flags.
    pub value: u64,
    /// Whether the jump is always taken; otherwise it never is.
    pub taken: bool,
    /// What the proof rests on.
    pub kind: GuardKind,
}

/// The decoded function with what is known of its jumps.
#[derive(Debug)]
pub struct ConstantGuards {
    insns: Vec<Instruction>,
    index_of: HashMap<u64, usize>,
    /// Per instruction, the general registers it may change, as bits by register number.
    writes: Vec<u16>,
    /// Per instruction, the instructions whose jump lands on it.
    jumps_in: Vec<Vec<usize>>,
    /// Per instruction, whether control can fall into it from the instruction before.
    falls_in: Vec<bool>,
    /// Where the locals live, when the entry code can be read.
    frame: Option<own_frame::Frame>,
    constant: HashMap<usize, ConstantJump>,
}

/// Number (0 to 15) of the general register `register` is part of, in encoding order.
fn general_number(register: Register) -> Option<usize> {
    let full = register.full_register();
    let number = full as usize;
    let first = Register::RAX as usize;
    (first..first + 16)
        .contains(&number)
        .then_some(number - first)
}

fn falls_through(insn: &Instruction) -> bool {
    !matches!(
        insn.flow_control(),
        FlowControl::UnconditionalBranch
            | FlowControl::IndirectBranch
            | FlowControl::Return
            | FlowControl::Interrupt
            | FlowControl::Exception
    )
}

fn is_conditional_jump(insn: &Instruction) -> bool {
    insn.flow_control() == FlowControl::ConditionalBranch
        && insn.condition_code() != ConditionCode::None
        && matches!(
            insn.op0_kind(),
            OpKind::NearBranch16 | OpKind::NearBranch32 | OpKind::NearBranch64
        )
}

impl ConstantGuards {
    /// Decodes the function at `address` and finds its jumps that can only go one way.
    /// `constant` reads the image where no code can change it; one that knows nothing leaves
    /// out the proofs that need a constant.
    pub fn analyze(bytes: &[u8], address: u64, constant: Constant<'_>) -> Option<Self> {
        Self::analyze_with(bytes, address, constant, None)
    }

    /// The same; with what our declarations say of the objects the function's calls are
    /// handed, it adds the jumps that test a local no call can have changed.
    pub fn analyze_with(
        bytes: &[u8],
        address: u64,
        constant: Constant<'_>,
        handed: Option<&HandedObjects>,
    ) -> Option<Self> {
        let mut decoder = Decoder::with_ip(64, bytes, address, DecoderOptions::NONE);
        let mut insns = Vec::new();
        while decoder.can_decode() {
            let insn = decoder.decode();
            if insn.is_invalid() {
                return None;
            }
            insns.push(insn);
        }
        let index_of: HashMap<u64, usize> = insns
            .iter()
            .enumerate()
            .map(|(index, insn)| (insn.ip(), index))
            .collect();
        let end = address.saturating_add(bytes.len() as u64);
        let mut factory = InstructionInfoFactory::new();
        let mut writes = Vec::with_capacity(insns.len());
        let mut jumps_in = vec![Vec::new(); insns.len()];
        let mut falls_in = vec![false; insns.len()];
        let mut indirect: Vec<usize> = Vec::new();
        for (index, insn) in insns.iter().enumerate() {
            let flow = insn.flow_control();
            if flow == FlowControl::XbeginXabortXend {
                return None;
            }
            if flow == FlowControl::IndirectBranch {
                indirect.push(index);
            }
            let mut changed = 0u16;
            for used in factory.info(insn).used_registers() {
                let writes_it = matches!(
                    used.access(),
                    OpAccess::Write
                        | OpAccess::CondWrite
                        | OpAccess::ReadWrite
                        | OpAccess::ReadCondWrite
                );
                if let (true, Some(number)) = (writes_it, general_number(used.register())) {
                    changed |= 1 << number;
                }
            }
            if matches!(flow, FlowControl::Call | FlowControl::IndirectCall) {
                changed |= VOLATILE;
            }
            writes.push(changed);
            if matches!(
                flow,
                FlowControl::ConditionalBranch | FlowControl::UnconditionalBranch
            ) {
                let target = insn.near_branch_target();
                if (address..end).contains(&target) {
                    jumps_in[*index_of.get(&target)?].push(index);
                }
            }
            if falls_through(insn) && index + 1 < insns.len() {
                falls_in[index + 1] = true;
            }
        }
        let frame = own_frame::Frame::scan(&insns, &writes);
        // An indirect jump may go through a jump table, whose targets no decoding shows: what
        // can run before an instruction is then unknown. Only a tail call is let through.
        let tail_call = |&index: &usize| {
            frame
                .as_ref()
                .is_some_and(|frame| frame.undone_before(&insns, index))
        };
        if !indirect.iter().all(tail_call) {
            return None;
        }
        let mut guards = Self {
            insns,
            index_of,
            writes,
            jumps_in,
            falls_in,
            frame,
            constant: HashMap::new(),
        };
        let floats = float_limit::Floats::scan(&guards.insns, constant);
        guards.constant = (0..guards.insns.len())
            .filter_map(|index| {
                let jump = guards
                    .constant_jump(index)
                    .or_else(|| guards.stored_jump(index))
                    .or_else(|| guards.sign_jump(index))
                    .or_else(|| guards.retest_jump(index, &floats))
                    .or_else(|| guards.own_frame_jump(index))
                    .or_else(|| guards.growth_jump(index))
                    .or_else(|| guards.kept_local_jump(index, handed))?;
                Some((index, jump))
            })
            .collect();
        Some(guards)
    }

    /// The jumps that can only go one way, in address order.
    pub fn constant_jumps(&self) -> Vec<ConstantJump> {
        let mut jumps: Vec<ConstantJump> = self.constant.values().copied().collect();
        jumps.sort_by_key(|jump| jump.address);
        jumps
    }

    /// The constant `insn`, which writes general register `number`, leaves in all of it.
    fn written_constant(&self, index: usize, number: usize, depth: u8) -> Option<u64> {
        let insn = &self.insns[index];
        if insn.op_count() != 2 || insn.op0_kind() != OpKind::Register {
            return None;
        }
        let target = insn.op0_register();
        let bits = (target.size() * 8) as u32;
        // A write to 8 or 16 bits leaves the rest of the register as it was.
        if general_number(target) != Some(number) || bits < 32 {
            return None;
        }
        match insn.mnemonic() {
            Mnemonic::Xor | Mnemonic::Sub
                if insn.op1_kind() == OpKind::Register && insn.op1_register() == target =>
            {
                Some(0)
            }
            Mnemonic::Mov if insn.op1_kind() == OpKind::Register => {
                let source = insn.op1_register();
                if source.size() != target.size() || depth == 0 {
                    return None;
                }
                let value = self.value_before(general_number(source)?, index, depth - 1)?;
                Some(value & mask(bits))
            }
            Mnemonic::Mov
                if matches!(
                    insn.op1_kind(),
                    OpKind::Immediate32 | OpKind::Immediate64 | OpKind::Immediate32to64
                ) =>
            {
                Some(insn.immediate(1) & mask(bits))
            }
            _ => None,
        }
    }

    /// The instructions that can run just before instruction `at`: the one above it, when
    /// control falls out of that one, and the jumps that land on `at`. `None` when a value at
    /// `at` cannot be followed back: at the function's entry, where the caller's values come
    /// in, and at an instruction nothing in the function leads to.
    fn before(&self, at: usize) -> Option<Vec<usize>> {
        if at == 0 {
            return None;
        }
        let mut sources = self.jumps_in[at].clone();
        if self.falls_in[at] {
            sources.push(at - 1);
        }
        (!sources.is_empty()).then_some(sources)
    }

    /// The one value general register `number` can hold just before instruction `index`, when
    /// every path from the function's entry leaves the same constant there.
    fn value_before(&self, number: usize, index: usize, depth: u8) -> Option<u64> {
        let bit = 1u16 << number;
        let mut found: Option<u64> = None;
        let mut seen = vec![false; self.insns.len()];
        // Each entry is an instruction to scan back from, itself included.
        let mut work = self.before(index)?;
        for &start in &work {
            seen[start] = true;
        }
        while let Some(start) = work.pop() {
            let mut at = start;
            loop {
                if self.writes[at] & bit != 0 {
                    let value = self.written_constant(at, number, depth)?;
                    if found.is_some_and(|known| known != value) {
                        return None;
                    }
                    found = Some(value);
                    break;
                }
                let sources = self.before(at)?;
                if let [only] = *sources.as_slice()
                    && only + 1 == at
                {
                    if seen[only] {
                        break;
                    }
                    seen[only] = true;
                    at = only;
                } else {
                    for source in sources {
                        if !seen[source] {
                            seen[source] = true;
                            work.push(source);
                        }
                    }
                    break;
                }
            }
        }
        found
    }

    /// The instruction that sets the flags the jump at `index` reads: the nearest one above
    /// it that changes flags, with no way into the instructions between.
    fn flag_setter(&self, index: usize) -> Option<usize> {
        let mut setter = index;
        loop {
            if !self.jumps_in[setter].is_empty() || !self.falls_in[setter] || setter == 0 {
                return None;
            }
            setter -= 1;
            let above = &self.insns[setter];
            // A called function leaves flags of its own, so a call ends the search too.
            let calls = matches!(
                above.flow_control(),
                FlowControl::Call | FlowControl::IndirectCall
            );
            if above.rflags_modified() != 0 || calls {
                return Some(setter);
            }
        }
    }

    /// The proof for the conditional jump at `index`, if it can only go one way.
    fn constant_jump(&self, index: usize) -> Option<ConstantJump> {
        let jump = &self.insns[index];
        if !is_conditional_jump(jump) {
            return None;
        }
        let setter = self.flag_setter(index)?;
        let compare = &self.insns[setter];
        if compare.op_count() != 2 || compare.op0_kind() != OpKind::Register {
            return None;
        }
        let tested = compare.op0_register();
        let bits = (tested.size() * 8) as u32;
        if bits < 32 {
            return None;
        }
        let number = general_number(tested)?;
        let value = self.value_before(number, setter, COPY_DEPTH)?;
        let flags = compare_flags(compare, value & mask(bits), bits)?;
        Some(ConstantJump {
            address: jump.ip(),
            register: tested.full_register(),
            value,
            taken: flags.holds(jump.condition_code())?,
            kind: GuardKind::Constant,
        })
    }
}
