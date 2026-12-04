//! The inputs of a run that a compare depends on, and how a number is put into one.

use super::call_writes::field_a_call_fills;
use super::search::{GuidedRunner, encode_int_le};
use crate::engines::binary::signature::SlotKind;
use crate::engines::emulator::{
    CallOverride, OutField, Overrides, STACK_LOW, STACK_TOP, SliceTarget, TracedRun,
    backward_slice_steps, is_overridable_mem,
};

/// How far back from the compare its inputs are looked for, in defining instructions.
const SLICE_STEPS: usize = 64;

/// One input of a run that a compare depends on.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Input {
    /// A memory cell outside the stack.
    Cell { addr: u64, width: usize },
    /// A stand-in call's answer.
    CallResult { call: usize },
    /// An entry argument in a register.
    Argument { slot: usize },
    /// A field of a stack object that a stand-in call fills.
    Field {
        call: usize,
        position: u8,
        offset: u16,
        width: u8,
    },
}

/// How a number becomes the bits of an input.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Reading {
    Float,
    Integer,
}

impl Input {
    /// `base` with this input set to the number `value`, or `None` when `base` already sets
    /// the input or the value cannot stand there.
    pub(super) fn set(self, base: &Overrides, value: f64, reading: Reading) -> Option<Overrides> {
        let mut ov = base.clone();
        let width = match self {
            Input::Cell { width, .. } => width,
            Input::Field { width, .. } => usize::from(width),
            _ => 8,
        };
        let bits = match (reading, width) {
            (Reading::Float, 4) => u64::from((value as f32).to_bits()),
            (Reading::Float, 8) => match self {
                // A float answer or argument travels in the low half of its register.
                Input::Cell { .. } | Input::Field { .. } => value.to_bits(),
                _ => u64::from((value as f32).to_bits()),
            },
            (Reading::Float, _) => return None,
            (Reading::Integer, _) => {
                if !value.is_finite() || value.abs() >= 9.0e18 {
                    return None;
                }
                let whole = value.round() as i64 as u64;
                if (STACK_LOW..STACK_TOP).contains(&whole) {
                    return None;
                }
                whole
            }
        };
        match self {
            Input::Cell { addr, width } => {
                if base.mem.iter().any(|(a, _)| *a == addr) {
                    return None;
                }
                ov.mem.push((addr, encode_int_le(bits, width)));
            }
            Input::CallResult { call } => {
                if base.calls.iter().any(|(i, _)| *i == call) {
                    return None;
                }
                let answer = match reading {
                    Reading::Float => CallOverride {
                        xmm0: Some(bits),
                        ..CallOverride::default()
                    },
                    Reading::Integer => CallOverride {
                        rax: Some(bits),
                        ..CallOverride::default()
                    },
                };
                ov.calls.push((call, answer));
            }
            Input::Argument { slot } => {
                if base.args.iter().any(|(i, _)| *i == slot) {
                    return None;
                }
                ov.args.push((slot, bits));
            }
            Input::Field {
                call,
                position,
                offset,
                width,
            } => {
                let field = OutField {
                    position,
                    offset,
                    width,
                    value: bits,
                };
                match ov.calls.iter_mut().find(|(i, _)| *i == call) {
                    Some((_, answer)) if answer.out_field.is_none() => {
                        answer.out_field = Some(field);
                    }
                    Some(_) => return None,
                    None => ov.calls.push((
                        call,
                        CallOverride {
                            out_field: Some(field),
                            ..CallOverride::default()
                        },
                    )),
                }
            }
        }
        Some(ov)
    }
}

/// The inputs the compare at step `cmp` of `traced` depends on, the nearest first, each with
/// whether the function takes it for a float: a cell or field loaded into a float register, a
/// call's float result, a float argument. `most` of them at most.
pub(super) fn inputs_of(
    runner: &GuidedRunner<'_, '_>,
    traced: &TracedRun,
    cmp: usize,
    most: usize,
) -> Vec<(Input, bool)> {
    let steps = &traced.exec_steps;
    let slice = backward_slice_steps(steps, SliceTarget::StepIndex(cmp), SLICE_STEPS);
    let mut found: Vec<(Input, bool)> = Vec::new();
    let mut add = |input: Input, float: bool| {
        if !found.iter().any(|(known, _)| *known == input) {
            found.push((input, float));
        }
    };
    let mut entry_regs = 0u32;
    let mut written_before = 0u32;
    for step in &slice {
        entry_regs |= step.reads_regs & !written_before;
        written_before |= step.writes_regs;
    }
    for origin in slice.iter().rev() {
        let width = usize::from(origin.mem_width.clamp(1, 8));
        let float = ((origin.reads_regs | origin.writes_regs) >> 16) != 0;
        if origin.mem_read_addr == 0 {
            // No memory read.
        } else if (STACK_LOW..STACK_TOP).contains(&origin.mem_read_addr) {
            let filled = field_a_call_fills(traced, runner.ctx.signatures, origin, cmp);
            if let Some((call, position, offset)) = filled {
                let field = Input::Field {
                    call,
                    position,
                    offset,
                    width: width as u8,
                };
                add(field, float);
            }
        } else if is_overridable_mem(runner.orig, origin.mem_read_addr, width) {
            let cell = Input::Cell {
                addr: origin.mem_read_addr,
                width,
            };
            add(cell, float);
        }
        let call = origin.after_calls as usize;
        if origin.op_kind == 3 && call < traced.run.calls.len() {
            let float = traced
                .call_returns
                .get(call)
                .is_some_and(|answer| answer.kind == SlotKind::Float);
            add(Input::CallResult { call }, float);
        }
    }
    // Registers the slice reads before anything in it writes them hold entry arguments, when
    // the slice starts before the first call.
    if slice.first().is_some_and(|root| root.after_calls == 0) {
        for (slot, register_bit) in [(0usize, 1u32), (1, 2), (2, 8), (3, 9)] {
            let as_float = 1u32 << (16 + slot);
            if (entry_regs & ((1u32 << register_bit) | as_float)) != 0 {
                add(Input::Argument { slot }, (entry_regs & as_float) != 0);
            }
        }
    }
    found.truncate(most);
    found
}
