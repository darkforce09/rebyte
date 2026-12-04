//! Stack frame shape of one side: the prologue (pushed registers, frame pointer, stack
//! allocation, XMM save order) and the distinct stack slots the body uses.

use std::collections::BTreeSet;

use iced_x86::{FlowControl, Instruction, Mnemonic, OpKind, Register};
use serde::Serialize;

use super::decoded::{Insn, StackBase, register_name};

/// Most instructions scanned for the prologue.
const PROLOGUE_WINDOW: usize = 64;

/// One non-volatile XMM register saved in the prologue, and where.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct XmmSave {
    pub register: String,
    pub slot: String,
}

/// The prologue of a function.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Prologue {
    pub pushes: Vec<String>,
    /// `lea rbp,[rax-0xa18]` or `mov rbp,rsp`.
    pub frame_pointer: Option<String>,
    /// The `sub rsp, N` amount.
    pub stack_alloc: Option<u64>,
    pub xmm_saves: Vec<XmmSave>,
}

impl Prologue {
    /// One line: `push rbp rdi | lea rbp,[rax-0xa18] | sub rsp,0xaf8 | xmm14 xmm6 …`.
    pub fn render(&self) -> String {
        let alloc = self
            .stack_alloc
            .map_or_else(|| "-".to_string(), |n| format!("sub rsp,{n:#x}"));
        let saves: Vec<&str> = self.xmm_saves.iter().map(|s| s.register.as_str()).collect();
        format!(
            "push {} | {} | {alloc} | xmm saves {}",
            self.pushes.join(" "),
            self.frame_pointer.as_deref().unwrap_or("no frame pointer"),
            if saves.is_empty() {
                "-".to_string()
            } else {
                saves.join(" ")
            }
        )
    }
}

/// `[base±disp]` text for a memory operand.
pub(super) fn memory_text(instruction: &Instruction) -> String {
    let base = register_name(instruction.memory_base());
    let disp = instruction.memory_displacement64() as i64;
    match disp {
        0 => format!("[{base}]"),
        d if d < 0 => format!("[{base}-{:#x}]", d.unsigned_abs()),
        d => format!("[{base}+{d:#x}]"),
    }
}

fn is_nonvolatile_xmm(register: Register) -> bool {
    register.is_xmm() && register.number() >= 6
}

/// Reads the prologue from the instructions before the first call.
pub(super) fn prologue(insns: &[Insn]) -> Prologue {
    let mut out = Prologue::default();
    for insn in insns.iter().take(PROLOGUE_WINDOW) {
        let i = &insn.instruction;
        if matches!(
            i.flow_control(),
            FlowControl::Call | FlowControl::IndirectCall
        ) {
            break;
        }
        let first_reg =
            (i.op_count() > 0 && i.op0_kind() == OpKind::Register).then(|| i.op0_register());
        match i.mnemonic() {
            Mnemonic::Push if i.op0_kind() == OpKind::Register => {
                out.pushes.push(register_name(i.op0_register()));
            }
            Mnemonic::Sub if first_reg == Some(Register::RSP) && i.op_count() == 2 => {
                if out.stack_alloc.is_none() && i.op1_kind() != OpKind::Register {
                    out.stack_alloc = Some(i.immediate(1));
                }
            }
            Mnemonic::Lea if first_reg == Some(Register::RBP) => {
                out.frame_pointer
                    .get_or_insert_with(|| format!("lea rbp,{}", memory_text(i)));
            }
            Mnemonic::Mov
                if first_reg == Some(Register::RBP)
                    && i.op1_kind() == OpKind::Register
                    && i.op1_register() == Register::RSP =>
            {
                out.frame_pointer
                    .get_or_insert_with(|| "mov rbp,rsp".to_string());
            }
            Mnemonic::Movaps | Mnemonic::Movups | Mnemonic::Movdqa | Mnemonic::Movdqu
                if i.op0_kind() == OpKind::Memory
                    && i.op1_kind() == OpKind::Register
                    && is_nonvolatile_xmm(i.op1_register()) =>
            {
                out.xmm_saves.push(XmmSave {
                    register: register_name(i.op1_register()),
                    slot: memory_text(i),
                });
            }
            _ => {}
        }
    }
    out
}

/// Distinct stack slots of one side.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct StackSlots {
    /// Slots whose address a `lea` takes.
    pub address_taken: BTreeSet<(StackBase, i64)>,
    /// Slots any instruction reads, writes or takes the address of.
    pub accessed: BTreeSet<(StackBase, i64)>,
}

pub(super) fn stack_slots(insns: &[Insn]) -> StackSlots {
    let mut out = StackSlots::default();
    for stack in insns.iter().filter_map(|i| i.stack) {
        out.accessed.insert((stack.base, stack.disp));
        if stack.address_taken {
            out.address_taken.insert((stack.base, stack.disp));
        }
    }
    out
}
