//! What the proofs of one-way jumps say of a stretch of unreached instructions, in the words
//! `rebyte waive inspect` prints and suggests as a waiver's reason.

use std::collections::HashSet;

use super::missed_triage::{MissedCategory, MissedDiagnosis};
use crate::engines::binary::constant_guard::{ConstantGuards, ConstantJump, GuardKind};

/// The one-way jumps of a function, with the instructions that cannot run under each kind of
/// proof: every list holds what the lists before it hold.
pub(super) struct Proofs {
    guards: ConstantGuards,
    cannot_run: HashSet<u64>,
    conforming: HashSet<u64>,
    below_limit: HashSet<u64>,
    kept: HashSet<u64>,
}

fn register_name(jump: &ConstantJump) -> String {
    format!("{:?}", jump.register).to_lowercase()
}

impl Proofs {
    /// Sorts out what cannot run under each kind of proof `guards` holds.
    pub(super) fn of(guards: ConstantGuards) -> Self {
        let set = |list: Vec<u64>| -> HashSet<u64> { list.into_iter().collect() };
        Self {
            cannot_run: set(guards.unreachable()),
            conforming: set(guards.unreachable_for_conforming_callers()),
            below_limit: set(guards.unreachable_below_the_count_limit()),
            kept: set(guards.unreachable_while_calls_keep_to_their_objects()),
            guards,
        }
    }

    /// The diagnosis for the unreached instructions at `addresses`, which follow one another,
    /// when one kind of proof covers all of them: the kind that leaves the least open.
    pub(super) fn diagnose(&self, addresses: &[u64]) -> Option<MissedDiagnosis> {
        let start = *addresses.first()?;
        let count = addresses.len();
        let within = |dead: &HashSet<u64>| addresses.iter().all(|address| dead.contains(address));
        let diagnosis = |category, detail: String, reason: String| MissedDiagnosis {
            start,
            count,
            category,
            detail,
            suggested_reason: Some(reason),
        };
        if within(&self.cannot_run)
            && let Some(jump) = self.guards.guard_of(start, GuardKind::Constant)
        {
            let way = if jump.taken { "always" } else { "never" };
            let register = register_name(&jump);
            let tests = match jump.kind {
                GuardKind::StoredConstant => format!(
                    "it tests a cell at {register} that the instructions above it filled with {:#x}, with nothing between that can write the cell",
                    jump.value
                ),
                GuardKind::KnownSign => format!(
                    "it compares {register}, whose sign the jump above it fixed, with {:#x} of the other sign",
                    jump.value
                ),
                GuardKind::SettledFlags => {
                    "it reads flags that the jumps on the one way to it have already settled"
                        .to_string()
                }
                GuardKind::AboveALimit => "it reads the flags of a float set against zero, which the jumps on the one way to it settle for every pair that is not equal, and the float is not zero: a compare before found it greater in magnitude than a limit that is not negative".to_string(),
                GuardKind::Constant
                | GuardKind::OwnFrame
                | GuardKind::CountAtLimit
                | GuardKind::KeptLocal => format!(
                    "it tests {register}, which holds {:#x} on every path to it",
                    jump.value
                ),
            };
            let reason = format!("the jump at {:#x} is {way} taken: {tests}", jump.address);
            return Some(diagnosis(
                MissedCategory::ConstantGuard,
                format!("{count} insn(s) at {start:#x} cannot run: {reason}"),
                format!("cannot run: {reason}"),
            ));
        }
        if within(&self.conforming)
            && let Some(jump) = self.guards.guard_of(start, GuardKind::OwnFrame)
        {
            let reason = format!(
                "the jump at {:#x} leads here only if a pointer from before this call had locals (one the caller supplied, or one read from memory before the function took an address of its stack) is the address of a local of this call",
                jump.address
            );
            return Some(diagnosis(
                MissedCategory::OwnFrameCompare,
                format!(
                    "{count} insn(s) at {start:#x} cannot run for a conforming caller: {reason}"
                ),
                format!("cannot run while callers keep the calling convention: {reason}"),
            ));
        }
        if within(&self.below_limit)
            && let Some(jump) = self.guards.guard_of(start, GuardKind::CountAtLimit)
        {
            let reason = format!(
                "the jump at {:#x} asks whether the count in {} has room for one more behind a jump that said the array is full, and goes the other way only for a count of 2,147,483,647",
                jump.address,
                register_name(&jump)
            );
            return Some(diagnosis(
                MissedCategory::CountAtLimit,
                format!(
                    "{count} insn(s) at {start:#x} cannot run below the largest count: {reason}"
                ),
                format!("cannot run unless an array holds 2,147,483,647 elements: {reason}"),
            ));
        }
        // A stretch that needs a jump of another kind as well stays for a reader to judge.
        if within(&self.kept)
            && let Some(jump) = self.guards.guard_of(start, GuardKind::KeptLocal)
            && jump.kind == GuardKind::KeptLocal
        {
            let way = if jump.taken { "always" } else { "never" };
            let reason = format!(
                "the jump at {:#x} is {way} taken: it tests a local of this call (addressed off {}) that the function set to {:#x} on every way there; the function never takes that local's address, and each object of its frame below the local whose address it takes goes only to calls that, by our declarations, get or return it by value as an object which ends before the local",
                jump.address,
                register_name(&jump),
                jump.value
            );
            return Some(diagnosis(
                MissedCategory::KeptLocal,
                format!(
                    "{count} insn(s) at {start:#x} cannot run while calls write only into what they are handed: {reason}"
                ),
                format!(
                    "cannot run while called functions write only into the objects they get or return by value, sized as our declarations say: {reason}"
                ),
            ));
        }
        None
    }
}
