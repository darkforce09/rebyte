//! Mutable per-run emulation state shared with Unicorn memory, TLB, and block hooks.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use unicorn_engine::unicorn_const::uc_error;

use super::super::seeded_values::ValueSource;
use super::fast_hash::{FastMap, FastSet};
use super::memory_map::{
    BLOCK_LIMIT, EXTRA_STACK_POOL_PAGES, FETCHED_PAGE_LIMIT, HOT_STACK_SIZE, LAZY_MAPPED,
    LAZY_PAGE_LIMIT, PAGE,
};
use super::overrides::{CallOverride, IndirectHint};
use super::run_result::{
    Call, CallReturn, ExecTraceStep, HangHotLoop, ReadEvent, RegionCheckpoint, Status, WriteEvent,
};
use crate::engines::binary::call_sites::CallSites;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::signature::{Signature, Slot, SlotKind};

/// Raw non-stack write event buffered linearly during execution and packed into a
/// [`super::fast_hash::WriteMap`] once the run completes.
#[derive(Debug, Clone, Copy)]
pub(in crate::engines::emulator) struct RawWrite {
    pub(in crate::engines::emulator) address: u64,
    pub(in crate::engines::emulator) size: u16,
    pub(in crate::engines::emulator) value: u64,
}

/// Index into [`UndoLog::bytes`] recording one mutated non-lazy memory span.
#[derive(Debug, Clone, Copy)]
pub(in crate::engines::emulator) struct UndoEntry {
    pub(in crate::engines::emulator) address: u64,
    pub(in crate::engines::emulator) offset: u32,
    pub(in crate::engines::emulator) len: u32,
}

/// Append-only undo log of original bytes overwritten in persistent memory regions
/// (replayed in reverse order during cleanup so the earliest original bytes win).
#[derive(Default)]
pub(in crate::engines::emulator) struct UndoLog {
    entries: Vec<UndoEntry>,
    bytes: Vec<u8>,
}

impl UndoLog {
    pub(in crate::engines::emulator) fn push(&mut self, address: u64, old: &[u8]) {
        if old.is_empty() {
            return;
        }
        let Ok(offset) = u32::try_from(self.bytes.len()) else {
            return;
        };
        let Ok(len) = u32::try_from(old.len()) else {
            return;
        };
        self.bytes.extend_from_slice(old);
        self.entries.push(UndoEntry {
            address,
            offset,
            len,
        });
    }

    pub(in crate::engines::emulator) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(in crate::engines::emulator) fn clear(&mut self) {
        self.entries.clear();
        self.bytes.clear();
    }

    pub(in crate::engines::emulator) fn iter_rev(&self) -> impl Iterator<Item = (u64, &[u8])> {
        self.entries.iter().rev().map(|entry| {
            let start = entry.offset as usize;
            let end = start + entry.len as usize;
            (entry.address, &self.bytes[start..end])
        })
    }
}

#[derive(Default)]
pub(in crate::engines::emulator) struct TraceBuffer {
    pub(in crate::engines::emulator) writes: Vec<WriteEvent>,
    pub(in crate::engines::emulator) reads: Vec<ReadEvent>,
    pub(in crate::engines::emulator) reads_seen: HashSet<(u64, usize)>,
    pub(in crate::engines::emulator) call_returns: Vec<CallReturn>,
    /// Non-stack byte addresses written so far during a traced run (skips post-write read traces).
    pub(in crate::engines::emulator) written_addrs: FastSet<u64>,
    /// Bounded instruction-level execution trace for backward dataflow slicing (traced runs only).
    pub(in crate::engines::emulator) exec_steps: Vec<ExecTraceStep>,
    /// Rolling count of non-stack write chunks observed during this traced run.
    pub(in crate::engines::emulator) write_count: u32,
    /// Rolling FNV-1a hash of non-stack writes observed during this traced run.
    pub(in crate::engines::emulator) write_hash: u64,
    /// Bounded region checkpoints sampled at calls, loop back-edges, and periodic block milestones.
    pub(in crate::engines::emulator) checkpoints: Vec<RegionCheckpoint>,
    /// Back-edge hit histogram `(latch_va, target_va) -> (hits, induction_reg, induction_val)`.
    pub(in crate::engines::emulator) back_edges: FastMap<(u64, u64), (u32, u8, u64)>,
    /// Top hot backward-branch loops extracted when the traced run terminates with `Status::Hang`.
    pub(in crate::engines::emulator) hang_loops: Vec<HangHotLoop>,
    /// How many executed instructions `exec_steps` may hold; what runs after that is not recorded.
    pub(in crate::engines::emulator) step_limit: usize,
}

impl TraceBuffer {
    /// An empty buffer that records up to `step_limit` executed instructions.
    pub(in crate::engines::emulator) fn with_step_limit(step_limit: usize) -> Self {
        Self {
            step_limit,
            ..Self::default()
        }
    }
}

pub(in crate::engines::emulator) const INT_REG_NAMES: [&str; 4] = ["rcx", "rdx", "r8", "r9"];
pub(in crate::engines::emulator) const XMM_REG_NAMES: [&str; 4] = ["xmm0", "xmm1", "xmm2", "xmm3"];

pub(in crate::engines::emulator) const DEFAULT_SLOTS: [Slot; 4] = [
    Slot {
        kind: SlotKind::Int,
        bits: 64,
    },
    Slot {
        kind: SlotKind::Int,
        bits: 64,
    },
    Slot {
        kind: SlotKind::Int,
        bits: 64,
    },
    Slot {
        kind: SlotKind::Int,
        bits: 64,
    },
];
pub(in crate::engines::emulator) const ZERO_PAGE: [u8; PAGE as usize] = [0u8; PAGE as usize];
pub(in crate::engines::emulator) static ZERO_HOT_STACK: [u8; HOT_STACK_SIZE] =
    [0u8; HOT_STACK_SIZE];
pub(in crate::engines::emulator) const PAGE_CACHE_LIMIT: usize = 64;

pub(in crate::engines::emulator) struct RunState {
    pub(in crate::engines::emulator) orig: Arc<OrigImage>,
    pub(in crate::engines::emulator) values: ValueSource,
    pub(in crate::engines::emulator) signatures: Arc<HashMap<u64, Signature>>,
    /// Per-callee bitmask of non-return Win64 volatile registers proven preserved by pure-leaf callees.
    pub(in crate::engines::emulator) preserved_volatiles: Arc<HashMap<u64, u16>>,
    /// Where the compiler's stack probe stands.
    pub(in crate::engines::emulator) probes: Vec<u64>,
    /// Callees that never return.
    pub(in crate::engines::emulator) noreturn: Vec<u64>,
    /// Offsets of the fields of the first argument's object that a callee may change.
    pub(in crate::engines::emulator) field_offsets: Vec<u64>,
    pub(in crate::engines::emulator) low: u64,
    pub(in crate::engines::emulator) high: u64,
    pub(in crate::engines::emulator) extra: Vec<(u64, u64)>,
    pub(in crate::engines::emulator) need_coverage: bool,
    pub(in crate::engines::emulator) writes_log: Vec<RawWrite>,
    pub(in crate::engines::emulator) undo: UndoLog,
    /// 4-bit mask of Win64 home-space 8-byte slots `[ENTRY_RSP+8..ENTRY_RSP+0x28)` written so far
    /// during this run (prologue callee-saved register spills or earlier home-slot locals).
    pub(in crate::engines::emulator) home_written: u8,
    pub(in crate::engines::emulator) calls: Vec<Call>,
    /// Max basic-block size seen per offset inside `[low, high)`, avoiding `HashSet` hashing in `on_block`.
    pub(in crate::engines::emulator) covered_max: Vec<u32>,
    pub(in crate::engines::emulator) covered_dirty: Vec<usize>,
    pub(in crate::engines::emulator) covered_overflow: HashSet<(u64, u32)>,
    pub(in crate::engines::emulator) count: u64,
    pub(in crate::engines::emulator) status: Status,
    pub(in crate::engines::emulator) garbage: Option<[u64; 4]>,
    /// Permanently mapped read-only PE chunks (`.text` / `.rdata`) faulted in 256 KiB at a time.
    pub(in crate::engines::emulator) pe_pages: FastSet<u64>,
    /// Extra stack pages outside the 20 KiB hot stack window mapped during the current run.
    pub(in crate::engines::emulator) stack_extra_pages: Vec<u64>,
    pub(in crate::engines::emulator) stack_extra_set: FastSet<u64>,
    /// Virtual-page -> slot index in `PHYS_STACK_POOL` for extra stack pages (`0..EXTRA_STACK_POOL_PAGES`).
    pub(in crate::engines::emulator) stack_extra_v2p: FastMap<u64, u16>,
    /// Reverse lookup `slot -> virtual stack page` for `PHYS_STACK_POOL`.
    pub(in crate::engines::emulator) stack_slot_vaddr: Box<[u64; EXTRA_STACK_POOL_PAGES]>,
    /// Rare overflow stack pages beyond `EXTRA_STACK_POOL_PAGES` mapped directly via `mem_map`.
    pub(in crate::engines::emulator) stack_overflow_pages: Vec<u64>,
    /// Ordered list of distinct virtual lazy pages allocated during this run.
    pub(in crate::engines::emulator) lazy: Vec<u64>,
    pub(in crate::engines::emulator) lazy_pages: FastSet<u64>,
    /// Virtual-page -> slot index in `PHYS_LAZY_POOL` (`0..LAZY_PAGE_LIMIT`).
    pub(in crate::engines::emulator) lazy_v2p: FastMap<u64, u16>,
    /// Reverse lookup `slot -> virtual page` for O(1) `paddr -> vaddr` in `on_write`.
    pub(in crate::engines::emulator) lazy_slot_vaddr: Box<[u64; LAZY_PAGE_LIMIT]>,
    /// Kept empty under `UC_TLB_VIRTUAL` (all lazy pages stay resident in `PHYS_LAZY_POOL`).
    pub(in crate::engines::emulator) mapped: VecDeque<u64>,
    /// Kept empty under `UC_TLB_VIRTUAL` (no page parking needed).
    pub(in crate::engines::emulator) parked: FastMap<u64, Vec<u8>>,
    /// Pristine initial contents of lazy pages for `page_cache_seed`, reused across twin runs.
    pub(in crate::engines::emulator) page_cache_seed: u64,
    pub(in crate::engines::emulator) page_cache: FastMap<u64, Box<[u8; PAGE as usize]>>,
    #[allow(dead_code)]
    pub(in crate::engines::emulator) lazy_mapped: usize,
    pub(in crate::engines::emulator) lazy_limit: usize,
    /// Jumps into on-demand pages since the translations were last dropped.
    pub(in crate::engines::emulator) fetched: usize,
    pub(in crate::engines::emulator) fetched_limit: usize,
    /// Whether this run executed code out of `PHYS_LAZY_POOL` (triggers targeted TB invalidation).
    pub(in crate::engines::emulator) fetched_lazy_pool: bool,
    /// Whether this run executed code out of `PHYS_STACK_POOL` (triggers targeted TB invalidation).
    pub(in crate::engines::emulator) fetched_stack_pool: bool,
    /// Specific fault error recorded when `on_tlb_fill` rejects an access (`UC_ERR_EXCEPTION` translator).
    pub(in crate::engines::emulator) tlb_fault: Option<uc_error>,
    pub(in crate::engines::emulator) block_limit: u64,
    pub(in crate::engines::emulator) resume: Option<u64>,
    pub(in crate::engines::emulator) fault: String,
    pub(in crate::engines::emulator) trace: Option<TraceBuffer>,
    /// Active coverage-guided overrides for the current run.
    pub(in crate::engines::emulator) overrides_active: bool,
    pub(in crate::engines::emulator) mem_overrides: Vec<(u64, Vec<u8>)>,
    pub(in crate::engines::emulator) call_overrides: HashMap<usize, CallOverride>,
    pub(in crate::engines::emulator) callee_overrides: Vec<(u64, CallOverride)>,
    /// Indirect call-site signatures from our COFF's CodeView debug records (only for `ours`).
    pub(in crate::engines::emulator) call_sites: Option<Arc<CallSites>>,
    /// Per-call indirect pointer-slot hints mirrored from `ours` onto `game`.
    pub(in crate::engines::emulator) indirect_hints: Vec<Option<IndirectHint>>,
    /// Number of stack argument slots (`pos >= 4`) to snapshot for indirect calls on both sides.
    pub(in crate::engines::emulator) indirect_stack_slots: usize,
    /// Entry `rcx` argument (identical on `game` and `ours`), used to model state mutation on
    /// 0-arg indirect callbacks without depending on dead scratch-register allocation.
    pub(in crate::engines::emulator) entry_arg0: u64,
    /// Last basic block executed inside our linked code (`extra`), for matching indirect tail `jmp`s.
    pub(in crate::engines::emulator) last_recomp_block: Option<(u64, u32)>,
}

impl RunState {
    pub(in crate::engines::emulator) fn new(orig: Arc<OrigImage>) -> Self {
        Self {
            orig,
            values: ValueSource::new(0),
            signatures: Arc::new(HashMap::new()),
            preserved_volatiles: Arc::new(HashMap::new()),
            probes: Vec::new(),
            noreturn: Vec::new(),
            field_offsets: Vec::new(),
            low: 0,
            high: 0,
            extra: Vec::new(),
            need_coverage: false,
            writes_log: Vec::new(),
            undo: UndoLog::default(),
            home_written: 0,
            calls: Vec::new(),
            covered_max: Vec::new(),
            covered_dirty: Vec::new(),
            covered_overflow: HashSet::new(),
            count: 0,
            status: Status::Fault,
            garbage: None,
            pe_pages: FastSet::default(),
            stack_extra_pages: Vec::new(),
            stack_extra_set: FastSet::default(),
            stack_extra_v2p: FastMap::default(),
            stack_slot_vaddr: Box::new([0u64; EXTRA_STACK_POOL_PAGES]),
            stack_overflow_pages: Vec::new(),
            lazy: Vec::new(),
            lazy_pages: FastSet::default(),
            lazy_v2p: FastMap::default(),
            lazy_slot_vaddr: Box::new([0u64; LAZY_PAGE_LIMIT]),
            mapped: VecDeque::new(),
            parked: FastMap::default(),
            page_cache_seed: u64::MAX,
            page_cache: FastMap::default(),
            lazy_mapped: LAZY_MAPPED,
            lazy_limit: LAZY_PAGE_LIMIT,
            fetched: 0,
            fetched_limit: FETCHED_PAGE_LIMIT,
            fetched_lazy_pool: false,
            fetched_stack_pool: false,
            tlb_fault: None,
            block_limit: BLOCK_LIMIT,
            resume: None,
            fault: String::new(),
            trace: None,
            overrides_active: false,
            mem_overrides: Vec::new(),
            call_overrides: HashMap::new(),
            callee_overrides: Vec::new(),
            call_sites: None,
            indirect_hints: Vec::new(),
            indirect_stack_slots: 0,
            entry_arg0: 0,
            last_recomp_block: None,
        }
    }
}
