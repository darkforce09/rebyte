//! Hybrid per-thread emulator lifecycle: lightweight pure-Rust `FastVM` (~40 KiB) with lazy
//! zero-syscall `UC_TLB_VIRTUAL` Unicorn 2.1.5 fallback and `REBYTE_EMU_BACKEND` dispatch.

use std::cell::RefCell;
use std::sync::Arc;

use unicorn_engine::unicorn_const::{Arch, ContextMode, HookType, Mode, Prot, TlbType};
use unicorn_engine::{Context, RegisterX86, Unicorn};

use super::super::fast_vm::{BackendMode, FastOutcome, FastVm};
use super::super::hooks::access_hooks::{on_block, on_home_write, on_write};
use super::super::hooks::lazy_pages::{on_tlb_fill, zero_range};
use super::memory_map::{
    BLOCK_LIMIT, ENTRY_RSP, HOME_GUARD_END, HOME_GUARD_START, HOT_STACK_LOW, HOT_STACK_SIZE,
    LAZY_PAGE_LIMIT, PAGE, PHYS_LAZY_POOL, PHYS_LAZY_SIZE, PHYS_STACK_POOL, PHYS_STACK_SIZE,
    SENTINEL, STACK_LOW, STACK_TOP, TEB_BASE,
};
use super::registers::write_xmm;
use super::run_result::{InputArg, Run, RunSpec, TRACE_STEP_LIMIT, TracedRun};
use super::run_setup::{CALLEE_SAVED_GPRS, CLEAN_RFLAGS, CLEAN_XMM_REGS};
use super::run_state::{RunState, TraceBuffer};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::recomp_link::{FAKE, FAKE_SIZE, LinkedRecomp, SCRATCH, SCRATCH_SIZE};

/// Lazily initialized Unicorn 2.1.5 fallback engine using `UC_TLB_VIRTUAL` physical pools.
pub(in crate::engines::emulator) struct UnicornBackend {
    pub(in crate::engines::emulator) emu: Unicorn<'static, RunState>,
    pub(in crate::engines::emulator) clean_ctx: Context,
    loaded_blobs: Vec<(u64, Vec<u8>)>,
}

impl UnicornBackend {
    pub(super) fn new(
        orig: Arc<OrigImage>,
        blobs: &[(u64, Vec<u8>)],
        block_limit: u64,
        lazy_limit: usize,
    ) -> Result<Self, crate::Error> {
        let mut state = RunState::new(orig);
        state.block_limit = block_limit;
        state.lazy_limit = lazy_limit;
        let mut emu = Unicorn::new_with_data(Arch::X86, Mode::MODE_64, state)
            .map_err(|error| crate::Error::Emulator { error, rip: 0 })?;
        let fail = |error| crate::Error::Emulator { error, rip: 0 };

        emu.ctl_set_tlb_type(TlbType::VIRTUAL).map_err(fail)?;
        emu.ctl_set_context_mode(ContextMode::CPU).map_err(fail)?;

        emu.mem_map(SCRATCH, SCRATCH_SIZE, Prot::READ | Prot::EXEC)
            .map_err(fail)?;
        for (address, blob) in blobs {
            emu.mem_write(*address, blob).map_err(fail)?;
        }
        emu.mem_map(FAKE, FAKE_SIZE, Prot::READ | Prot::WRITE)
            .map_err(fail)?;
        emu.mem_map(PHYS_LAZY_POOL, PHYS_LAZY_SIZE, Prot::READ | Prot::WRITE)
            .map_err(fail)?;
        emu.mem_map(PHYS_STACK_POOL, PHYS_STACK_SIZE, Prot::READ | Prot::WRITE)
            .map_err(fail)?;
        emu.mem_map(HOT_STACK_LOW, HOT_STACK_SIZE as u64, Prot::ALL)
            .map_err(fail)?;
        emu.mem_map(SENTINEL, PAGE, Prot::ALL).map_err(fail)?;

        emu.add_tlb_hook(1, 0, on_tlb_fill).map_err(fail)?;
        emu.add_mem_hook(HookType::MEM_WRITE, 0, PHYS_STACK_POOL - 1, on_write)
            .map_err(fail)?;
        emu.add_mem_hook(
            HookType::MEM_WRITE,
            PHYS_STACK_POOL + PHYS_STACK_SIZE,
            STACK_LOW - 1,
            on_write,
        )
        .map_err(fail)?;
        emu.add_mem_hook(HookType::MEM_WRITE, STACK_TOP, u64::MAX, on_write)
            .map_err(fail)?;
        emu.add_mem_hook(
            HookType::MEM_WRITE,
            HOME_GUARD_START,
            HOME_GUARD_END,
            on_home_write,
        )
        .map_err(fail)?;
        emu.add_block_hook(1, 0, on_block).map_err(fail)?;

        for register in [RegisterX86::RAX, RegisterX86::R10, RegisterX86::R11] {
            emu.reg_write(register, 0xbad2_0000_0000_0000 | (register as u32 as u64))
                .map_err(fail)?;
        }
        for register in CALLEE_SAVED_GPRS {
            emu.reg_write(register, 0).map_err(fail)?;
        }
        for register in CLEAN_XMM_REGS {
            write_xmm(&mut emu, register, 0);
        }
        emu.reg_write(RegisterX86::RSP, ENTRY_RSP).map_err(fail)?;
        emu.reg_write(RegisterX86::GS_BASE, TEB_BASE)
            .map_err(fail)?;
        emu.reg_write(RegisterX86::MXCSR, 0x1f80).map_err(fail)?;
        emu.reg_write(RegisterX86::RFLAGS, CLEAN_RFLAGS)
            .map_err(fail)?;
        let clean_ctx = emu.context_init().map_err(fail)?;

        Ok(Self {
            emu,
            clean_ctx,
            loaded_blobs: blobs.to_vec(),
        })
    }

    fn sync_linked(
        &mut self,
        blobs: &[(u64, Vec<u8>)],
        block_limit: u64,
        lazy_limit: usize,
    ) -> Result<(), crate::Error> {
        let state = self.emu.get_data_mut();
        state.block_limit = block_limit;
        state.lazy_limit = lazy_limit;
        if self.loaded_blobs == blobs {
            return Ok(());
        }
        let fail = |error| crate::Error::Emulator { error, rip: 0 };
        for (address, blob) in &self.loaded_blobs {
            zero_range(&mut self.emu, *address, blob.len());
        }
        for (address, blob) in blobs {
            self.emu.mem_write(*address, blob).map_err(fail)?;
        }
        self.loaded_blobs = blobs.to_vec();
        let _ = self.emu.ctl_remove_cache(SCRATCH, SCRATCH + SCRATCH_SIZE);
        let state = self.emu.get_data_mut();
        state.page_cache.clear();
        state.page_cache_seed = u64::MAX;
        Ok(())
    }
}

/// Hybrid x86-64 emulator: executes natively on pure-Rust [`FastVm`] (~40 KiB, zero syscalls)
/// and lazily instantiates [`UnicornBackend`] only when an unsupported opcode, SMC, or explicit
/// `REBYTE_EMU_BACKEND=unicorn|verify` requires it.
pub struct Emulator {
    orig: Arc<OrigImage>,
    linked_blobs: Vec<(u64, Vec<u8>)>,
    fast: FastVm,
    unicorn: Option<Box<UnicornBackend>>,
    block_limit: u64,
    lazy_limit: usize,
    last_used_unicorn: bool,
    #[cfg(test)]
    force_unicorn: bool,
}

thread_local! {
    static CACHED_EMULATOR: RefCell<Option<Emulator>> = const { RefCell::new(None) };
}

pub(in crate::engines::emulator) fn floats_equal(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(x, y)| x.to_bits() == y.to_bits())
}

impl Emulator {
    /// Creates a lightweight hybrid emulator (`~40 KiB` baseline; Unicorn is allocated lazily).
    pub fn new(orig: Arc<OrigImage>, linked: &LinkedRecomp) -> Result<Self, crate::Error> {
        let fast = FastVm::new(Arc::clone(&orig), linked);
        Ok(Self {
            orig,
            linked_blobs: linked.blobs.clone(),
            fast,
            unicorn: None,
            block_limit: BLOCK_LIMIT,
            lazy_limit: LAZY_PAGE_LIMIT,
            last_used_unicorn: false,
            #[cfg(test)]
            force_unicorn: false,
        })
    }

    fn reload_linked(&mut self, linked: &LinkedRecomp) -> Result<(), crate::Error> {
        self.block_limit = BLOCK_LIMIT;
        self.lazy_limit = LAZY_PAGE_LIMIT;
        self.fast.reload_linked(linked);
        self.fast.set_lazy_limit(LAZY_PAGE_LIMIT);
        if self.linked_blobs != linked.blobs {
            self.linked_blobs = linked.blobs.clone();
        }
        if let Some(uc) = self.unicorn.as_mut() {
            uc.sync_linked(&self.linked_blobs, self.block_limit, self.lazy_limit)?;
        }
        Ok(())
    }

    /// Runs `f` with a thread-local [`Emulator`] bound to `orig` and `linked`.
    pub fn with_cached<R>(
        orig: Arc<OrigImage>,
        linked: &LinkedRecomp,
        f: impl FnOnce(&mut Emulator) -> R,
    ) -> Result<R, crate::Error> {
        let existing = CACHED_EMULATOR.with(|slot| slot.borrow_mut().take());
        let mut emulator = match existing {
            Some(mut cached) if Arc::ptr_eq(&cached.orig, &orig) => {
                cached.reload_linked(linked)?;
                cached
            }
            old => {
                drop(old);
                Emulator::new(orig, linked)?
            }
        };
        let out = f(&mut emulator);
        CACHED_EMULATOR.with(|slot| {
            *slot.borrow_mut() = Some(emulator);
        });
        Ok(out)
    }

    /// Overrides the per-run basic-block limit before a run counts as a hang.
    pub fn set_block_limit(&mut self, limit: u64) {
        self.block_limit = limit;
        self.fast.set_block_limit(limit);
        if let Some(uc) = self.unicorn.as_mut() {
            uc.emu.get_data_mut().block_limit = limit;
        }
    }

    /// Returns `true` if the most recent [`Self::run`] executed on the Unicorn fallback backend.
    pub fn last_used_unicorn(&self) -> bool {
        self.last_used_unicorn
    }

    fn run_on_unicorn(
        &mut self,
        spec: &RunSpec<'_>,
        capture_trace: bool,
    ) -> (Run, Option<(Vec<InputArg>, TraceBuffer)>) {
        let _uc_permit = crate::runtime::slot_scheduler::acquire_unicorn_fallback().ok();
        if self.unicorn.is_none() {
            let backend = UnicornBackend::new(
                Arc::clone(&self.orig),
                &self.linked_blobs,
                self.block_limit,
                self.lazy_limit,
            )
            .expect("lazy Unicorn backend initialization");
            self.unicorn = Some(Box::new(backend));
        } else if let Some(uc) = self.unicorn.as_mut() {
            let _ = uc.sync_linked(&self.linked_blobs, self.block_limit, self.lazy_limit);
        }
        self.last_used_unicorn = true;
        self.unicorn
            .as_mut()
            .expect("unicorn initialized")
            .run_inner(spec, capture_trace)
    }

    fn dispatch(
        &mut self,
        spec: &RunSpec<'_>,
        capture_trace: bool,
    ) -> (Run, Option<(Vec<InputArg>, TraceBuffer)>) {
        #[cfg(test)]
        if self.force_unicorn {
            return self.run_on_unicorn(spec, capture_trace);
        }
        match BackendMode::active() {
            BackendMode::Unicorn => self.run_on_unicorn(spec, capture_trace),
            BackendMode::Auto | BackendMode::Fast => match self.fast.execute(spec, capture_trace) {
                FastOutcome::Done(run, trace) => {
                    self.last_used_unicorn = false;
                    (run, trace)
                }
                FastOutcome::Fallback => self.run_on_unicorn(spec, capture_trace),
            },
            BackendMode::Verify => {
                let fast_out = self.fast.execute(spec, capture_trace);
                let uc_out = self.run_on_unicorn(spec, capture_trace);
                if let FastOutcome::Done(fast_run, _) = fast_out {
                    assert_backend_parity(spec, &fast_run, &uc_out.0);
                }
                uc_out
            }
        }
    }

    /// One run of one version: same memory, same arguments, same seed as its twin.
    pub fn run(&mut self, spec: &RunSpec<'_>) -> Run {
        self.dispatch(spec, false).0
    }

    /// Re-runs one seed with diagnostic tracing (input arguments, ordered writes,
    /// initial memory reads, and stand-in return values). Used once on a failing seed.
    pub fn run_traced(&mut self, spec: &RunSpec<'_>) -> TracedRun {
        let (run, trace) = self.dispatch(spec, true);
        let (inputs, buf) = trace.expect("trace requested");
        TracedRun {
            run,
            inputs,
            writes_ordered: buf.writes,
            reads: buf.reads,
            call_returns: buf.call_returns,
            exec_steps: buf.exec_steps,
            checkpoints: buf.checkpoints,
            hang_loops: buf.hang_loops,
        }
    }

    /// [`Self::run_traced`] with room for `step_limit` executed instructions in the trace, for
    /// a search that has to see what a long run does late.
    pub fn run_traced_steps(&mut self, spec: &RunSpec<'_>, step_limit: usize) -> TracedRun {
        self.fast.set_trace_step_limit(step_limit);
        let traced = self.run_traced(spec);
        self.fast.set_trace_step_limit(TRACE_STEP_LIMIT);
        traced
    }

    #[cfg(test)]
    pub(in crate::engines::emulator) fn ensure_unicorn_mut(&mut self) -> &mut UnicornBackend {
        if self.unicorn.is_none() {
            let backend = UnicornBackend::new(
                Arc::clone(&self.orig),
                &self.linked_blobs,
                self.block_limit,
                self.lazy_limit,
            )
            .expect("test Unicorn backend initialization");
            self.unicorn = Some(Box::new(backend));
        }
        self.unicorn.as_mut().expect("unicorn initialized")
    }

    #[cfg(test)]
    pub(in crate::engines::emulator) fn set_force_unicorn(&mut self, force: bool) {
        self.force_unicorn = force;
    }

    #[cfg(test)]
    pub(in crate::engines::emulator) fn set_lazy_limit_test(&mut self, limit: usize) {
        self.lazy_limit = limit;
        self.fast.set_lazy_limit(limit);
        if let Some(uc) = self.unicorn.as_mut() {
            uc.emu.get_data_mut().lazy_limit = limit;
        }
    }

    #[cfg(test)]
    pub(in crate::engines::emulator) fn assert_clean_test(&self) {
        assert!(self.fast.is_clean(), "FastVM state leaked after run");
        if let Some(uc) = self.unicorn.as_ref() {
            let state = uc.emu.get_data();
            assert!(
                state.parked.is_empty()
                    && state.mapped.is_empty()
                    && state.lazy.is_empty()
                    && state.stack_extra_pages.is_empty()
                    && state.stack_extra_set.is_empty(),
                "Unicorn state leaked after run"
            );
        }
    }

    #[cfg(test)]
    pub(in crate::engines::emulator) fn read_scratch_test(&self, addr: u64, out: &mut [u8]) {
        if let Some(uc) = self.unicorn.as_ref() {
            uc.emu.mem_read(addr, out).expect("read SCRATCH");
        } else {
            self.fast.read_scratch_slice(addr, out);
        }
    }

    #[cfg(test)]
    pub(in crate::engines::emulator) fn run_both_backends(
        &mut self,
        spec: &RunSpec<'_>,
    ) -> (Option<Run>, Run) {
        let fast_run = match self.fast.execute(spec, false) {
            FastOutcome::Done(r, _) => Some(r),
            FastOutcome::Fallback => None,
        };
        let uc_run = self.run_on_unicorn(spec, false).0;
        (fast_run, uc_run)
    }
}

fn covered_spans_equal(
    a: &std::collections::HashSet<(u64, u32)>,
    b: &std::collections::HashSet<(u64, u32)>,
    clamp_end: Option<u64>,
) -> bool {
    if clamp_end.is_none() && a == b {
        return true;
    }
    fn merge(
        set: &std::collections::HashSet<(u64, u32)>,
        clamp_end: Option<u64>,
    ) -> Vec<(u64, u64)> {
        let mut ranges: Vec<(u64, u64)> = set
            .iter()
            .filter_map(|&(start, len)| {
                if len == 0 {
                    return None;
                }
                let mut end = start.saturating_add(u64::from(len));
                if let Some(cap) = clamp_end {
                    if start >= cap {
                        return None;
                    }
                    end = end.min(cap);
                }
                (end > start).then_some((start, end))
            })
            .collect();
        ranges.sort_unstable();
        let mut merged: Vec<(u64, u64)> = Vec::with_capacity(ranges.len());
        for (lo, hi) in ranges {
            if let Some(last) = merged.last_mut()
                && lo <= last.1
            {
                last.1 = last.1.max(hi);
            } else {
                merged.push((lo, hi));
            }
        }
        merged
    }
    merge(a, clamp_end) == merge(b, clamp_end)
}

fn fault_offset_in_spec(spec: &RunSpec<'_>, fault: &str) -> Option<u64> {
    let hex = fault.rsplit_once("0x")?.1;
    let va = u64::from_str_radix(hex, 16).ok()?;
    (va >= spec.low && va < spec.high).then_some(va - spec.low + 1)
}

fn assert_backend_parity(spec: &RunSpec<'_>, fast: &Run, uc: &Run) {
    use super::run_result::Status;
    let both_hang = fast.status == Status::Hang && uc.status == Status::Hang;
    let runaway_call_cap = fast.calls.len() >= 100_000
        && uc.calls.len() >= 100_000
        && fast.status != Status::Ok
        && uc.status != Status::Ok;
    let eq = if both_hang {
        let prefix = fast.calls.len().min(uc.calls.len());
        fast.writes.is_empty()
            && uc.writes.is_empty()
            && fast.calls[..prefix] == uc.calls[..prefix]
            && fast.calls.len().abs_diff(uc.calls.len()) <= 64
            && covered_spans_equal(&fast.covered, &uc.covered, None)
    } else if runaway_call_cap {
        fast.rax == uc.rax
            && fast.xmm0 == uc.xmm0
            && fast.calls == uc.calls
            && covered_spans_equal(&fast.covered, &uc.covered, None)
    } else {
        let fault_prefix_eq = fast.status != Status::Fault
            || fast.fault.split_whitespace().next() == uc.fault.split_whitespace().next();
        let clamp = (fast.status == Status::Fault)
            .then(|| fault_offset_in_spec(spec, &fast.fault))
            .flatten();
        fast.status == uc.status
            && fault_prefix_eq
            && fast.writes == uc.writes
            && fast.rax == uc.rax
            && fast.xmm0 == uc.xmm0
            && fast.calls == uc.calls
            && covered_spans_equal(&fast.covered, &uc.covered, clamp)
    };
    if !eq {
        let mut call_diff = String::new();
        for (i, (fc, uc_c)) in fast.calls.iter().zip(uc.calls.iter()).enumerate() {
            if fc != uc_c {
                call_diff =
                    format!("\n  first call diff at #{i}:\n    fast={fc:?}\n    uc  ={uc_c:?}");
                break;
            }
        }
        panic!(
            "FastVM vs Unicorn parity mismatch at entry={:#x} seed={}:\n  fast: status={:?} fault={:?} rax={:#x} xmm0={:#x} calls={} writes={} cov={:?}\n  uc:   status={:?} fault={:?} rax={:#x} xmm0={:#x} calls={} writes={} cov={:?}{call_diff}",
            spec.entry,
            spec.seed,
            fast.status,
            fast.fault,
            fast.rax,
            fast.xmm0,
            fast.calls.len(),
            fast.writes.len(),
            fast.covered,
            uc.status,
            uc.fault,
            uc.rax,
            uc.xmm0,
            uc.calls.len(),
            uc.writes.len(),
            uc.covered,
        );
    }
}
