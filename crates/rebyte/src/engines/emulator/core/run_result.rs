//! Emulation run inputs (`RunSpec`) and outputs (`Run`, `TracedRun`, `Call`, `Status`).

use std::collections::{HashMap, HashSet};
use std::ops::Deref;
use std::sync::Arc;

use super::fast_hash::WriteMap;
use super::overrides::{IndirectHint, Overrides};
use crate::engines::binary::call_sites::CallSites;
use crate::engines::binary::signature::{Signature, Slot, SlotKind};

/// Small-buffer-optimized vector storing up to `N` elements inline with zero heap allocation
/// (`#![forbid(unsafe_code)]`), spilling to a heap `Vec<T>` only for rare wider signatures.
#[derive(Debug, Clone)]
pub struct InlineVec<T: Copy, const N: usize> {
    inline: [T; N],
    len: u8,
    #[allow(clippy::box_collection)] // keeps hot inline path 16 bytes smaller
    overflow: Option<Box<Vec<T>>>,
}

impl<T: Copy + Default, const N: usize> Default for InlineVec<T, N> {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Copy + Default, const N: usize> InlineVec<T, N> {
    /// Creates an empty [`InlineVec`] with zero heap allocation.
    #[inline]
    pub fn new() -> Self {
        Self {
            inline: [T::default(); N],
            len: 0,
            overflow: None,
        }
    }

    /// Reserves capacity when `additional > N`.
    #[inline]
    pub fn reserve(&mut self, additional: usize) {
        if let Some(vec) = self.overflow.as_mut() {
            vec.reserve(additional);
        } else if (self.len as usize).saturating_add(additional) > N {
            let mut vec = Vec::with_capacity((self.len as usize).saturating_add(additional));
            vec.extend_from_slice(&self.inline[..self.len as usize]);
            self.overflow = Some(Box::new(vec));
            self.len = u8::MAX;
        }
    }

    /// Appends one element, spilling to the heap only once length exceeds `N`.
    #[inline]
    pub fn push(&mut self, value: T) {
        if let Some(vec) = self.overflow.as_mut() {
            vec.push(value);
            return;
        }
        let len = self.len as usize;
        if len < N {
            self.inline[len] = value;
            self.len = (len + 1) as u8;
        } else {
            let mut vec = Vec::with_capacity(N * 2);
            vec.extend_from_slice(&self.inline);
            vec.push(value);
            self.overflow = Some(Box::new(vec));
            self.len = u8::MAX;
        }
    }

    /// Returns a contiguous slice of all stored elements.
    #[inline]
    pub fn as_slice(&self) -> &[T] {
        if let Some(vec) = self.overflow.as_deref() {
            vec.as_slice()
        } else {
            &self.inline[..self.len as usize]
        }
    }
}

impl<T: Copy + Default, const N: usize> Deref for InlineVec<T, N> {
    type Target = [T];

    #[inline]
    fn deref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T: Copy + Default + PartialEq, const N: usize> PartialEq for InlineVec<T, N> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Copy + Default + Eq, const N: usize> Eq for InlineVec<T, N> {}

impl<T: Copy + Default + serde::Serialize, const N: usize> serde::Serialize for InlineVec<T, N> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.as_slice().serialize(serializer)
    }
}

/// Inline direct-call slot storage (covers 99.5%+ of Win64 callees with zero heap allocation).
pub type CallSlots = InlineVec<Slot, 6>;
/// Inline direct-call value storage (covers 99.5%+ of Win64 callees with zero heap allocation).
pub type CallValues = InlineVec<u64, 6>;

/// One recorded call out of the function: its target, and either typed arguments (the callee's
/// signature is known) or the four integer registers with whether the stand-in call had set them, plus
/// full Win64 ABI argument snapshots and compiler call-site signatures for indirect calls (M6).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Call {
    pub target: u64,
    pub arguments: CallSlots,
    pub values: CallValues,
    pub loose: [(u64, bool); 4],
    /// Whether an indirect call-site signature was recovered from CodeView `S_CALLSITEINFO`.
    /// Distinguishes a known 0-argument indirect call (`site_known = true`, empty `site_arguments`)
    /// from an unknown call site (`site_known = false`, which falls back to `loose[0]`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub site_known: bool,
    /// Indirect call-site parameter slots recovered from our COFF's CodeView `S_CALLSITEINFO`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub site_arguments: Vec<Slot>,
    /// Per-slot stack stub write caps aligned with [`Self::site_arguments`] (8 for `T**`/`T*&`,
    /// the size of a small object the slot's type names, else 24).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub site_stack_write_caps: Vec<u8>,
    /// Masked argument values on our side corresponding 1-to-1 with [`Self::site_arguments`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub site_values: Vec<u64>,
    /// Raw integer argument registers (`rcx`, `rdx`, `r8`, `r9`) at call entry.
    pub raw_ints: [u64; 4],
    /// Raw low-64-bit float argument registers (`xmm0`..`xmm3`) at call entry.
    pub raw_xmms: [u64; 4],
    /// Raw stack argument slots (`[rsp + 0x28]`, `[rsp + 0x30]`, ...) for indirect calls with >4 args.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub raw_stack: Vec<u64>,
}

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Status {
    Ok,
    Hang,
    Fault,
}

impl std::fmt::Display for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ok => write!(f, "ok"),
            Self::Hang => write!(f, "hang"),
            Self::Fault => write!(f, "fault"),
        }
    }
}

/// One run of one version: its end, its calls, the bytes it wrote, the blocks it covered, and
/// what it returned.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Run {
    pub status: Status,
    pub fault: String,
    pub calls: Vec<Call>,
    pub writes: WriteMap,
    pub covered: HashSet<(u64, u32)>,
    pub rax: u64,
    pub xmm0: u64,
}

/// One input argument passed to a function on entry (register or stack slot).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct InputArg {
    pub index: usize,
    pub location: String,
    pub kind: SlotKind,
    pub bits: u32,
    pub value: u64,
}

/// One non-stack write captured in execution order during a traced diagnostic run.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WriteEvent {
    /// Number of stubbed calls already completed when this write occurred.
    pub after_calls: usize,
    pub address: u64,
    pub size: usize,
    pub value: u64,
}

/// One non-stack read captured during a traced diagnostic run (first read of each address/size).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ReadEvent {
    pub address: u64,
    pub size: usize,
    pub value: u64,
}

/// The stubbed return value delivered to one outgoing call during a traced diagnostic run.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CallReturn {
    pub rax: u64,
    pub xmm0: u64,
    pub kind: SlotKind,
    pub bits: u32,
}

/// One executed instruction step captured strictly during a traced diagnostic run (`TRACED == true`).
/// Used for bounded backward dataflow slicing and concolic branch-frontier solving.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExecTraceStep {
    pub va: u64,
    pub len: u8,
    /// Bitmask of registers read (`0..16` = GPR, `16..32` = XMM).
    pub reads_regs: u32,
    /// Bitmask of registers written (`0..16` = GPR, `16..32` = XMM).
    pub writes_regs: u32,
    /// Non-zero effective address if this step read memory.
    pub mem_read_addr: u64,
    /// Non-zero effective address if this step wrote memory.
    pub mem_write_addr: u64,
    /// Memory access width in bytes (`0` if none).
    pub mem_width: u8,
    /// Outgoing call count completed prior to this step.
    pub after_calls: u16,
    /// `0` = normal, `1` = cmp/test/ucomis, `2` = conditional branch, `3` = call, `4` = atomic,
    /// `5` = sub/dec/add/inc, whose flags a branch may test (the compiler's `switch` chains),
    /// `6` = `and`, whose result a branch may test: `lhs_val` is the result sign-extended to 64
    /// bits and `rhs_val` is zero.
    pub op_kind: u8,
    /// Concrete LHS operand value (for compares/branches/writes).
    pub lhs_val: u64,
    /// Concrete RHS operand value (for compares/branches).
    pub rhs_val: u64,
    /// Whether the instruction leaves the condition flags other than it found them. A call
    /// counts: behind it the flags are its callee's.
    pub sets_flags: bool,
}

/// Compact region checkpoint sampled strictly during traced runs (`TRACED == true`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegionCheckpoint {
    /// Virtual address of the basic block or instruction where the checkpoint was recorded.
    pub block_va: u64,
    /// Number of outgoing stand-in calls completed when this checkpoint was sampled.
    pub call_index: u16,
    /// Basic-block execution step count when this checkpoint was sampled.
    pub block_step: u32,
    /// Total non-stack write chunks observed so far in this run.
    pub write_count: u32,
    /// Rolling FNV-1a hash of non-stack writes (`address`, `size`, `value`) up to this point.
    pub write_hash: u64,
    /// Stack pointer (`RSP`) at this checkpoint.
    pub rsp: u64,
    /// Rolling FNV-1a hash of architectural GPRs + `RSP` + `write_hash`.
    pub state_hash: u64,
}

/// Hot backward-branch loop summary extracted on `Status::Hang` during traced runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HangHotLoop {
    /// Virtual address of the backward branch (loop latch) instruction.
    pub latch_va: u64,
    /// Virtual address of the loop header target (`target_va <= latch_va`).
    pub target_va: u64,
    /// Number of back-edge iterations observed before the hang limit fired.
    pub iterations: u32,
    /// Induction/exit GPR index (`0..=15`) observed just before the latch, or `u8::MAX` if unknown.
    pub induction_reg: u8,
    /// Last concrete value observed in `induction_reg` at the loop latch.
    pub induction_val: u64,
}

/// Output of [`Emulator::run_traced`]: the exact [`Run`] plus execution-order diagnostic details.
#[derive(Debug, Clone)]
pub struct TracedRun {
    pub run: Run,
    pub inputs: Vec<InputArg>,
    pub writes_ordered: Vec<WriteEvent>,
    pub reads: Vec<ReadEvent>,
    pub call_returns: Vec<CallReturn>,
    pub exec_steps: Vec<ExecTraceStep>,
    pub checkpoints: Vec<RegionCheckpoint>,
    pub hang_loops: Vec<HangHotLoop>,
}

pub(in crate::engines::emulator) const TRACE_WRITE_LIMIT: usize = 4096;
pub(in crate::engines::emulator) const TRACE_READ_LIMIT: usize = 256;
pub(in crate::engines::emulator) const TRACE_CALL_RETURN_LIMIT: usize = 4096;
/// How many executed instructions a traced run records unless it is given more room.
pub const TRACE_STEP_LIMIT: usize = 4096;
pub(in crate::engines::emulator) const TRACE_CHECKPOINT_LIMIT: usize = 64;

/// One run's inputs: which version, which seed, and what stand-in calls may assume.
#[derive(Debug, Clone, Copy)]
pub struct RunSpec<'a> {
    pub entry: u64,
    pub low: u64,
    pub high: u64,
    pub extra: &'a [(u64, u64)],
    pub seed: u64,
    pub own: Option<&'a Signature>,
    pub signatures: &'a Arc<HashMap<u64, Signature>>,
    /// Per-callee bitmask of non-return Win64 volatile registers proven preserved by pure-leaf callees.
    pub preserved_volatiles: Option<&'a Arc<HashMap<u64, u16>>>,
    /// Where the compiler's stack probe stands: a call there is no call of the function's.
    pub probes: &'a [u64],
    /// Callees that never return: a call to one is recorded and ends the run.
    pub noreturn: &'a [u64],
    /// Offsets of the fields of the object in the first argument that a callee may change.
    pub field_offsets: &'a [u64],
    pub extra_ints: &'a [i64],
    pub extra_floats: &'a [f64],
    pub extra_ptrs: &'a [u64],
    pub extra_pointers: &'a [u64],
    /// The function tests the sign of an indirect call's result
    /// ([`crate::engines::binary::disasm::tests_result_sign`]).
    pub signed_results: bool,
    /// The function updates a counter with a locked instruction (`lock xadd`, `lock dec`, `lock inc`):
    /// the first words of seeded objects then hold small counts often enough to reach "count hits zero".
    pub counted_objects: bool,
    pub overrides: Option<&'a Overrides>,
    /// Indirect call-site signatures from our COFF's CodeView debug records (only for `ours`).
    pub call_sites: Option<&'a Arc<CallSites>>,
    /// Per-call indirect argument hints mirrored from `ours` onto `game` so `stub()` only
    /// mutates through actual 64-bit pointer arguments (never dead scratch registers).
    pub indirect_hints: &'a [Option<IndirectHint>],
    /// Number of stack argument slots (`pos >= 4`) to snapshot for indirect calls on both sides.
    pub indirect_stack_slots: usize,
    /// Whether to record basic-block coverage inside `[low, high)` for this run.
    pub need_coverage: bool,
}
