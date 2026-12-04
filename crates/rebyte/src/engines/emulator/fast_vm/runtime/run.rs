//! Monomorphized pure-Rust `FastVM` execution loop, coverage tracking, and fault handling.

use std::collections::HashSet;
use std::sync::Arc;

use super::super::decode::ir::{
    CompiledCode, CompiledProgram, FastInsn, Op, OpGroup, Operand, TARGET_OUTSIDE,
};
use super::super::exec::exec_bit::exec_int_ext;
use super::super::exec::exec_int::{ExecError, exec_int_core, pop_u64, push_u64, read_int_op};
use super::super::exec::exec_sse::exec_sse_fp;
use super::super::exec::exec_sse_int::exec_sse_int;
use super::checkpoints::{
    BLOCK_CHECKPOINT_STRIDE, record_back_edge, record_checkpoint, record_hang, track_loop_reg,
};
use super::cpu::{CpuState, RAX, RCX, RSP};
use super::memory::FastMemory;
use super::setup::{drain_covered, resolve_program, setup_fast_run};
use super::stand_in::{CallState, leave_fast};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::recomp_link::LinkedRecomp;
use crate::engines::emulator::core::memory_map::{BLOCK_LIMIT, SENTINEL, unserved};
use crate::engines::emulator::core::run_result::{
    InputArg, Run, RunSpec, Status, TRACE_STEP_LIMIT,
};
use crate::engines::emulator::core::run_state::TraceBuffer;

/// Outcome of attempting one seeded run on [`FastVm`].
#[allow(clippy::large_enum_variant)] // avoids heap-boxing `Run` on every hot seed return
pub(in crate::engines::emulator) enum FastOutcome {
    Done(Run, Option<(Vec<InputArg>, TraceBuffer)>),
    Fallback,
}

type CachedRecompProgram = (Vec<(u64, u64)>, Arc<CompiledProgram>);

enum StepNext {
    Fallthrough,
    Branch(u64, u32),
    Stop(Status, String),
    Fallback(&'static str),
}

/// Reusable pure-Rust x86-64 virtual machine (~40 KiB baseline footprint, zero syscalls).
pub(in crate::engines::emulator) struct FastVm {
    cpu: CpuState,
    mem: FastMemory,
    call_state: CallState,
    covered_max: Vec<u32>,
    covered_dirty: Vec<usize>,
    covered_overflow: HashSet<(u64, u32)>,
    pub(in crate::engines::emulator::fast_vm) block_limit: u64,
    last_orig_prog: Option<(u64, u64, u64, Arc<CompiledProgram>)>,
    last_recomp_prog: Option<CachedRecompProgram>,
    /// How many executed instructions a traced run records.
    pub(super) trace_step_limit: usize,
}

impl FastVm {
    pub(in crate::engines::emulator) fn new(orig: Arc<OrigImage>, linked: &LinkedRecomp) -> Self {
        Self {
            cpu: CpuState::default(),
            mem: FastMemory::new(orig, linked),
            call_state: CallState::default(),
            covered_max: Vec::new(),
            covered_dirty: Vec::new(),
            covered_overflow: HashSet::new(),
            block_limit: BLOCK_LIMIT,
            last_orig_prog: None,
            last_recomp_prog: None,
            trace_step_limit: TRACE_STEP_LIMIT,
        }
    }

    pub(in crate::engines::emulator) fn reload_linked(&mut self, linked: &LinkedRecomp) {
        self.block_limit = BLOCK_LIMIT;
        self.mem.reload_linked(linked);
        self.last_recomp_prog = None;
    }

    pub(in crate::engines::emulator) fn set_lazy_limit(&mut self, limit: usize) {
        self.mem.lazy_limit = limit;
    }

    #[cfg(test)]
    pub(in crate::engines::emulator) fn is_clean(&self) -> bool {
        self.mem.is_clean()
    }

    #[cfg(test)]
    pub(in crate::engines::emulator) fn read_scratch_slice(&self, addr: u64, out: &mut [u8]) {
        self.mem.read_scratch_slice(addr, out);
    }

    pub(in crate::engines::emulator) fn execute(
        &mut self,
        spec: &RunSpec<'_>,
        capture_trace: bool,
    ) -> FastOutcome {
        let program = resolve_program(
            &self.mem,
            &mut self.last_orig_prog,
            &mut self.last_recomp_prog,
            spec,
        );
        let CompiledProgram::Ready(code) = program.as_ref() else {
            return FastOutcome::Fallback;
        };

        let inputs = setup_fast_run(
            &mut self.cpu,
            &mut self.mem,
            &mut self.call_state,
            &mut self.covered_max,
            &mut self.covered_dirty,
            &mut self.covered_overflow,
            spec,
            capture_trace,
        );
        let step_limit = self.trace_step_limit;
        let mut trace_buf = capture_trace.then(|| TraceBuffer::with_step_limit(step_limit));
        let outcome = match (spec.need_coverage, capture_trace) {
            (false, false) => self.exec_loop::<false, false>(code, spec, None),
            (true, false) => self.exec_loop::<true, false>(code, spec, None),
            (false, true) => self.exec_loop::<false, true>(code, spec, trace_buf.as_mut()),
            (true, true) => self.exec_loop::<true, true>(code, spec, trace_buf.as_mut()),
        };

        let out = match outcome {
            Ok((status, fault)) => {
                let covered = drain_covered(
                    spec.need_coverage,
                    &mut self.covered_max,
                    &mut self.covered_dirty,
                    &mut self.covered_overflow,
                );
                let writes = self.mem.take_write_map(status == Status::Hang);
                let run = Run {
                    status,
                    fault,
                    calls: std::mem::take(&mut self.call_state.calls),
                    writes,
                    covered,
                    rax: self.cpu.gpr[RAX],
                    xmm0: self.cpu.read_xmm_low64(0),
                };
                FastOutcome::Done(run, trace_buf.map(|buf| (inputs, buf)))
            }
            Err(_reason) => {
                let _ = drain_covered(
                    false,
                    &mut self.covered_max,
                    &mut self.covered_dirty,
                    &mut self.covered_overflow,
                );
                self.call_state.calls.clear();
                FastOutcome::Fallback
            }
        };

        self.mem.reset_run();
        out
    }

    fn exec_loop<const NEED_COV: bool, const TRACED: bool>(
        &mut self,
        code: &CompiledCode,
        spec: &RunSpec<'_>,
        mut trace: Option<&mut TraceBuffer>,
    ) -> Result<(Status, String), &'static str> {
        let mut pc = spec.entry;
        let mut hint_idx = TARGET_OUTSIDE;
        let mut block_count = 0u64;
        let block_limit = self.block_limit;
        let has_extra = !spec.extra.is_empty();
        let mut last_loop_reg = u8::MAX;
        let mut last_loop_val = 0u64;

        loop {
            if pc == SENTINEL {
                return Ok((Status::Ok, String::new()));
            }
            let inside = pc >= spec.low && pc < spec.high;
            let in_extra = has_extra && spec.extra.iter().any(|&(a, b)| pc >= a && pc < b);
            let indirect_reentry = if in_extra {
                match (spec.call_sites, self.call_state.last_recomp_block) {
                    (Some(sites), Some((blk_start, blk_len))) => {
                        let (ret_va, is_tail) = sites.indirect_site_in_block(blk_start, blk_len);
                        is_tail
                            || ret_va.is_some_and(|exp| {
                                self.mem.read_u64_lossy(self.cpu.gpr[RSP]) == exp
                            })
                    }
                    _ => false,
                }
            } else {
                false
            };

            if !(inside || in_extra) || indirect_reentry {
                if unserved(pc) {
                    return Ok((Status::Fault, format!("FETCH_UNMAPPED at {pc:#x}")));
                }
                let fetch_ok = self.mem.touch_external_fetch(pc);
                if self.call_state.calls.len() >= 100_000 {
                    if !fetch_ok {
                        return Ok((Status::Fault, format!("FETCH_UNMAPPED at {pc:#x}")));
                    }
                    if TRACED {
                        record_hang(
                            self.cpu.rip,
                            self.call_state.calls.len(),
                            block_count,
                            &self.cpu,
                            trace.as_deref_mut(),
                        );
                    }
                    return Ok((Status::Hang, String::new()));
                }
                let prev_calls = self.call_state.calls.len();
                let call_site_va = self.cpu.rip;
                pc = leave_fast(
                    &mut self.cpu,
                    &mut self.mem,
                    spec,
                    &mut self.call_state,
                    trace.as_deref_mut(),
                    pc,
                );
                if TRACED
                    && self.call_state.calls.len() > prev_calls
                    && let Some(buf) = trace.as_deref_mut()
                {
                    record_checkpoint(
                        call_site_va,
                        self.call_state.calls.len(),
                        block_count,
                        &self.cpu,
                        buf,
                    );
                }
                hint_idx = TARGET_OUTSIDE;
                continue;
            }

            let mut idx = if hint_idx != TARGET_OUTSIDE {
                hint_idx as usize
            } else {
                let Some(found) = code.index_of(pc) else {
                    return Err("unaligned pc");
                };
                found
            };
            let blk_bytes = code.insns[idx].block_bytes;
            block_count += 1;
            if in_extra {
                self.call_state.last_recomp_block = Some((pc, blk_bytes));
            }
            if NEED_COV && inside {
                let off = (pc - spec.low) as usize;
                if let Some(slot) = self.covered_max.get_mut(off) {
                    if blk_bytes > *slot {
                        if *slot == 0 {
                            self.covered_dirty.push(off);
                        }
                        *slot = blk_bytes;
                    }
                } else {
                    self.covered_overflow.insert((pc - spec.low, blk_bytes));
                }
            }
            if block_count > block_limit {
                if TRACED {
                    record_hang(
                        pc,
                        self.call_state.calls.len(),
                        block_count,
                        &self.cpu,
                        trace.as_deref_mut(),
                    );
                }
                return Ok((Status::Hang, String::new()));
            }
            if TRACED
                && block_count.is_multiple_of(BLOCK_CHECKPOINT_STRIDE)
                && let Some(buf) = trace.as_deref_mut()
            {
                record_checkpoint(pc, self.call_state.calls.len(), block_count, &self.cpu, buf);
            }

            loop {
                let insn = &code.insns[idx];
                self.cpu.rip = insn.va;
                if TRACED && let Some(buf) = trace.as_deref_mut() {
                    super::dataflow::record_trace_step(
                        insn,
                        &self.cpu,
                        self.call_state.calls.len(),
                        buf,
                    );
                    track_loop_reg(insn, &self.cpu, &mut last_loop_reg, &mut last_loop_val);
                }
                let next_va = insn.va.wrapping_add(u64::from(insn.len));
                let fall_idx = if idx + 1 < code.insns.len() && code.insns[idx + 1].va == next_va {
                    (idx + 1) as u32
                } else {
                    TARGET_OUTSIDE
                };
                match self.exec_insn::<TRACED>(insn, next_va, fall_idx, trace.as_deref_mut()) {
                    StepNext::Fallthrough => {
                        if fall_idx == TARGET_OUTSIDE {
                            pc = next_va;
                            hint_idx = fall_idx;
                            break;
                        }
                        idx += 1;
                    }
                    StepNext::Branch(target_va, target_idx) => {
                        if TRACED
                            && target_va <= insn.va
                            && matches!(
                                insn.op,
                                Op::JmpDirect
                                    | Op::Jcc(_)
                                    | Op::Jrcxz
                                    | Op::Loop
                                    | Op::Loope
                                    | Op::Loopne
                            )
                            && let Some(buf) = trace.as_deref_mut()
                        {
                            record_back_edge(
                                insn.va,
                                target_va,
                                self.call_state.calls.len(),
                                block_count,
                                &self.cpu,
                                last_loop_reg,
                                last_loop_val,
                                buf,
                            );
                        }
                        pc = target_va;
                        hint_idx = target_idx;
                        break;
                    }
                    StepNext::Stop(status, fault) => return Ok((status, fault)),
                    StepNext::Fallback(reason) => return Err(reason),
                }
            }
        }
    }

    #[inline]
    fn exec_insn<const TRACED: bool>(
        &mut self,
        insn: &FastInsn,
        next_va: u64,
        fall_idx: u32,
        mut trace: Option<&mut TraceBuffer>,
    ) -> StepNext {
        let calls_len = self.call_state.calls.len();
        match insn.group {
            OpGroup::IntCore => {
                match exec_int_core::<TRACED>(insn, &mut self.cpu, &mut self.mem, calls_len, trace)
                {
                    Ok(()) => StepNext::Fallthrough,
                    Err(e) => map_exec_err(e, insn.va),
                }
            }
            OpGroup::IntExt => {
                match exec_int_ext::<TRACED>(insn, &mut self.cpu, &mut self.mem, calls_len, trace) {
                    Ok(()) => StepNext::Fallthrough,
                    Err(e) => map_exec_err(e, insn.va),
                }
            }
            OpGroup::SseFp => {
                match exec_sse_fp::<TRACED>(insn, &mut self.cpu, &mut self.mem, calls_len, trace) {
                    Ok(()) => StepNext::Fallthrough,
                    Err(e) => map_exec_err(e, insn.va),
                }
            }
            OpGroup::SseInt => {
                match exec_sse_int::<TRACED>(insn, &mut self.cpu, &mut self.mem, calls_len, trace) {
                    Ok(()) => StepNext::Fallthrough,
                    Err(e) => map_exec_err(e, insn.va),
                }
            }
            OpGroup::Control => match insn.op {
                Op::JmpDirect => {
                    let Operand::Imm(t) = insn.dst else {
                        return StepNext::Fallback("jmp direct");
                    };
                    StepNext::Branch(t, insn.target_idx)
                }
                Op::JmpIndirect => {
                    match read_int_op::<TRACED>(&self.cpu, &mut self.mem, trace, insn.dst) {
                        Ok((t, _)) => StepNext::Branch(t, TARGET_OUTSIDE),
                        Err(e) => map_exec_err(e, insn.va),
                    }
                }
                Op::Jcc(cc) => {
                    if self.cpu.flags.eval_cc(cc) {
                        let Operand::Imm(t) = insn.dst else {
                            return StepNext::Fallback("jcc");
                        };
                        StepNext::Branch(t, insn.target_idx)
                    } else {
                        StepNext::Branch(next_va, fall_idx)
                    }
                }
                Op::Jrcxz => {
                    let cnt = if insn.aux == 4 {
                        self.cpu.read_gpr(RCX as u8, 4)
                    } else {
                        self.cpu.gpr[RCX]
                    };
                    if cnt == 0 {
                        let Operand::Imm(t) = insn.dst else {
                            return StepNext::Fallback("jrcxz");
                        };
                        StepNext::Branch(t, insn.target_idx)
                    } else {
                        StepNext::Branch(next_va, fall_idx)
                    }
                }
                Op::Loop | Op::Loope | Op::Loopne => {
                    self.cpu.gpr[RCX] = self.cpu.gpr[RCX].wrapping_sub(1);
                    let taken = self.cpu.gpr[RCX] != 0
                        && match insn.op {
                            Op::Loop => true,
                            Op::Loope => self.cpu.flags.zf(),
                            Op::Loopne => !self.cpu.flags.zf(),
                            _ => unreachable!(),
                        };
                    if taken {
                        let Operand::Imm(t) = insn.dst else {
                            return StepNext::Fallback("loop");
                        };
                        StepNext::Branch(t, insn.target_idx)
                    } else {
                        StepNext::Branch(next_va, fall_idx)
                    }
                }
                Op::CallDirect => {
                    let Operand::Imm(t) = insn.dst else {
                        return StepNext::Fallback("call direct");
                    };
                    if let Err(e) =
                        push_u64::<TRACED>(&mut self.cpu, &mut self.mem, calls_len, trace, next_va)
                    {
                        return map_exec_err(e, insn.va);
                    }
                    StepNext::Branch(t, insn.target_idx)
                }
                Op::CallIndirect => {
                    let target = match read_int_op::<TRACED>(
                        &self.cpu,
                        &mut self.mem,
                        trace.as_deref_mut(),
                        insn.dst,
                    ) {
                        Ok((t, _)) => t,
                        Err(e) => return map_exec_err(e, insn.va),
                    };
                    if let Err(e) =
                        push_u64::<TRACED>(&mut self.cpu, &mut self.mem, calls_len, trace, next_va)
                    {
                        return map_exec_err(e, insn.va);
                    }
                    StepNext::Branch(target, TARGET_OUTSIDE)
                }
                Op::Ret => {
                    let target = match pop_u64::<TRACED>(&mut self.cpu, &mut self.mem, trace) {
                        Ok(t) => t,
                        Err(e) => return map_exec_err(e, insn.va),
                    };
                    if let Operand::Imm(imm) = insn.dst {
                        self.cpu.gpr[RSP] = self.cpu.gpr[RSP].wrapping_add(imm);
                    }
                    StepNext::Branch(target, TARGET_OUTSIDE)
                }
                Op::Int3 => StepNext::Stop(Status::Fault, format!("EXCEPTION at {:#x}", insn.va)),
                Op::Ud2 => StepNext::Stop(Status::Fault, format!("INSN_INVALID at {:#x}", insn.va)),
                _ => unreachable!(),
            },
        }
    }
}

#[inline]
fn map_exec_err(err: ExecError, va: u64) -> StepNext {
    match err {
        ExecError::Mem(m) => {
            StepNext::Stop(Status::Fault, format!("{} at {va:#x}", m.fault_label()))
        }
        ExecError::Exception => StepNext::Stop(Status::Fault, format!("EXCEPTION at {va:#x}")),
        ExecError::Fallback(reason) => StepNext::Fallback(reason),
    }
}
