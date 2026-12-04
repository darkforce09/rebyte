//! Overrides that make a stand-in call write memory the function reads afterwards: a field of a
//! local object the call received by pointer, or a cell outside the stack.

use std::collections::HashMap;

use crate::engines::binary::signature::{Signature, SlotKind};
use crate::engines::emulator::seeded_values::ARENA;
use crate::engines::emulator::{
    Call, CallOverride, CellWrite, ExecTraceStep, OutField, Overrides, STACK_LOW, STACK_TOP,
    TracedRun,
};

/// Most overrides that make a stand-in call fill a field of a stack object.
const MAX_OUT_FIELD_OVERRIDES: usize = 16;

/// Most overrides that make a stand-in call change a cell outside the stack.
const MAX_CELL_WRITE_OVERRIDES: usize = 24;

/// Most overrides that make a stand-in call fill a field the function had set itself, where
/// the field's object is the nearest one below it.
const MAX_REFILL_OVERRIDES: usize = 16;

/// Most such overrides for objects further below the field.
const MAX_FURTHER_REFILLS: usize = 8;

/// How many objects further below a field are tried besides the nearest.
const MAX_FURTHER_OBJECTS: usize = 2;

/// Largest object on the function's stack a stand-in call is taken to fill.
const MAX_STACK_OBJECT: u64 = 0x1000;

/// A pointer value for a field a stand-in call fills: readable arena memory, so a function
/// that follows the pointer does not fault.
const FILLED_POINTER: u64 = ARENA + 0x0f00_0000;

/// The stack objects a stand-in call received by pointer: the position and value of each real
/// argument that points into the stack. A real argument is a typed 64-bit slot when the
/// callee's signature is known, else a register the function set since the stand-in call before.
fn stack_objects_of(call: &Call) -> impl Iterator<Item = (usize, u64)> + '_ {
    let typed = call.arguments.as_slice();
    (0..4usize)
        .filter(move |&position| {
            if typed.is_empty() {
                call.loose[position].1
            } else {
                typed
                    .get(position)
                    .is_some_and(|slot| slot.kind == SlotKind::Int && slot.bits == 64)
            }
        })
        .map(|position| (position, call.raw_ints[position]))
        .filter(|&(_, object)| (STACK_LOW..STACK_TOP).contains(&object))
}

/// For a read of the function's stack at step `read`: the stand-in call that can have filled
/// the slot, as the call's index, the position of the argument that points at the slot's
/// object, and the offset of the slot in that object.
///
/// The slot's object starts at the nearest address at or below the slot that any earlier call
/// received as an argument, so a neighbouring local that is an object of its own is not taken
/// for a field of the one before it. The call is the latest that received that object. A slot
/// the function wrote itself before step `before` is a variable of its own, which no callee
/// fills, and gives `None`.
pub(super) fn call_that_received(
    traced: &TracedRun,
    read: &ExecTraceStep,
    before: usize,
) -> Option<(usize, u8, u16)> {
    let addr = read.mem_read_addr;
    if !(STACK_LOW..STACK_TOP).contains(&addr) {
        return None;
    }
    let width = u64::from(read.mem_width.clamp(1, 8));
    let written_by_function = traced.exec_steps[..before.min(traced.exec_steps.len())]
        .iter()
        .any(|step| {
            step.mem_write_addr != 0
                && step.mem_write_addr < addr + width
                && addr < step.mem_write_addr + u64::from(step.mem_width.max(1))
        });
    if written_by_function {
        return None;
    }
    receiver_among(traced, addr, 0, read.after_calls as usize)
}

/// Among the stand-in calls number `first` up to but not `end`: the latest that received the
/// object the stack address `addr` lies in, as the call's index, the position of the argument
/// that points at the object, and the offset of `addr` in it. The object starts at the nearest
/// address at or below `addr` that one of those calls received.
pub(super) fn receiver_among(
    traced: &TracedRun,
    addr: u64,
    first: usize,
    end: usize,
) -> Option<(usize, u8, u16)> {
    let end = end.min(traced.run.calls.len());
    let calls = traced.run.calls.get(first..end)?;
    let object = calls
        .iter()
        .flat_map(stack_objects_of)
        .map(|(_, object)| object)
        .filter(|&object| object <= addr && addr - object < MAX_STACK_OBJECT)
        .max()?;
    calls.iter().enumerate().rev().find_map(|(at, call)| {
        stack_objects_of(call)
            .find(|&(_, received)| received == object)
            .map(|(position, _)| (first + at, position as u8, (addr - object) as u16))
    })
}

/// For a read of a stack slot the function never wrote: the stand-in call that can fill it, as
/// [`call_that_received`] finds it. A parameter that is a pointer to a pointer names eight
/// bytes: the slot behind them is a neighbour of the object, not a field of it, and gives
/// `None`.
pub(super) fn field_a_call_fills(
    traced: &TracedRun,
    signatures: &HashMap<u64, Signature>,
    read: &ExecTraceStep,
    before: usize,
) -> Option<(usize, u8, u16)> {
    let (call_idx, position, offset) = call_that_received(traced, read, before)?;
    let width = read.mem_width.clamp(1, 8);
    let cap = traced
        .run
        .calls
        .get(call_idx)
        .and_then(|call| signatures.get(&call.target))
        .and_then(|known| known.stack_write_caps.get(usize::from(position)).copied());
    let outside =
        cap.is_some_and(|cap| cap < 24 && u32::from(offset) + u32::from(width) > u32::from(cap));
    (!outside).then_some((call_idx, position, offset))
}

/// For a read of a local object an earlier stand-in call received by pointer: overrides that
/// make that call write the field, once per target value. A real callee fills such an object
/// (a constructor, a getter with an out object); a memory override cannot, because the object
/// lies on the stack, at another place in the candidate's frame.
pub(super) fn push_out_field_overrides(
    out: &mut Vec<Overrides>,
    base_ov: &Overrides,
    traced: &TracedRun,
    signatures: &HashMap<u64, Signature>,
    read: &ExecTraceStep,
    before: usize,
    target_vals: &[u64],
) {
    let Some((call_idx, position, offset)) = field_a_call_fills(traced, signatures, read, before)
    else {
        return;
    };
    let width = read.mem_width.clamp(1, 8);
    let pointer = (width == 8).then_some(FILLED_POINTER);
    for value in pointer.into_iter().chain(target_vals.iter().copied()) {
        if out.len() >= MAX_OUT_FIELD_OVERRIDES {
            return;
        }
        if (STACK_LOW..STACK_TOP).contains(&value) {
            continue;
        }
        let field = OutField {
            position,
            offset,
            width,
            value,
        };
        let mut ov = base_ov.clone();
        match ov.calls.iter_mut().find(|(i, _)| *i == call_idx) {
            Some((_, call)) if call.out_field.is_none() => call.out_field = Some(field),
            Some(_) => continue,
            None => ov.calls.push((
                call_idx,
                CallOverride {
                    out_field: Some(field),
                    ..CallOverride::default()
                },
            )),
        }
        out.push(ov);
    }
}

/// For a read of memory outside the stack that comes after a stand-in call: overrides that make
/// the last call before the read write the cell, once per target value. A function that tests a
/// field, calls, and tests the field again goes the other way at the second test only when the
/// callee changed the field; an override of the initial memory changes the first test as well.
/// A cell of eight bytes gets a pointer to readable memory first: the function may follow what
/// the callee left there.
pub(super) fn push_cell_write_overrides(
    out: &mut Vec<Overrides>,
    base_ov: &Overrides,
    read: &ExecTraceStep,
    target_vals: &[u64],
) {
    let Some(call_idx) = (read.after_calls as usize).checked_sub(1) else {
        return;
    };
    let width = read.mem_width.clamp(1, 8);
    let pointer = (width == 8).then_some(FILLED_POINTER);
    for value in pointer.into_iter().chain(target_vals.iter().copied()) {
        if out.len() >= MAX_CELL_WRITE_OVERRIDES {
            return;
        }
        if (STACK_LOW..STACK_TOP).contains(&value) {
            continue;
        }
        let cell = CellWrite {
            addr: read.mem_read_addr,
            width,
            value,
        };
        let mut ov = base_ov.clone();
        match ov.calls.iter_mut().find(|(i, _)| *i == call_idx) {
            Some((_, call)) if call.cell_write.is_none() => call.cell_write = Some(cell),
            Some(_) => continue,
            None => ov.calls.push((
                call_idx,
                CallOverride {
                    cell_write: Some(cell),
                    ..CallOverride::default()
                },
            )),
        }
        out.push(ov);
    }
}

/// A request that a stand-in call fill a field of a stack object which the function had set
/// itself before the call. Which object the field belongs to is read off the game's run alone,
/// so the request is run only when our candidate's run bears it out.
pub(super) struct Refill {
    pub(super) overrides: Overrides,
    /// The stand-in call that is to write.
    pub(super) call: usize,
    pub(super) field: OutField,
    /// What the function had stored in the field when the call got the object.
    pub(super) stored: u64,
    /// Whether another object the calls received lies between this one and the field.
    pub(super) further: bool,
}

/// The arguments of a stand-in call through which the callee can write to the stack: position,
/// pointer, and how many bytes a plain fill writes there. With a known signature these are its
/// pointer parameters, the first eight, those passed on the stack too; otherwise the argument
/// registers the function set since the stand-in call before.
fn stack_pointers_of(call: &Call, signature: Option<&Signature>) -> Vec<(usize, u64, u8)> {
    let typed = call.arguments.as_slice();
    let mut found = Vec::new();
    if typed.is_empty() {
        for position in 0..4 {
            if call.loose[position].1 {
                found.push((position, call.raw_ints[position], 24));
            }
        }
    } else {
        for (position, slot) in typed.iter().enumerate().take(8) {
            if slot.kind == SlotKind::Int
                && slot.bits == 64
                && let Some(&pointer) = call.values.as_slice().get(position)
            {
                let cap = signature
                    .and_then(|known| known.stack_write_caps.get(position).copied())
                    .unwrap_or(24);
                found.push((position, pointer, cap));
            }
        }
    }
    found.retain(|&(_, pointer, _)| (STACK_LOW..STACK_TOP).contains(&pointer));
    found
}

/// For a read of a stack slot the function had set itself: requests that a stand-in call which
/// got the slot's object after that store write the slot, once per target value. A function
/// clears a local object and hands it to a callee to fill (a getter with an out object), and
/// the plain fill of a stand-in reaches the object's first bytes only.
///
/// The object starts at an address at or below the slot that one of those calls received, and
/// the call is the latest that received it. The nearest such address comes first; the next
/// ones below it follow, because the nearest may be a member of the object the slot belongs
/// to (a vector inside a larger local, handed to the same call as the local itself). Which of
/// them our candidate bears out, its own run decides.
pub(super) fn push_refill_overrides(
    out: &mut Vec<Refill>,
    base_ov: &Overrides,
    traced: &TracedRun,
    signatures: &HashMap<u64, Signature>,
    read: &ExecTraceStep,
    before: usize,
    target_vals: &[u64],
) {
    let addr = read.mem_read_addr;
    if !(STACK_LOW..STACK_TOP).contains(&addr) {
        return;
    }
    let width = read.mem_width.clamp(1, 8);
    let end = addr + u64::from(width);
    let earlier = &traced.exec_steps[..before.min(traced.exec_steps.len())];
    let limit = earlier
        .iter()
        .rposition(|step| step == read)
        .unwrap_or(earlier.len());
    let Some(store) = earlier[..limit].iter().rev().find(|step| {
        step.mem_write_addr != 0
            && step.mem_write_addr < end
            && addr < step.mem_write_addr + u64::from(step.mem_width.max(1))
    }) else {
        return;
    };
    let calls = &traced.run.calls;
    let last = (read.after_calls as usize).min(calls.len());
    let first = (store.after_calls as usize).min(last);
    // Each object with the latest call that received it and the argument's position.
    let mut receivers: Vec<(u64, usize, usize)> = Vec::new();
    for (at, call) in calls[first..last].iter().enumerate() {
        for (position, object, cap) in stack_pointers_of(call, signatures.get(&call.target)) {
            let reaches = object <= addr && addr - object < MAX_STACK_OBJECT;
            // A pointer to a pointer names eight bytes and no more.
            let inside = cap >= 24 || end.saturating_sub(object) <= u64::from(cap);
            if reaches && inside {
                receivers.retain(|&(known, _, _)| known != object);
                receivers.push((object, first + at, position));
            }
        }
    }
    receivers.sort_by_key(|&(object, _, _)| std::cmp::Reverse(object));
    receivers.truncate(1 + MAX_FURTHER_OBJECTS);
    let pointer = (width == 8).then_some(FILLED_POINTER);
    for (rank, (object, call_idx, position)) in receivers.into_iter().enumerate() {
        let further = rank > 0;
        let limit = if further {
            MAX_FURTHER_REFILLS
        } else {
            MAX_REFILL_OVERRIDES
        };
        for value in pointer.into_iter().chain(target_vals.iter().copied()) {
            if out.iter().filter(|known| known.further == further).count() >= limit {
                break;
            }
            if (STACK_LOW..STACK_TOP).contains(&value) {
                continue;
            }
            let field = OutField {
                position: position as u8,
                offset: (addr - object) as u16,
                width,
                value,
            };
            let mut ov = base_ov.clone();
            match ov.calls.iter_mut().find(|(i, _)| *i == call_idx) {
                Some((_, call)) if call.out_field.is_none() => call.out_field = Some(field),
                Some(_) => continue,
                None => ov.calls.push((
                    call_idx,
                    CallOverride {
                        out_field: Some(field),
                        ..CallOverride::default()
                    },
                )),
            }
            out.push(Refill {
                overrides: ov,
                call: call_idx,
                field,
                stored: store.rhs_val,
                further,
            });
        }
    }
}
