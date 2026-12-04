//! The check that lets a guessed fill of a stack object run: our candidate's own run must show
//! the same object and the same field.
//!
//! A slot the function never wrote, yet reads, belongs to an object some callee filled. A slot
//! the function cleared first may be a field of the object a later call received, or a local of
//! its own that only lies above that object. The game's run cannot tell the two apart; a write
//! to a neighbouring local would land on some other variable in our candidate's frame and set
//! the two runs apart for no fault of the candidate. So such a fill runs only when our
//! candidate hands the same call a stack object at the same position, had stored the same
//! value at the same offset in it, and reads that offset after the call. An argument our side
//! knows as a pointer to a pointer names eight bytes, and has no field further in.
//!
//! Even so the fill stays a guess, and a run that differs under one is dropped, not reported:
//! the game may hold dead code that reacts to a write no callee makes, where our candidate,
//! compiled from a source that says so, holds none.

use std::collections::HashMap;

use super::call_writes::Refill;
use super::search::GuidedRunner;
use crate::engines::binary::signature::Signature;
use crate::engines::emulator::{
    Emulator, Overrides, STACK_LOW, STACK_TOP, TRACE_STEP_LIMIT, TracedRun,
};

/// Room for executed instructions in the trace of our candidate's run.
const OUR_TRACE_STEPS: usize = 8 * TRACE_STEP_LIMIT;

/// Whether our candidate's run `ours` bears `refill` out.
fn borne_out(ours: &TracedRun, signatures: &HashMap<u64, Signature>, refill: &Refill) -> bool {
    let Some(call) = ours.run.calls.get(refill.call) else {
        return false;
    };
    let position = usize::from(refill.field.position);
    // How many bytes a plain fill writes through this argument: fewer than 24 name a small
    // object, which ends there.
    let cap = if call.site_known {
        call.site_stack_write_caps.get(position).copied()
    } else {
        signatures
            .get(&call.target)
            .and_then(|known| known.stack_write_caps.get(position).copied())
    };
    let reach = u32::from(refill.field.offset) + u32::from(refill.field.width.clamp(1, 8));
    if cap.is_some_and(|cap| cap < 24 && reach > u32::from(cap)) {
        return false;
    }
    let pointer = if position < 4 {
        Some(call.raw_ints[position])
    } else {
        call.values.as_slice().get(position).copied()
    };
    let Some(object) = pointer.filter(|pointer| (STACK_LOW..STACK_TOP).contains(pointer)) else {
        return false;
    };
    let addr = object + u64::from(refill.field.offset);
    let end = addr + u64::from(refill.field.width.clamp(1, 8));
    let covers = |at: u64, width: u8| at != 0 && at < end && addr < at + u64::from(width.max(1));
    let stored = ours
        .exec_steps
        .iter()
        .rev()
        .find(|step| {
            (step.after_calls as usize) <= refill.call
                && covers(step.mem_write_addr, step.mem_width)
        })
        .is_some_and(|step| step.rhs_val == refill.stored);
    stored
        && ours.exec_steps.iter().any(|step| {
            (step.after_calls as usize) > refill.call && covers(step.mem_read_addr, step.mem_width)
        })
}

/// The overrides of `refills`, made from the run of `seed` with `base_ov`, that our candidate's
/// run of the same inputs bears out. Their fills are noted as guesses, so that a run which
/// carries one is dropped when it differs.
pub(super) fn confirmed_refills(
    runner: &mut GuidedRunner<'_, '_>,
    emulator: &mut Emulator,
    seed: u64,
    base_ov: &Overrides,
    refills: Vec<Refill>,
) -> Vec<Overrides> {
    if refills.is_empty() {
        return Vec::new();
    }
    let ours = runner.trace_ours_steps(emulator, seed, base_ov, OUR_TRACE_STEPS);
    let signatures = runner.ctx.signatures;
    let kept: Vec<Refill> = refills
        .into_iter()
        .filter(|refill| borne_out(&ours, signatures, refill))
        .collect();
    runner
        .guessed
        .extend(kept.iter().map(|refill| (refill.call, refill.field)));
    kept.into_iter().map(|refill| refill.overrides).collect()
}
