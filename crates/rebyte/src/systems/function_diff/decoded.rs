//! Decodes one function's machine code into instructions whose references (call targets,
//! rip-relative constants, stack slots) are resolved by meaning rather than by encoded value,
//! so the game's code and the compiled object compare even where code and data moved.

use std::collections::BTreeMap;

use iced_x86::{Decoder, DecoderOptions, FlowControl, Instruction, Mnemonic, OpKind, Register};
use serde::Serialize;

use crate::engines::binary::byte_compare;
use crate::engines::binary::object_file::{ObjectFile, address_of_name};
use crate::engines::binary::orig_image::OrigImage;

/// What a call instruction calls, independent of where the instruction sits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum CallSig {
    /// A direct call, or an indirect call through a fixed data slot, by game address.
    Address(u64),
    /// A symbol without a game address in its name (CRT helper, import, local label).
    Name(String),
    /// An indirect call through `[register + displacement]`, by displacement (virtual slot).
    Slot(i64),
    /// An indirect call through a register.
    Register,
}

impl CallSig {
    /// Short label for reports: `FUN_14…`, the symbol name, `[+0x18]`, or `reg`.
    pub fn label(&self) -> String {
        match self {
            Self::Address(address) => format!("FUN_{address:x}"),
            Self::Name(name) => name.clone(),
            Self::Slot(disp) if *disp < 0 => format!("[-{:#x}]", disp.unsigned_abs()),
            Self::Slot(disp) => format!("[+{disp:#x}]"),
            Self::Register => "reg".to_string(),
        }
    }
}

/// The base register of a stack memory operand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub enum StackBase {
    Rbp,
    Rsp,
}

/// A stack memory operand `[rbp ± disp]` or `[rsp ± disp]` without an index register.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StackRef {
    pub base: StackBase,
    pub disp: i64,
    /// The instruction is a `lea`: the slot's address escapes.
    pub address_taken: bool,
}

/// What a rip-relative or branch field refers to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reference {
    /// A game address (orig target, or a recomp symbol named `FUN_`/`DAT_`/`PTR_14…`).
    Address(u64),
    /// A recomp literal symbol (`__real@…`, `__xmm@…`): its bytes.
    Literal(Vec<u8>),
    /// A recomp symbol without a game address.
    Name(String),
    /// A branch target inside the function, as an offset from its start.
    Internal(u32),
}

/// One decoded instruction of a function.
#[derive(Debug, Clone)]
pub struct Insn {
    /// Offset from the function start.
    pub off: u32,
    pub len: u32,
    pub instruction: Instruction,
    /// Bytes with rip-relative displacements and branch fields zeroed (position independent).
    pub masked: Vec<u8>,
    pub reference: Option<Reference>,
    pub call: Option<CallSig>,
    pub stack: Option<StackRef>,
    /// Bytes of read-only data an SSE instruction reads through a rip-relative operand.
    pub constant: Option<Vec<u8>>,
}

impl Insn {
    /// The instruction's mnemonic.
    pub fn mnemonic(&self) -> Mnemonic {
        self.instruction.mnemonic()
    }

    /// How the instruction transfers control.
    pub fn flow(&self) -> FlowControl {
        self.instruction.flow_control()
    }

    /// Offset just past the instruction.
    pub fn end(&self) -> u32 {
        self.off + self.len
    }

    /// Whether two instructions are the same apart from where they and their targets sit:
    /// equal masked bytes and equal resolved references (internal branch targets excluded).
    pub fn same_as(&self, other: &Insn) -> bool {
        if self.masked != other.masked {
            return false;
        }
        match (&self.reference, &other.reference) {
            (Some(Reference::Internal(_)), Some(Reference::Internal(_))) => true,
            (a, b) => a == b || self.constant.is_some() && self.constant == other.constant,
        }
    }
}

/// Lowercase mnemonic name as disassemblers print it (`movss`, `jbe`, `call`).
pub(super) fn mnemonic_name(mnemonic: Mnemonic) -> String {
    format!("{mnemonic:?}").to_ascii_lowercase()
}

/// Lowercase register name (`rbp`, `r13`, `xmm6`).
pub(super) fn register_name(register: Register) -> String {
    format!("{register:?}").to_ascii_lowercase()
}

/// Resolves the reference fields of one side's instructions.
pub(super) trait References {
    /// What the field at function offset `field` of `instruction` refers to.
    fn resolve(&self, instruction: &Instruction, field: u32) -> Option<Reference>;
    /// `size` bytes of the game's read-only, non-code data at `address`, if it is such data.
    fn read_only(&self, address: u64, size: usize) -> Option<Vec<u8>>;
}

/// The game's side: targets are absolute in the decoded instruction.
pub(super) struct OrigReferences<'a> {
    pub image: &'a OrigImage,
    pub start: u64,
    pub size: u64,
}

/// `size` bytes of read-only non-code data of the game at `address`.
fn image_read_only(image: &OrigImage, address: u64, size: usize) -> Option<Vec<u8>> {
    let section = image.section_of(address)?;
    if section.writable || section.executable {
        return None;
    }
    Some(image.read(address, size))
}

impl References for OrigReferences<'_> {
    fn resolve(&self, instruction: &Instruction, _field: u32) -> Option<Reference> {
        let target = if is_near_branch(instruction) {
            instruction.near_branch_target()
        } else if instruction.is_ip_rel_memory_operand() {
            instruction.ip_rel_memory_address()
        } else {
            return None;
        };
        if target >= self.start && target < self.start + self.size {
            return Some(Reference::Internal((target - self.start) as u32));
        }
        Some(Reference::Address(target))
    }

    fn read_only(&self, address: u64, size: usize) -> Option<Vec<u8>> {
        image_read_only(self.image, address, size)
    }
}

/// The compiled object's side: references come from the relocation at the field.
pub(super) struct RecompReferences<'a> {
    pub image: &'a OrigImage,
    /// Function-relative relocation offset → (symbol name, literal bytes when a literal).
    pub relocs: BTreeMap<u32, (String, Option<Vec<u8>>)>,
    pub size: u32,
}

impl<'a> RecompReferences<'a> {
    /// Collects the relocations inside function `symbol` of `section`.
    pub(super) fn new(
        image: &'a OrigImage,
        obj: &ObjectFile,
        symbol: usize,
        section: usize,
    ) -> Self {
        let base = obj.symbols[symbol].as_ref().map_or(0, |s| s.value);
        let size = obj.code_of(symbol, section).len() as u32;
        let mut relocs = BTreeMap::new();
        for reloc in &obj.sections[section].relocs {
            let Some(at) = reloc.offset.checked_sub(base) else {
                continue;
            };
            if at >= size {
                continue;
            }
            let name = obj
                .symbols
                .get(reloc.symbol as usize)
                .and_then(Option::as_ref)
                .map_or_else(String::new, |s| s.name.clone());
            let literal = byte_compare::literal(obj, reloc.symbol as usize).map(<[u8]>::to_vec);
            relocs.insert(at, (name, literal));
        }
        Self {
            image,
            relocs,
            size,
        }
    }
}

impl References for RecompReferences<'_> {
    fn resolve(&self, instruction: &Instruction, field: u32) -> Option<Reference> {
        if let Some((name, literal)) = self.relocs.get(&field) {
            if let Some(bytes) = literal {
                return Some(Reference::Literal(bytes.clone()));
            }
            return Some(match address_of_name(name) {
                Some(address) => Reference::Address(address),
                None => Reference::Name(name.clone()),
            });
        }
        if is_near_branch(instruction) {
            let target = instruction.near_branch_target();
            if target < u64::from(self.size) {
                return Some(Reference::Internal(target as u32));
            }
            return Some(Reference::Name(format!("+{target:#x}")));
        }
        None
    }

    fn read_only(&self, address: u64, size: usize) -> Option<Vec<u8>> {
        image_read_only(self.image, address, size)
    }
}

fn is_near_branch(instruction: &Instruction) -> bool {
    (0..instruction.op_count()).any(|i| {
        matches!(
            instruction.op_kind(i),
            OpKind::NearBranch16 | OpKind::NearBranch32 | OpKind::NearBranch64
        )
    })
}

fn has_xmm_operand(instruction: &Instruction) -> bool {
    (0..instruction.op_count())
        .any(|i| instruction.op_kind(i) == OpKind::Register && instruction.op_register(i).is_xmm())
}

fn has_memory_operand(instruction: &Instruction) -> bool {
    (0..instruction.op_count()).any(|i| instruction.op_kind(i) == OpKind::Memory)
}

fn stack_ref(instruction: &Instruction) -> Option<StackRef> {
    if !has_memory_operand(instruction) || instruction.memory_index() != Register::None {
        return None;
    }
    let base = match instruction.memory_base() {
        Register::RBP => StackBase::Rbp,
        Register::RSP => StackBase::Rsp,
        _ => return None,
    };
    Some(StackRef {
        base,
        disp: instruction.memory_displacement64() as i64,
        address_taken: instruction.mnemonic() == Mnemonic::Lea,
    })
}

fn call_sig(instruction: &Instruction, reference: Option<&Reference>) -> Option<CallSig> {
    match instruction.flow_control() {
        FlowControl::Call | FlowControl::IndirectCall => {}
        _ => return None,
    }
    if let Some(reference) = reference {
        return Some(match reference {
            Reference::Address(address) => CallSig::Address(*address),
            Reference::Name(name) => CallSig::Name(name.clone()),
            Reference::Internal(off) => CallSig::Name(format!("+{off:#x}")),
            Reference::Literal(_) => CallSig::Name("literal".to_string()),
        });
    }
    if has_memory_operand(instruction) {
        return Some(CallSig::Slot(instruction.memory_displacement64() as i64));
    }
    Some(CallSig::Register)
}

/// Decodes `code` (decoded at `ip`: the game address for orig, `0` for the object) linearly.
pub(super) fn decode(code: &[u8], ip: u64, references: &dyn References) -> Vec<Insn> {
    let mut decoder = Decoder::with_ip(64, code, ip, DecoderOptions::NONE);
    let mut out = Vec::new();
    let mut instruction = Instruction::default();
    while decoder.can_decode() {
        decoder.decode_out(&mut instruction);
        let off = (instruction.ip() - ip) as u32;
        let len = instruction.len() as u32;
        let offsets = decoder.get_constant_offsets(&instruction);
        let bytes = &code[off as usize..(off + len) as usize];
        let mut masked = bytes.to_vec();
        let mut field = None;
        if instruction.is_ip_rel_memory_operand() && offsets.has_displacement() {
            let at = offsets.displacement_offset();
            masked[at..at + offsets.displacement_size()].fill(0);
            field = Some(off + at as u32);
        }
        if is_near_branch(&instruction) && offsets.has_immediate() {
            let at = offsets.immediate_offset();
            masked[at..at + offsets.immediate_size()].fill(0);
            field = Some(off + at as u32);
        }
        let reference = field.and_then(|field| references.resolve(&instruction, field));
        let constant = (instruction.is_ip_rel_memory_operand() && has_xmm_operand(&instruction))
            .then(|| {
                let size = instruction.memory_size().size();
                match reference.as_ref()? {
                    Reference::Literal(bytes) if bytes.len() >= size && size > 0 => {
                        Some(bytes[..size].to_vec())
                    }
                    Reference::Address(address) if size > 0 => references.read_only(*address, size),
                    _ => None,
                }
            })
            .flatten();
        out.push(Insn {
            off,
            len,
            masked,
            call: call_sig(&instruction, reference.as_ref()),
            stack: stack_ref(&instruction),
            constant,
            reference,
            instruction,
        });
    }
    out
}
