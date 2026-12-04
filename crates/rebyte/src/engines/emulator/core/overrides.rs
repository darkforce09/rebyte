//! Per-seed overrides applied by coverage search: memory bytes, stand-in call answers, and value bias.

use crate::engines::binary::signature::Slot;

/// Indirect call-site hint passed symmetrically from `recomp`'s CodeView `S_CALLSITEINFO`
/// to `orig` so both runs write through the exact same pointer argument slots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndirectHint {
    pub target: u64,
    pub slots: Vec<Slot>,
    pub stack_write_caps: Vec<u8>,
}

/// One field a stubbed call writes into an object on the caller's stack that it was handed by
/// pointer, as a callee does that fills a local object (a constructor, a getter with an out
/// object). The address is taken from the call's own argument, so the game's function and our
/// candidate get the write at the same place in the object whatever their stack layouts are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct OutField {
    /// The argument that points at the object: 0 = `rcx` to 3 = `r9`, 4 to 7 = the first four
    /// arguments on the stack, for a callee whose signature names a pointer there.
    pub position: u8,
    /// Byte offset of the field inside the object.
    pub offset: u16,
    /// Number of bytes written, 1 to 8.
    pub width: u8,
    /// The value, written little-endian.
    pub value: u64,
}

/// One value a stubbed call writes into memory outside the stack, as a callee does that changes
/// an object or a global the function reads again after the call. Such memory lies at the same
/// address in the game's run and in our candidate's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct CellWrite {
    pub addr: u64,
    /// Number of bytes written, 1 to 8.
    pub width: u8,
    /// The value, written little-endian.
    pub value: u64,
}

/// Deterministic override for one stubbed outgoing call during coverage-guided runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct CallOverride {
    pub rax: Option<u64>,
    pub xmm0: Option<u64>,
    /// Override the first 8 bytes written through pointer arguments (e.g. out-param steering).
    pub out_first_qword: Option<u64>,
    /// A field written into a stack object the call receives by pointer.
    pub out_field: Option<OutField>,
    /// A cell outside the stack the call changes.
    pub cell_write: Option<CellWrite>,
}

/// Optional [`Pool`] profile overrides for a coverage-guided run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ValueSourceBias {
    pub zero_pct: Option<u8>,
    pub ptr_pct: Option<u8>,
    pub real_globals: Option<bool>,
    pub use_extra_ptrs: bool,
}

impl ValueSourceBias {
    /// Returns `true` when the bias sets no non-default profile overrides.
    pub fn is_empty(&self) -> bool {
        self.zero_pct.is_none()
            && self.ptr_pct.is_none()
            && self.real_globals.is_none()
            && !self.use_extra_ptrs
    }
}

/// Deterministic input overrides applied identically to both the game's function and our
/// candidate during coverage-guided seeding.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Overrides {
    /// Entry argument overrides `(slot_index, value)` (registers 0..4 or stack slots >= 4).
    pub args: Vec<(usize, u64)>,
    /// Writable/lazy initial memory overrides `(address, bytes)` applied when pages are mapped.
    pub mem: Vec<(u64, Vec<u8>)>,
    /// Stubbed call return overrides `(call_index, CallOverride)`.
    pub calls: Vec<(usize, CallOverride)>,
    /// Stubbed call return overrides `(callee, CallOverride)`: every stand-in call to `callee`
    /// in the run, however many calls come before it. An entry of `calls` for the same call
    /// takes precedence.
    pub callees: Vec<(u64, CallOverride)>,
    /// Optional pool profile overrides for this run.
    pub value_bias: ValueSourceBias,
}

impl Overrides {
    /// Returns `true` when the bias sets no non-default profile overrides.
    pub fn is_empty(&self) -> bool {
        self.args.is_empty()
            && self.mem.is_empty()
            && self.calls.is_empty()
            && self.callees.is_empty()
            && self.value_bias.is_empty()
    }

    /// Search tree depth: total number of memory, call, callee, and bias overrides.
    pub fn depth(&self) -> usize {
        self.args.len()
            + self.mem.len()
            + self.calls.len()
            + self.callees.len()
            + usize::from(!self.value_bias.is_empty())
    }
}

/// The override of the stand-in call number `number` to `target`: the one for that call, else
/// the one for its callee.
pub(in crate::engines::emulator) fn override_for_call(
    calls: &std::collections::HashMap<usize, CallOverride>,
    callees: &[(u64, CallOverride)],
    number: usize,
    target: u64,
) -> Option<CallOverride> {
    calls.get(&number).copied().or_else(|| {
        callees
            .iter()
            .find(|(callee, _)| *callee == target)
            .map(|&(_, call_override)| call_override)
    })
}
