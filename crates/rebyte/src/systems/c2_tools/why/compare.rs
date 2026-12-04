//! Static facts about one function's code, read the same way from the game image and from our
//! object, so the two can be compared: prologue, call targets, constant loads by value, register
//! use, and sign-mask negations.

use std::collections::BTreeMap;

use iced_x86::{Decoder, DecoderOptions, FlowControl, Instruction, Mnemonic, OpKind, Register};
use serde::Serialize;

/// Facts about one function.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct CodeFacts {
    /// Code size in bytes.
    pub bytes: usize,
    /// Registers pushed in the prologue, in order.
    pub pushes: Vec<String>,
    /// XMM registers saved in the prologue.
    pub xmm_saves: Vec<String>,
    /// `sub rsp, F` of the prologue.
    pub frame_size: Option<u64>,
    /// Direct call targets in order (game addresses, or `FUN_…`/symbol names for ours).
    pub calls: Vec<String>,
    /// RIP-relative constant loads per constant (`__real@…`/`__xmm@…` hex key).
    pub constants: BTreeMap<String, usize>,
    /// Instructions referencing each register (64-bit GPR or `xmmN` name).
    pub registers: BTreeMap<String, usize>,
}

/// Hex key of a constant the way MSVC names it: bytes from most to least significant.
pub fn constant_key(bytes: &[u8]) -> String {
    bytes.iter().rev().map(|b| format!("{b:02x}")).collect()
}

/// `xmm7`, `rbx`, … for a register, or `None` for registers the comparison ignores.
pub fn register_name(register: Register) -> Option<String> {
    if register.is_xmm() {
        return Some(format!("xmm{}", register.number()));
    }
    if register.is_gpr() {
        let full = register.full_register();
        if matches!(full, Register::RSP | Register::RIP) {
            return None;
        }
        return Some(format!("{full:?}").to_ascii_lowercase());
    }
    None
}

/// Plain register name of a compiler register name (`fxmm15s` → `xmm15`, `r14d` → `r14`).
pub fn plain_register(compiler: &str) -> String {
    let lower = compiler.to_ascii_lowercase();
    if let Some(at) = lower.find("xmm") {
        let digits: String = lower[at + 3..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        return format!("xmm{digits}");
    }
    let gpr = |name: &str| -> Option<&'static str> {
        Some(match name {
            "rax" | "eax" | "ax" | "al" => "rax",
            "rbx" | "ebx" | "bx" | "bl" => "rbx",
            "rcx" | "ecx" | "cx" | "cl" => "rcx",
            "rdx" | "edx" | "dx" | "dl" => "rdx",
            "rsi" | "esi" | "si" | "sil" => "rsi",
            "rdi" | "edi" | "di" | "dil" => "rdi",
            "rbp" | "ebp" | "bp" | "bpl" => "rbp",
            _ => return None,
        })
    };
    if let Some(name) = gpr(&lower) {
        return name.to_string();
    }
    if let Some(rest) = lower.strip_prefix('r') {
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if !digits.is_empty() {
            return format!("r{digits}");
        }
    }
    lower
}

/// Where a RIP-relative operand or call target points, as the caller resolves it.
pub trait Resolver {
    /// Constant key of the operand of `instruction` at `offset`, when it loads a constant.
    fn constant(&self, instruction: &Instruction, offset: usize) -> Option<String>;
    /// Call target text of the call at `offset`.
    fn call_target(&self, instruction: &Instruction, offset: usize) -> String;
}

fn prologue_xmm_save(instruction: &Instruction) -> Option<String> {
    let stores = matches!(
        instruction.mnemonic(),
        Mnemonic::Movaps | Mnemonic::Movups | Mnemonic::Movdqa | Mnemonic::Movdqu
    );
    (stores
        && instruction.op0_kind() == OpKind::Memory
        && instruction.op_count() > 1
        && instruction.op1_kind() == OpKind::Register
        && instruction.op1_register().is_xmm())
    .then(|| format!("xmm{}", instruction.op1_register().number()))
}

/// Facts of `code` (decoded at offset 0), resolving constants and calls with `resolver`.
pub fn facts(code: &[u8], resolver: &impl Resolver) -> CodeFacts {
    let mut out = CodeFacts {
        bytes: code.len(),
        ..CodeFacts::default()
    };
    let mut decoder = Decoder::with_ip(64, code, 0, DecoderOptions::NONE);
    let mut in_prologue = true;
    for (index, instruction) in decoder.iter().enumerate() {
        let offset = instruction.ip() as usize;
        if in_prologue && index < 48 {
            match instruction.mnemonic() {
                Mnemonic::Push if instruction.op0_kind() == OpKind::Register => {
                    if let Some(name) = register_name(instruction.op0_register()) {
                        out.pushes.push(name);
                    }
                }
                Mnemonic::Sub
                    if instruction.op0_register() == Register::RSP
                        && instruction.op1_kind() != OpKind::Register =>
                {
                    out.frame_size = Some(instruction.immediate(1));
                }
                _ => {
                    if let Some(save) = prologue_xmm_save(&instruction) {
                        out.xmm_saves.push(save);
                    }
                }
            }
            if !matches!(instruction.flow_control(), FlowControl::Next) {
                in_prologue = false;
            }
        }
        if instruction.flow_control() == FlowControl::Call {
            out.calls.push(resolver.call_target(&instruction, offset));
        }
        if instruction.is_ip_rel_memory_operand()
            && let Some(key) = resolver.constant(&instruction, offset)
        {
            *out.constants.entry(key).or_default() += 1;
        }
        let mut seen = Vec::new();
        for op in 0..instruction.op_count() {
            match instruction.op_kind(op) {
                OpKind::Register => seen.push(instruction.op_register(op)),
                OpKind::Memory => {
                    seen.push(instruction.memory_base());
                    seen.push(instruction.memory_index());
                }
                _ => {}
            }
        }
        let mut names: Vec<String> = seen.into_iter().filter_map(register_name).collect();
        names.sort();
        names.dedup();
        for name in names {
            *out.registers.entry(name).or_default() += 1;
        }
    }
    out
}

/// Loads of the sign mask `__xmm@80000000…` (float negations).
pub fn negations(f: &CodeFacts) -> usize {
    f.constants
        .iter()
        .filter(|(key, _)| {
            key.as_str() == "80000000800000008000000080000000" || key.as_str() == "80000000"
        })
        .map(|(_, count)| count)
        .sum()
}
