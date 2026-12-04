//! `rebyte c2 il`: the back end's final IL tuples next to the instructions they became.
//!
//! With `/FA`, the encoder calls `LiPrintInstr(FUNC*, Tuple*, long* offset, …)` once per emitted
//! tuple, in emission order, with the tuple's code offset in `*offset`. The probe logs each
//! tuple's opcode name (`Opcode_name[tuple + 0x8]`) and offset; the report lines them up with the
//! disassembly of the traced object at the same offsets. `/FA` is added to the traced compile
//! only, and the object is checked against a stock compile without it.
//!
//! Confirmed on 14.43: tuples form one forward chain linked at `+0x0` across all blocks (label
//! and block-marker pseudo-ops sit between instruction tuples); the opcode index is the u32 at
//! `+0x8`. Not yet confirmed: which `FUNC` field heads that chain before emission, so dumps at
//! earlier passes are not offered.

#[cfg(test)]
mod tests;

use std::fmt::Write as _;

use serde::Serialize;

use crate::Error;
use crate::engines::c2trace::layout::{CURFUNC_SPEC, emission, tables};
use crate::engines::c2trace::log::{Event, EventKind};
use crate::systems::c2_tools::sched::Instruction;
use crate::systems::c2_tools::tracer::Probe;

/// The final-IL probe.
pub fn probe() -> Result<Probe, Error> {
    let specs = format!(
        "rdx,rdx>4:0x8,rdx>4:0x8~{:x}$,r8>4:0,{CURFUNC_SPEC}$",
        tables::OPCODE_NAME
    );
    Probe::new("il", &[(emission::LI_PRINT_INSTR, 0, &specs)])
}

/// One emitted tuple.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Tuple {
    /// Code offset in the function.
    pub offset: u32,
    /// Opcode index.
    pub opcode: u32,
    /// Opcode name from the compiler's own table.
    pub name: String,
}

/// Emitted tuples of one function.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct FunctionIl {
    /// Decorated function name.
    pub function: String,
    /// Tuples in emission order.
    pub tuples: Vec<Tuple>,
}

/// Decodes the probe's events, grouped by function.
pub fn parse(events: &[Event]) -> Vec<FunctionIl> {
    let mut out: Vec<FunctionIl> = Vec::new();
    for event in events.iter().filter(|e| e.kind == EventKind::Entry) {
        let function = event.value(4).as_str().unwrap_or("?").to_string();
        if out.last().is_none_or(|f| f.function != function) {
            out.push(FunctionIl {
                function,
                tuples: Vec::new(),
            });
        }
        if let Some(current) = out.last_mut() {
            current.tuples.push(Tuple {
                offset: event.value(3).as_u64().unwrap_or(0) as u32,
                opcode: event.value(1).as_u64().unwrap_or(0) as u32,
                name: event.value(2).as_str().unwrap_or("?").to_string(),
            });
        }
    }
    out
}

/// Whether the compiler's opcode name and the disassembled mnemonic name the same instruction
/// (`_jcc` stands for every conditional jump).
pub fn same_instruction(opcode: &str, mnemonic: &str) -> bool {
    let opcode = opcode.to_ascii_lowercase();
    if opcode == "_jcc" {
        return mnemonic.starts_with('j') && mnemonic != "jmp";
    }
    opcode == mnemonic
}

/// The report for one function: each tuple with the instruction at its offset, then a count of
/// matching mnemonics.
pub fn render_function(il: &FunctionIl, code: &[Instruction]) -> String {
    let mut out = format!(
        "\n=== Final IL of {} ({} tuples) ===\n",
        il.function,
        il.tuples.len()
    );
    let mut matched = 0;
    for tuple in &il.tuples {
        let instruction = code.iter().find(|i| i.offset == tuple.offset);
        let ok = instruction.is_some_and(|i| same_instruction(&tuple.name, &i.mnemonic));
        if ok {
            matched += 1;
        }
        let _ = writeln!(
            out,
            "  {:5x}  {:<10} op={:#05x}  {} {}",
            tuple.offset,
            tuple.name,
            tuple.opcode,
            if ok { "=" } else { "≠" },
            instruction.map_or("(no instruction at this offset)", |i| i.text.as_str())
        );
    }
    let _ = writeln!(
        out,
        "  {matched}/{} tuples match the emitted instruction at their offset",
        il.tuples.len()
    );
    out
}
