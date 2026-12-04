//! Frame-pointer placement read from a compiled prologue: `rbp - rsp` once the prologue is done.
//!
//! Walks the prologue tracking `rsp` relative to its value at entry through `push`, `sub rsp`
//! (immediate, or a register loaded with an immediate for `__chkstk`), `mov reg, rsp` and
//! `lea rbp, [reg + disp]`, stopping at the first branch or return.

use std::collections::HashMap;

use iced_x86::{Decoder, DecoderOptions, FlowControl, Mnemonic, OpKind, Register};

fn immediate_operand(kind: OpKind) -> bool {
    matches!(
        kind,
        OpKind::Immediate8
            | OpKind::Immediate16
            | OpKind::Immediate32
            | OpKind::Immediate64
            | OpKind::Immediate8to32
            | OpKind::Immediate8to64
            | OpKind::Immediate32to64
    )
}

/// `rbp - rsp` after the prologue of `code`, or `None` when the function sets no frame pointer.
pub fn frame_pointer_offset(code: &[u8]) -> Option<i64> {
    let mut decoder = Decoder::with_ip(64, code, 0, DecoderOptions::NONE);
    let mut rsp: i64 = 0;
    let mut copies: HashMap<Register, i64> = HashMap::new();
    let mut constants: HashMap<Register, i64> = HashMap::new();
    let mut rbp: Option<i64> = None;
    for instruction in decoder.iter().take(48) {
        if matches!(
            instruction.flow_control(),
            FlowControl::Return
                | FlowControl::ConditionalBranch
                | FlowControl::UnconditionalBranch
                | FlowControl::IndirectBranch
        ) {
            break;
        }
        let op0 = instruction.op0_register().full_register();
        let op1_is_rsp = instruction.op_count() > 1
            && instruction.op1_kind() == OpKind::Register
            && instruction.op1_register() == Register::RSP;
        match instruction.mnemonic() {
            Mnemonic::Push => rsp -= 8,
            Mnemonic::Pop => rsp += 8,
            Mnemonic::Sub | Mnemonic::Add if op0 == Register::RSP => {
                let amount = if immediate_operand(instruction.op1_kind()) {
                    Some(instruction.immediate(1) as i64)
                } else if instruction.op1_kind() == OpKind::Register {
                    constants
                        .get(&instruction.op1_register().full_register())
                        .copied()
                } else {
                    None
                };
                if let Some(amount) = amount {
                    rsp += if instruction.mnemonic() == Mnemonic::Sub {
                        -amount
                    } else {
                        amount
                    };
                }
            }
            Mnemonic::Mov if op1_is_rsp => {
                if op0 == Register::RBP {
                    rbp = Some(rsp);
                } else {
                    copies.insert(op0, rsp);
                }
            }
            Mnemonic::Mov if immediate_operand(instruction.op1_kind()) => {
                constants.insert(op0, instruction.immediate(1) as i64);
            }
            Mnemonic::Lea if op0 == Register::RBP => {
                let base = match instruction.memory_base() {
                    Register::RSP => Some(rsp),
                    other => copies.get(&other).copied(),
                };
                rbp = base.map(|b| b + instruction.memory_displacement64() as i64);
            }
            _ => {}
        }
    }
    rbp.map(|value| value - rsp)
}
