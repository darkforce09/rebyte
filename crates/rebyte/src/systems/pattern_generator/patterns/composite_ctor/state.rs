//! Symbolic register values, constructor step records, and scan state for composite constructors.

use std::collections::HashMap;

use crate::systems::pattern_generator::decoded_insn::{
    REG_DL, REG_DX, REG_EDX, REG_R8, REG_R8B, REG_R8D, REG_R8W, REG_R9, REG_R9B, REG_R9D, REG_R9W,
    REG_RCX, REG_RDX, REG_XMM1, REG_XMM2, REG_XMM3, RegId,
};
use crate::systems::pattern_generator::patterns::registers::reg_family;

#[derive(Clone, Copy, Debug)]
pub(super) enum CVal {
    Zero,
    Imm(u64),
    RipAddr(u64),
    RipLoad { va: u64, size: u8 },
    ThisPlus(u64),
    ArgInt { slot: usize, size: u8 },
    ArgFloat { slot: usize, size: u8 },
    ArgDeref { slot: usize, offset: u64 },
    RefCopy { idx: usize },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SlotKind {
    Int(u8),
    Float(u8),
}

#[derive(Clone, Copy, Debug)]
pub(super) enum RefSrc {
    GlobalPtr(u64),
    ArgPtrDeref { slot: usize, offset: u64 },
}

#[derive(Clone, Debug)]
pub(super) enum CtorStep {
    Write {
        offset: u64,
        size: u8,
        val: CVal,
    },
    InterlockedZero {
        offset: u64,
    },
    RefIncCopy {
        idx: usize,
        src: RefSrc,
        ref_off: i64,
    },
    Call {
        target: u64,
        this_off: u64,
        extra_args: Vec<(usize, CVal)>,
    },
}

pub(super) struct CtorScanState {
    pub(super) regs: HashMap<RegId, CVal>,
    pub(super) call_arg_written: [bool; 5],
    pub(super) used_slots: [Option<SlotKind>; 5],
    pub(super) steps: Vec<CtorStep>,
    pub(super) call_count: usize,
    pub(super) write_count: usize,
    pub(super) ref_copy_count: usize,
    pub(super) returns_this: bool,
}

pub(super) fn record_slot_in(
    used: &mut [Option<SlotKind>; 5],
    slot: usize,
    kind: SlotKind,
) -> bool {
    match used[slot] {
        None => {
            used[slot] = Some(kind);
            true
        }
        Some(existing) if existing == kind => true,
        Some(SlotKind::Int(a)) => match kind {
            SlotKind::Int(b) => {
                used[slot] = Some(SlotKind::Int(a.max(b)));
                true
            }
            _ => false,
        },
        _ => false,
    }
}

impl CtorScanState {
    pub(super) fn new() -> Self {
        let mut state = Self {
            regs: HashMap::new(),
            call_arg_written: [false; 5],
            used_slots: [None; 5],
            steps: Vec::new(),
            call_count: 0,
            write_count: 0,
            ref_copy_count: 0,
            returns_this: false,
        };
        state.set_reg_family(REG_RCX, CVal::ThisPlus(0));
        for (r, slot, sz) in [
            (REG_RDX, 2usize, 8u8),
            (REG_EDX, 2, 4),
            (REG_DX, 2, 2),
            (REG_DL, 2, 1),
            (REG_R8, 3, 8),
            (REG_R8D, 3, 4),
            (REG_R8W, 3, 2),
            (REG_R8B, 3, 1),
            (REG_R9, 4, 8),
            (REG_R9D, 4, 4),
            (REG_R9W, 4, 2),
            (REG_R9B, 4, 1),
        ] {
            state.regs.insert(r, CVal::ArgInt { slot, size: sz });
        }
        for (r, slot) in [(REG_XMM1, 2usize), (REG_XMM2, 3), (REG_XMM3, 4)] {
            state.regs.insert(r, CVal::ArgFloat { slot, size: 4 });
        }
        state
    }

    pub(super) fn set_reg_family(&mut self, r: RegId, val: CVal) {
        if let Some(fam) = reg_family(r) {
            for &sub in fam {
                self.regs.insert(sub, val);
            }
        } else {
            self.regs.insert(r, val);
        }
    }

    pub(super) fn remove_reg_family(&mut self, r: RegId) {
        if let Some(fam) = reg_family(r) {
            for &sub in fam {
                self.regs.remove(&sub);
            }
        } else {
            self.regs.remove(&r);
        }
    }

    pub(super) fn arg_slot_of_dst(r: RegId) -> Option<usize> {
        match r {
            REG_RDX | REG_EDX | REG_DX | REG_DL | REG_XMM1 => Some(2),
            REG_R8 | REG_R8D | REG_R8W | REG_R8B | REG_XMM2 => Some(3),
            REG_R9 | REG_R9D | REG_R9W | REG_R9B | REG_XMM3 => Some(4),
            _ => None,
        }
    }

    pub(super) fn record_slot(&mut self, slot: usize, kind: SlotKind) -> bool {
        record_slot_in(&mut self.used_slots, slot, kind)
    }
}
