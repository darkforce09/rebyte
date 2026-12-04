//! Per-run state reset, shared Win64 entry-frame seeding, and Unicorn register isolation.

use std::collections::HashMap;
use std::sync::Arc;

use unicorn_engine::RegisterX86;

use super::super::seeded_values::{Rng, ValueSource, float_bits};
use super::memory_map::{ENTRY_RSP, INT_REGS, SENTINEL, TEB_BASE, XMM_REGS, is_overridable_mem};
use super::overrides::CallOverride;
use super::registers::{read_reg, write_xmm};
use super::run_result::{InputArg, RunSpec, Status, TRACE_STEP_LIMIT};
use super::run_state::{DEFAULT_SLOTS, INT_REG_NAMES, TraceBuffer, XMM_REG_NAMES};
use super::vm::{UnicornBackend, floats_equal};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::signature::{Slot, SlotKind};

/// Win64 callee-saved general-purpose registers zeroed in the clean snapshot context.
pub(super) const CALLEE_SAVED_GPRS: [RegisterX86; 8] = [
    RegisterX86::RBX,
    RegisterX86::RBP,
    RegisterX86::RSI,
    RegisterX86::RDI,
    RegisterX86::R12,
    RegisterX86::R13,
    RegisterX86::R14,
    RegisterX86::R15,
];

/// Non-argument XMM registers (`XMM4..=XMM15`, including Win64 callee-saved `XMM6..=XMM15`)
/// zeroed in the clean snapshot context so no vector lane state leaks across runs.
pub(super) const CLEAN_XMM_REGS: [RegisterX86; 12] = [
    RegisterX86::XMM4,
    RegisterX86::XMM5,
    RegisterX86::XMM6,
    RegisterX86::XMM7,
    RegisterX86::XMM8,
    RegisterX86::XMM9,
    RegisterX86::XMM10,
    RegisterX86::XMM11,
    RegisterX86::XMM12,
    RegisterX86::XMM13,
    RegisterX86::XMM14,
    RegisterX86::XMM15,
];

/// Clean user-mode Win64 `RFLAGS` value (`IF=1`, reserved bit 1 set, `DF=0` and all arithmetic flags clear).
pub(super) const CLEAN_RFLAGS: u64 = 0x202;

/// Passive seeded Win64 entry state shared verbatim by `UnicornBackend` and `FastVM`.
pub(in crate::engines::emulator) struct EntryFrame {
    pub(in crate::engines::emulator) int_args: [u64; 4],
    pub(in crate::engines::emulator) xmm_args: [u64; 4],
    pub(in crate::engines::emulator) stack: [u8; 0x400],
    pub(in crate::engines::emulator) inputs: Vec<InputArg>,
}

/// Synchronizes `values` and coverage-guided `mem_overrides` / `call_overrides` /
/// `callee_overrides` from `spec`. Returns `true` when `extra_ints`, `extra_floats`,
/// `extra_ptrs`, or `counted_objects` changed (invalidating cached pristine lazy pages).
pub(in crate::engines::emulator) fn sync_values_and_overrides(
    values: &mut ValueSource,
    orig: &OrigImage,
    mem_overrides: &mut Vec<(u64, Vec<u8>)>,
    call_overrides: &mut HashMap<usize, CallOverride>,
    callee_overrides: &mut Vec<(u64, CallOverride)>,
    spec: &RunSpec<'_>,
) -> bool {
    let mut pools_changed = false;
    if values.extra_ints.as_slice() != spec.extra_ints {
        values.extra_ints.clear();
        values.extra_ints.extend_from_slice(spec.extra_ints);
        pools_changed = true;
    }
    if !floats_equal(&values.extra_floats, spec.extra_floats) {
        values.extra_floats.clear();
        values.extra_floats.extend_from_slice(spec.extra_floats);
        pools_changed = true;
    }
    if values.extra_ptrs.as_slice() != spec.extra_ptrs {
        values.extra_ptrs.clear();
        values.extra_ptrs.extend_from_slice(spec.extra_ptrs);
        pools_changed = true;
    }
    if values.extra_pointers.as_slice() != spec.extra_pointers {
        values.extra_pointers.clear();
        values.extra_pointers.extend_from_slice(spec.extra_pointers);
    }
    values.signed_results = spec.signed_results;
    if values.counted_objects != spec.counted_objects {
        values.counted_objects = spec.counted_objects;
        pools_changed = true;
    }
    values.reset_seed(spec.seed);

    mem_overrides.clear();
    call_overrides.clear();
    callee_overrides.clear();
    if let Some(ov) = spec.overrides {
        values.apply_bias(
            ov.value_bias.zero_pct,
            ov.value_bias.ptr_pct,
            ov.value_bias.real_globals,
            ov.value_bias.use_extra_ptrs,
        );
        for (addr, bytes) in &ov.mem {
            if is_overridable_mem(orig, *addr, bytes.len()) {
                mem_overrides.push((*addr, bytes.clone()));
            }
        }
        for &(idx, call_ov) in &ov.calls {
            call_overrides.insert(idx, call_ov);
        }
        callee_overrides.extend_from_slice(&ov.callees);
    }
    pools_changed
}

/// Builds the deterministic Win64 entry arguments (`RCX/RDX/R8/R9`, `XMM0..3`, and the 1 KiB
/// entry stack window) shared identically by both emulator backends.
pub(in crate::engines::emulator) fn build_entry_frame(
    values: &ValueSource,
    spec: &RunSpec<'_>,
    capture_trace: bool,
) -> EntryFrame {
    let mut rng = Rng::new(spec.seed.wrapping_mul(104729).wrapping_add(7));
    let slots: &[Slot] = spec.own.map_or(&DEFAULT_SLOTS, |own| own.slots.as_slice());
    let mut inputs = if capture_trace {
        Vec::with_capacity(slots.len())
    } else {
        Vec::new()
    };
    let mut stack = [0u8; 0x400];
    values.fill_slice(ENTRY_RSP, &mut stack);
    stack[..8].copy_from_slice(&SENTINEL.to_le_bytes());

    let mut int_args = [0u64; 4];
    let mut xmm_args = [0u64; 4];

    for position in 0..4 {
        let slot = slots.get(position).copied().unwrap_or(Slot {
            kind: SlotKind::Int,
            bits: 64,
        });
        let value = values.typed(&mut rng, slot.kind, slot.bits);
        if capture_trace && position < slots.len() {
            let mask = if slot.bits >= 64 {
                u64::MAX
            } else {
                (1u64 << slot.bits) - 1
            };
            let location = if slot.kind == SlotKind::Float {
                XMM_REG_NAMES[position].to_string()
            } else {
                INT_REG_NAMES[position].to_string()
            };
            inputs.push(InputArg {
                index: position,
                location,
                kind: slot.kind,
                bits: slot.bits,
                value: value & mask,
            });
        }
        if slot.kind == SlotKind::Float {
            int_args[position] = values.typed(&mut rng, SlotKind::Int, 64);
            xmm_args[position] = value;
        } else {
            int_args[position] = value;
            xmm_args[position] = float_bits(ValueSource::any_float(&mut rng), 32);
        }
    }

    for (position, slot) in slots.iter().enumerate().skip(4) {
        let value = values.typed(&mut rng, slot.kind, slot.bits);
        let at = 8 + 8 * position;
        if at + 8 <= stack.len() {
            stack[at..at + 8].copy_from_slice(&value.to_le_bytes());
        }
        if capture_trace {
            let mask = if slot.bits >= 64 {
                u64::MAX
            } else {
                (1u64 << slot.bits) - 1
            };
            inputs.push(InputArg {
                index: position,
                location: format!("stack+{at:#x}"),
                kind: slot.kind,
                bits: slot.bits,
                value: value & mask,
            });
        }
    }

    if let Some(ov) = spec.overrides {
        for &(position, raw_val) in &ov.args {
            let slot = slots.get(position).copied().unwrap_or(Slot {
                kind: SlotKind::Int,
                bits: 64,
            });
            let mask = if slot.bits >= 64 {
                u64::MAX
            } else {
                (1u64 << slot.bits) - 1
            };
            let value = raw_val & mask;
            if position < 4 {
                if slot.kind == SlotKind::Float {
                    xmm_args[position] = value;
                } else {
                    int_args[position] = value;
                }
            } else {
                let at = 8 + 8 * position;
                if at + 8 <= stack.len() {
                    stack[at..at + 8].copy_from_slice(&value.to_le_bytes());
                }
            }
            if capture_trace && let Some(arg) = inputs.iter_mut().find(|a| a.index == position) {
                arg.value = value;
            }
        }
    }

    EntryFrame {
        int_args,
        xmm_args,
        stack,
        inputs,
    }
}

impl UnicornBackend {
    pub(super) fn setup_run(&mut self, spec: &RunSpec<'_>, capture_trace: bool) -> Vec<InputArg> {
        let RunSpec {
            entry: _,
            low,
            high,
            extra,
            seed,
            own: _,
            signatures,
            preserved_volatiles,
            probes,
            noreturn,
            field_offsets,
            extra_ints: _,
            extra_floats: _,
            extra_ptrs: _,
            extra_pointers: _,
            signed_results: _,
            counted_objects: _,
            overrides,
            call_sites,
            indirect_hints,
            indirect_stack_slots,
            need_coverage,
        } = *spec;
        {
            let state = self.emu.get_data_mut();
            let pools_changed = sync_values_and_overrides(
                &mut state.values,
                &state.orig,
                &mut state.mem_overrides,
                &mut state.call_overrides,
                &mut state.callee_overrides,
                spec,
            );
            if state.page_cache_seed != seed || pools_changed {
                state.page_cache.clear();
                state.page_cache_seed = seed;
            }
            state.overrides_active = overrides.is_some();
            state.low = low;
            state.high = high;
            state.need_coverage = need_coverage;
            if need_coverage {
                let span = high.saturating_sub(low) as usize;
                if span > state.covered_max.len() {
                    state.covered_max.resize(span, 0);
                }
            }
            state.extra.clear();
            state.extra.extend_from_slice(extra);
            if !Arc::ptr_eq(&state.signatures, signatures) {
                state.signatures = Arc::clone(signatures);
            }
            match preserved_volatiles {
                Some(wanted) if !Arc::ptr_eq(&state.preserved_volatiles, wanted) => {
                    state.preserved_volatiles = Arc::clone(wanted);
                }
                None if !state.preserved_volatiles.is_empty() => {
                    state.preserved_volatiles = Arc::new(HashMap::new());
                }
                _ => {}
            }
            state.probes.clear();
            state.probes.extend_from_slice(probes);
            state.noreturn.clear();
            state.noreturn.extend_from_slice(noreturn);
            state.field_offsets.clear();
            state.field_offsets.extend_from_slice(field_offsets);
            match (&state.call_sites, call_sites) {
                (Some(cur), Some(wanted)) if Arc::ptr_eq(cur, wanted) => {}
                (_, Some(wanted)) => state.call_sites = Some(Arc::clone(wanted)),
                (Some(_), None) => state.call_sites = None,
                (None, None) => {}
            }
            state.indirect_hints.clear();
            if !indirect_hints.is_empty() {
                state.indirect_hints.extend_from_slice(indirect_hints);
            }
            state.indirect_stack_slots = indirect_stack_slots;
            state.last_recomp_block = None;
            state.home_written = 0;
            state.writes_log.clear();
            state.undo.clear();
            state.calls.clear();
            state.covered_dirty.clear();
            state.covered_overflow.clear();
            state.count = 0;
            state.status = Status::Fault;
            state.garbage = None;
            state.fault.clear();
            state.tlb_fault = None;
            state.fetched_lazy_pool = false;
            state.fetched_stack_pool = false;
            state.trace = capture_trace.then(|| TraceBuffer::with_step_limit(TRACE_STEP_LIMIT));
        }

        // Single FFI restore of RAX/R10/R11/callee-saved GPRs/XMM4..15/RSP/MXCSR/RFLAGS.
        let _ = self.emu.context_restore(&self.clean_ctx);
        let _ = self.emu.reg_write(RegisterX86::GS_BASE, TEB_BASE);

        let frame = build_entry_frame(&self.emu.get_data().values, spec, capture_trace);
        for position in 0..4 {
            let _ = self
                .emu
                .reg_write(INT_REGS[position], frame.int_args[position]);
            write_xmm(&mut self.emu, XMM_REGS[position], frame.xmm_args[position]);
        }
        let _ = self.emu.mem_write(ENTRY_RSP, &frame.stack);
        let entry_arg0 = read_reg(&self.emu, RegisterX86::RCX);
        self.emu.get_data_mut().entry_arg0 = entry_arg0;

        frame.inputs
    }
}
