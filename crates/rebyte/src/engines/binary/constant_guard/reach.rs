//! Which instructions of a function can run once its one-way jumps go their one way.

use iced_x86::FlowControl;

use super::{ConstantGuards, ConstantJump, GuardKind, falls_through};

impl ConstantGuards {
    /// The one way of the jump at `index`, when it is among the proofs `with` allows.
    fn fixed(&self, index: usize, with: Option<GuardKind>) -> Option<&ConstantJump> {
        let jump = self.constant.get(&index)?;
        (jump.kind.rank() <= with?.rank()).then_some(jump)
    }

    /// Per instruction, whether it can run at all. `with` says which one-way jumps count:
    /// none, those proved from the function's bytes alone ([`GuardKind::Constant`]), also
    /// those that rest on the calling convention ([`GuardKind::OwnFrame`]), also those that
    /// hold below the largest count ([`GuardKind::CountAtLimit`]), or also those that hold
    /// while calls write only into what they are handed ([`GuardKind::KeptLocal`]).
    fn reachable(&self, with: Option<GuardKind>) -> Vec<bool> {
        let mut reached = vec![false; self.insns.len()];
        let mut work = vec![0usize];
        while let Some(index) = work.pop() {
            if index >= self.insns.len() || reached[index] {
                continue;
            }
            reached[index] = true;
            let insn = &self.insns[index];
            let fixed = self.fixed(index, with);
            let jumps = matches!(
                insn.flow_control(),
                FlowControl::ConditionalBranch | FlowControl::UnconditionalBranch
            );
            if jumps
                && fixed.is_none_or(|jump| jump.taken)
                && let Some(&target) = self.index_of.get(&insn.near_branch_target())
            {
                work.push(target);
            }
            if falls_through(insn) && fixed.is_none_or(|jump| !jump.taken) {
                work.push(index + 1);
            }
        }
        reached
    }

    fn unreachable_with(&self, with: GuardKind) -> Vec<u64> {
        let any = self.reachable(None);
        let real = self.reachable(Some(with));
        (0..self.insns.len())
            .filter(|&index| any[index] && !real[index])
            .map(|index| self.insns[index].ip())
            .collect()
    }

    /// Addresses of the instructions that the function's jumps lead to, but that cannot run
    /// because a jump that tests a constant never goes their way.
    pub fn unreachable(&self) -> Vec<u64> {
        self.unreachable_with(GuardKind::Constant)
    }

    /// The same, also counting the jumps that compare the address of an own local with a
    /// pointer the caller supplied: what cannot run while callers keep the calling convention.
    pub fn unreachable_for_conforming_callers(&self) -> Vec<u64> {
        self.unreachable_with(GuardKind::OwnFrame)
    }

    /// The same, also counting the jumps of array growth that go the other way only for a
    /// count of 2,147,483,647: what cannot run while no array holds that many elements.
    pub fn unreachable_below_the_count_limit(&self) -> Vec<u64> {
        self.unreachable_with(GuardKind::CountAtLimit)
    }

    /// The same, also counting the jumps that test a local no call was handed: what cannot
    /// run while called functions write only into the objects they are handed, each of the
    /// size our declarations give it.
    pub fn unreachable_while_calls_keep_to_their_objects(&self) -> Vec<u64> {
        self.unreachable_with(GuardKind::KeptLocal)
    }

    /// A one-way jump whose impossible way leads to the instruction at `address`, directly or
    /// through other instructions that cannot run: the one with the lowest address. `with`
    /// says which proofs count, as for the lists above.
    pub fn guard_of(&self, address: u64, with: GuardKind) -> Option<ConstantJump> {
        let wanted = *self.index_of.get(&address)?;
        let real = self.reachable(Some(with));
        self.constant_jumps().into_iter().find(|jump| {
            let Some(&at) = self.index_of.get(&jump.address) else {
                return false;
            };
            if self.fixed(at, Some(with)).is_none() {
                return false;
            }
            let first = if jump.taken {
                Some(at + 1)
            } else {
                self.index_of
                    .get(&self.insns[at].near_branch_target())
                    .copied()
            };
            // Walk the impossible way through instructions that cannot run.
            let mut seen = vec![false; self.insns.len()];
            let mut work: Vec<usize> = first.into_iter().collect();
            while let Some(index) = work.pop() {
                if index >= self.insns.len() || seen[index] || real[index] {
                    continue;
                }
                seen[index] = true;
                if index == wanted {
                    return true;
                }
                let insn = &self.insns[index];
                if matches!(
                    insn.flow_control(),
                    FlowControl::ConditionalBranch | FlowControl::UnconditionalBranch
                ) && let Some(&target) = self.index_of.get(&insn.near_branch_target())
                {
                    work.push(target);
                }
                if falls_through(insn) {
                    work.push(index + 1);
                }
            }
            false
        })
    }
}
