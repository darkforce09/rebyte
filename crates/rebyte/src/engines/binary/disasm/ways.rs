//! From which instructions of a function a given instruction can be reached.
//!
//! The coverage search asks this of a run that no longer comes to a jump it came to before: the
//! last instruction it ran from which the jump could still be reached is where it left the ways
//! to it.

use std::collections::{HashMap, HashSet};

use iced_x86::{Decoder, DecoderOptions, FlowControl};

/// The instructions of one function and where control can come to each of them from.
pub struct Ways {
    /// Address of each instruction, in the order of the code.
    addresses: Vec<u64>,
    index_of: HashMap<u64, usize>,
    /// Per instruction, the instructions control can come from.
    comes_from: Vec<Vec<usize>>,
}

impl Ways {
    /// Decodes the function at `address`. `None` when its bytes do not decode as instructions
    /// from end to end.
    ///
    /// The table of an indirect jump is not read: such a jump is taken to lead to every
    /// instruction that nothing else leads to, which are the cases of its `switch` and can
    /// include code that never runs. A call is taken to return.
    pub fn of(bytes: &[u8], address: u64) -> Option<Self> {
        let mut decoder = Decoder::with_ip(64, bytes, address, DecoderOptions::NONE);
        let mut insns = Vec::new();
        while decoder.can_decode() {
            let insn = decoder.decode();
            if insn.is_invalid() {
                return None;
            }
            insns.push(insn);
        }
        let addresses: Vec<u64> = insns.iter().map(|insn| insn.ip()).collect();
        let index_of: HashMap<u64, usize> = addresses
            .iter()
            .enumerate()
            .map(|(index, ip)| (*ip, index))
            .collect();
        let mut comes_from = vec![Vec::new(); insns.len()];
        let mut indirect = Vec::new();
        for (index, insn) in insns.iter().enumerate() {
            let flow = insn.flow_control();
            let jumps = matches!(
                flow,
                FlowControl::ConditionalBranch | FlowControl::UnconditionalBranch
            );
            if jumps && let Some(&target) = index_of.get(&insn.near_branch_target()) {
                comes_from[target].push(index);
            }
            if flow == FlowControl::IndirectBranch {
                indirect.push(index);
            }
            let falls = matches!(
                flow,
                FlowControl::Next
                    | FlowControl::ConditionalBranch
                    | FlowControl::Call
                    | FlowControl::IndirectCall
            );
            if falls && index + 1 < insns.len() {
                comes_from[index + 1].push(index);
            }
        }
        if !indirect.is_empty() {
            for sources in comes_from.iter_mut().skip(1) {
                if sources.is_empty() {
                    sources.extend(&indirect);
                }
            }
        }
        Some(Self {
            addresses,
            index_of,
            comes_from,
        })
    }

    /// The addresses of the instructions from which the instruction at `target` can be reached,
    /// `target` among them. Empty when no instruction starts at `target`.
    pub fn to(&self, target: u64) -> HashSet<u64> {
        let mut found = HashSet::new();
        let Some(&start) = self.index_of.get(&target) else {
            return found;
        };
        let mut open = vec![start];
        found.insert(target);
        while let Some(index) = open.pop() {
            for &source in &self.comes_from[index] {
                if found.insert(self.addresses[source]) {
                    open.push(source);
                }
            }
        }
        found
    }
}
