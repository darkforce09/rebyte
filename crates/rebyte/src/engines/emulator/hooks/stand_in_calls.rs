//! Stand-in call handling when execution branches outside the function under test,
//! delegating call semantics to `core/stand_in_logic.rs`.

use std::sync::Arc;

use unicorn_engine::{RegisterX86, Unicorn};

use super::super::core::memory_map::{INT_REGS, NORETURN_RESULT, SENTINEL, XMM_REGS};
use super::super::core::overrides::override_for_call;
use super::super::core::registers::{
    mem_read_u64, note_home_write, read_reg, read_vmem, read_xmm, stack_stand_in_write_len,
    write_vmem, write_xmm,
};
use super::super::core::run_result::TRACE_CALL_RETURN_LIMIT;
use super::super::core::run_state::RunState;
use super::super::core::stand_in_logic::{
    INT_VOL_BITS, StandInCallInputs, build_stand_in_call, compute_stand_in_effects,
    passed_signature,
};
use super::lazy_pages::{ensure_stack_pages, map_range, pages_of};
use crate::engines::binary::signature::SlotKind;

const VOL_XMM_REGS: [RegisterX86; 5] = [
    RegisterX86::XMM1,
    RegisterX86::XMM2,
    RegisterX86::XMM3,
    RegisterX86::XMM4,
    RegisterX86::XMM5,
];

/// A call (or tail jump) out of the function. The stack probe returns at once, unrecorded and
/// with every register as it was: the stack grows on demand here, so the real one would find
/// no guard page to touch. Every other target is answered.
pub(in crate::engines::emulator) fn leave(emu: &mut Unicorn<RunState>, target: u64) {
    if emu.get_data().probes.contains(&target) {
        let rsp = read_reg(emu, RegisterX86::RSP);
        return_to_caller(emu, rsp);
    } else {
        stand_in_call(emu, target);
    }
}

/// Pops the return address the call pushed and has the run go on there.
fn return_to_caller(emu: &mut Unicorn<RunState>, rsp: u64) {
    let returns_to = mem_read_u64(emu, rsp);
    let _ = emu.reg_write(RegisterX86::RSP, rsp.wrapping_add(8));
    let state = emu.get_data_mut();
    state.last_recomp_block = None;
    state.resume = Some(returns_to);
}

/// Writes `bytes` into non-stack memory at `address`, mapping pages and recording an undo entry
/// when overwriting non-lazy memory.
fn stand_in_write_non_stack(emu: &mut Unicorn<RunState>, address: u64, bytes: &[u8]) {
    if !map_range(emu, address, bytes.len()) {
        return;
    }
    let (first_page, last_page) = pages_of(address, bytes.len());
    let all_lazy = {
        let lazy = &emu.get_data().lazy_pages;
        lazy.contains(&first_page) && (first_page == last_page || lazy.contains(&last_page))
    };
    if !all_lazy {
        let mut old = [0u8; 24];
        let old_slice = &mut old[..bytes.len()];
        if read_vmem(emu, address, old_slice) {
            emu.get_data_mut().undo.push(address, old_slice);
        }
    }
    let _ = write_vmem(emu, address, bytes);
}

/// An ordinary call (or tail jump) out of the function: record it, answer it, return. A call to
/// a callee that never returns is recorded and ends the run.
fn stand_in_call(emu: &mut Unicorn<RunState>, target: u64) {
    let rsp = read_reg(emu, RegisterX86::RSP);
    let number = emu.get_data().calls.len();
    let signatures = Arc::clone(&emu.get_data().signatures);
    let returns_to = mem_read_u64(emu, rsp);
    let (garbage, indirect_stack_slots, last_recomp_block, call_sites, indirect_hint, entry_arg0) = {
        let state = emu.get_data();
        (
            state.garbage,
            state.indirect_stack_slots,
            state.last_recomp_block,
            state.call_sites.clone(),
            state
                .indirect_hints
                .get(number)
                .and_then(Option::as_ref)
                .cloned(),
            state.entry_arg0,
        )
    };
    let sig = passed_signature(
        signatures.get(&target),
        call_sites
            .as_deref()
            .and_then(|sites| sites.lookup(returns_to, last_recomp_block)),
        indirect_hint.as_ref().filter(|hint| hint.target == target),
    );
    let ints: [u64; 4] = std::array::from_fn(|index| read_reg(emu, INT_REGS[index]));
    // Skip heap-allocating `reg_read_long` for XMM0..3 on known integer-only direct callees.
    let need_xmms = match sig {
        Some(sig) => sig
            .slots
            .iter()
            .take(4)
            .any(|slot| slot.kind == SlotKind::Float),
        None => true,
    };
    let xmms: [u64; 4] = if need_xmms {
        std::array::from_fn(|index| read_xmm(emu, XMM_REGS[index]))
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
            garbage,
            indirect_stack_slots,
            call_sites: call_sites.as_deref(),
            last_recomp_block,
            indirect_hint: indirect_hint.as_ref(),
            entry_arg0,
        },
        |addr| mem_read_u64(emu, addr),
    );
    emu.get_data_mut().calls.push(call);

    if emu.get_data().noreturn.contains(&target) {
        let _ = emu.reg_write(RegisterX86::RAX, NORETURN_RESULT);
        write_xmm(emu, RegisterX86::XMM0, NORETURN_RESULT);
        let state = emu.get_data_mut();
        state.last_recomp_block = None;
        state.resume = Some(SENTINEL);
        return;
    }

    let effects = {
        let state = emu.get_data();
        let preserved = state.preserved_volatiles.get(&target).copied().unwrap_or(0);
        let call_override = override_for_call(
            &state.call_overrides,
            &state.callee_overrides,
            number,
            target,
        );
        compute_stand_in_effects(
            &state.values,
            number,
            sig,
            preserved,
            call_override,
            &pointers,
            entry_arg0,
            &state.field_offsets,
        )
    };

    let _ = emu.reg_write(RegisterX86::RAX, effects.rax);
    write_xmm(emu, RegisterX86::XMM0, effects.xmm0);

    for (position, register) in INT_REGS.iter().enumerate() {
        if effects.preserved & INT_VOL_BITS[position] == 0 {
            let _ = emu.reg_write(*register, effects.garbage[position]);
        }
    }
    emu.get_data_mut().garbage = Some(effects.garbage);
    if let Some(poison) = effects.r10_poison {
        let _ = emu.reg_write(RegisterX86::R10, poison);
    }
    if let Some(poison) = effects.r11_poison {
        let _ = emu.reg_write(RegisterX86::R11, poison);
    }
    for (register, poison) in VOL_XMM_REGS.into_iter().zip(effects.xmm_poisons) {
        if let Some(val) = poison {
            write_xmm(emu, register, val);
        }
    }

    for w in effects.mem_writes() {
        if w.in_stack {
            let len = stack_stand_in_write_len(w.addr, w.cap, emu.get_data().home_written);
            if len == 0 || !ensure_stack_pages(emu, w.addr, len) {
                continue;
            }
            let end = w.addr.wrapping_add(len as u64);
            note_home_write(&mut emu.get_data_mut().home_written, w.addr, end);
            let _ = write_vmem(emu, w.addr, &w.bytes[..len]);
        } else {
            stand_in_write_non_stack(emu, w.addr, &w.bytes);
        }
    }
    if let Some((address, value, len)) = effects.field_write {
        stand_in_write_non_stack(emu, address, &value[..len]);
    }
    if let Some(trace) = emu.get_data_mut().trace.as_mut()
        && trace.call_returns.len() < TRACE_CALL_RETURN_LIMIT
    {
        trace.call_returns.push(effects.trace_return);
    }

    let _ = emu.reg_write(RegisterX86::RSP, rsp.wrapping_add(8));
    let state = emu.get_data_mut();
    state.last_recomp_block = None;
    state.resume = Some(returns_to);
}
