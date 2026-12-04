//! Inline pure-Rust stand-in call & stack-probe adapter for `FastVM`, delegating call
//! semantics to `core/stand_in_logic.rs` with zero Unicorn dependency.

use super::cpu::{CpuState, R10, R11, RAX, RSP, WIN64_INT_ARGS};
use super::memory::FastMemory;
use crate::engines::binary::signature::SlotKind;
use crate::engines::emulator::core::memory_map::{NORETURN_RESULT, SENTINEL};
use crate::engines::emulator::core::overrides::{CallOverride, override_for_call};
use crate::engines::emulator::core::registers::{on_stack, stack_stand_in_write_len};
use crate::engines::emulator::core::run_result::{Call, RunSpec, TRACE_CALL_RETURN_LIMIT};
use crate::engines::emulator::core::run_state::TraceBuffer;
use crate::engines::emulator::core::stand_in_logic::{
    INT_VOL_BITS, StandInCallInputs, build_stand_in_call, compute_stand_in_effects,
    passed_signature,
};

/// Mutable run-scoped stand-in call state shared with [`super::run`].
#[derive(Default)]
pub(in crate::engines::emulator::fast_vm) struct CallState {
    pub(in crate::engines::emulator::fast_vm) calls: Vec<Call>,
    pub(in crate::engines::emulator::fast_vm) garbage: Option<[u64; 4]>,
    pub(in crate::engines::emulator::fast_vm) entry_arg0: u64,
    pub(in crate::engines::emulator::fast_vm) last_recomp_block: Option<(u64, u32)>,
    pub(in crate::engines::emulator::fast_vm) call_overrides:
        std::collections::HashMap<usize, CallOverride>,
    pub(in crate::engines::emulator::fast_vm) callee_overrides: Vec<(u64, CallOverride)>,
}

/// Handles a call (or tail jump) leaving the function under test, returning the resume PC.
/// A call to a callee that never returns is recorded and ends the run.
pub(in crate::engines::emulator::fast_vm) fn leave_fast(
    cpu: &mut CpuState,
    mem: &mut FastMemory,
    spec: &RunSpec<'_>,
    cs: &mut CallState,
    trace: Option<&mut TraceBuffer>,
    target: u64,
) -> u64 {
    let rsp = cpu.gpr[RSP];
    if spec.probes.contains(&target) {
        let returns_to = mem.read_u64_lossy(rsp);
        cpu.gpr[RSP] = rsp.wrapping_add(8);
        cs.last_recomp_block = None;
        return returns_to;
    }

    let number = cs.calls.len();
    let returns_to = mem.read_u64_lossy(rsp);
    let indirect_hint = spec.indirect_hints.get(number).and_then(Option::as_ref);
    let sig = passed_signature(
        spec.signatures.get(&target),
        spec.call_sites
            .and_then(|sites| sites.lookup(returns_to, cs.last_recomp_block)),
        indirect_hint.filter(|hint| hint.target == target),
    );
    let ints: [u64; 4] = std::array::from_fn(|i| cpu.gpr[WIN64_INT_ARGS[i]]);
    let need_xmms = match sig {
        Some(sig) => sig.slots.iter().take(4).any(|s| s.kind == SlotKind::Float),
        None => true,
    };
    let xmms: [u64; 4] = if need_xmms {
        std::array::from_fn(|i| cpu.read_xmm_low64(i))
    } else {
        [0; 4]
    };
    let (call, pointers) = build_stand_in_call(
        &StandInCallInputs {
            target,
            rsp,
            returns_to,
            ints,
            xmms,
            sig,
            garbage: cs.garbage,
            indirect_stack_slots: spec.indirect_stack_slots,
            call_sites: spec.call_sites.map(std::sync::Arc::as_ref),
            last_recomp_block: cs.last_recomp_block,
            indirect_hint,
            entry_arg0: cs.entry_arg0,
        },
        |addr| mem.read_u64_lossy(addr),
    );
    cs.calls.push(call);

    if spec.noreturn.contains(&target) {
        cpu.gpr[RAX] = NORETURN_RESULT;
        cpu.write_xmm_low64_zero_hi(0, NORETURN_RESULT);
        cs.last_recomp_block = None;
        return SENTINEL;
    }

    let preserved = spec
        .preserved_volatiles
        .and_then(|m| m.get(&target).copied())
        .unwrap_or(0);
    let effects = compute_stand_in_effects(
        &mem.values,
        number,
        sig,
        preserved,
        override_for_call(&cs.call_overrides, &cs.callee_overrides, number, target),
        &pointers,
        cs.entry_arg0,
        spec.field_offsets,
    );

    cpu.gpr[RAX] = effects.rax;
    cpu.write_xmm_low64_zero_hi(0, effects.xmm0);

    for position in 0..4 {
        if effects.preserved & INT_VOL_BITS[position] == 0 {
            cpu.gpr[WIN64_INT_ARGS[position]] = effects.garbage[position];
        }
    }
    cs.garbage = Some(effects.garbage);
    if let Some(poison) = effects.r10_poison {
        cpu.gpr[R10] = poison;
    }
    if let Some(poison) = effects.r11_poison {
        cpu.gpr[R11] = poison;
    }
    for (idx, poison) in effects.xmm_poisons.into_iter().enumerate() {
        if let Some(val) = poison {
            cpu.write_xmm_low64_zero_hi(idx + 1, val);
        }
    }

    for w in effects.mem_writes() {
        if w.in_stack {
            let len = stack_stand_in_write_len(w.addr, w.cap, mem.home_written);
            if len == 0 || !w.addr.checked_add(len as u64 - 1).is_some_and(on_stack) {
                continue;
            }
            mem.stand_in_write(w.addr, &w.bytes[..len], true);
        } else {
            mem.stand_in_write(w.addr, &w.bytes, false);
        }
    }
    if let Some((addr, value, len)) = effects.field_write {
        mem.stand_in_write(addr, &value[..len], false);
    }
    if let Some(buf) = trace
        && buf.call_returns.len() < TRACE_CALL_RETURN_LIMIT
    {
        buf.call_returns.push(effects.trace_return);
    }

    cpu.gpr[RSP] = rsp.wrapping_add(8);
    cs.last_recomp_block = None;
    returns_to
}
