//! Single seeded run execution: Unicorn resume loop and result materialization.

use std::collections::HashSet;

use unicorn_engine::RegisterX86;
use unicorn_engine::unicorn_const::{HookType, uc_error};

use super::super::hooks::access_hooks::on_read_trace;
use super::super::hooks::stand_in_calls::leave;
use super::fast_hash::WriteMap;
use super::memory_map::unserved;
use super::registers::{read_reg, read_xmm};
use super::run_result::{InputArg, Run, RunSpec, Status};
use super::run_state::TraceBuffer;
use super::vm::UnicornBackend;

impl UnicornBackend {
    pub(super) fn run_inner(
        &mut self,
        spec: &RunSpec<'_>,
        capture_trace: bool,
    ) -> (Run, Option<(Vec<InputArg>, TraceBuffer)>) {
        let inputs = self.setup_run(spec, capture_trace);
        let read_hook = if capture_trace {
            self.emu
                .add_mem_hook(HookType::MEM_READ, 1, 0, on_read_trace)
                .ok()
        } else {
            None
        };

        self.emu.get_data_mut().resume = Some(spec.entry);
        while let Some(begin) = self.emu.get_data_mut().resume.take() {
            match self.emu.emu_start(begin, 0, 0, 0) {
                Ok(()) => {
                    if matches!(self.emu.get_data().status, Status::Ok | Status::Hang) {
                        break;
                    }
                }
                Err(raw_error) => {
                    let error = if raw_error == uc_error::EXCEPTION {
                        self.emu
                            .get_data_mut()
                            .tlb_fault
                            .take()
                            .unwrap_or(raw_error)
                    } else {
                        self.emu.get_data_mut().tlb_fault = None;
                        raw_error
                    };
                    let at = self.emu.pc_read().unwrap_or(0);
                    let (inside, calls) = {
                        let state = self.emu.get_data();
                        (
                            (state.low..state.high).contains(&at)
                                || state.extra.iter().any(|(a, b)| (*a..*b).contains(&at)),
                            state.calls.len(),
                        )
                    };
                    if matches!(error, uc_error::FETCH_UNMAPPED | uc_error::FETCH_PROT)
                        && !inside
                        && !unserved(at)
                    {
                        if calls >= 100_000 {
                            if error == uc_error::FETCH_PROT {
                                self.emu.get_data_mut().status = Status::Hang;
                                break;
                            }
                        } else {
                            // A call through a pointer that is not code: still a call.
                            leave(&mut self.emu, at);
                            continue;
                        }
                    }
                    let state = self.emu.get_data_mut();
                    state.fault = format!("{error:?} at {at:#x}");
                    state.status = Status::Fault;
                    break;
                }
            }
        }

        if let Some(hook) = read_hook {
            let _ = self.emu.remove_hook(hook);
        }

        let rax = read_reg(&self.emu, RegisterX86::RAX);
        let xmm0 = read_xmm(&self.emu, RegisterX86::XMM0);
        let (result, trace_buf) = {
            let state = self.emu.get_data_mut();
            let covered = if state.need_coverage
                && (!state.covered_dirty.is_empty() || !state.covered_overflow.is_empty())
            {
                let mut covered = HashSet::with_capacity(
                    state.covered_dirty.len() + state.covered_overflow.len(),
                );
                for off in state.covered_dirty.drain(..) {
                    let sz = state.covered_max[off];
                    state.covered_max[off] = 0;
                    if sz > 0 {
                        covered.insert((off as u64, sz));
                    }
                }
                for entry in state.covered_overflow.drain() {
                    covered.insert(entry);
                }
                covered
            } else {
                HashSet::new()
            };
            let writes = if state.writes_log.is_empty() || state.status == Status::Hang {
                state.writes_log.clear();
                WriteMap::default()
            } else {
                WriteMap::from_raw_entries(
                    state
                        .writes_log
                        .drain(..)
                        .map(|entry| (entry.address, usize::from(entry.size), entry.value)),
                )
            };
            let run = Run {
                status: state.status,
                fault: std::mem::take(&mut state.fault),
                calls: std::mem::take(&mut state.calls),
                writes,
                covered,
                rax,
                xmm0,
            };
            (run, state.trace.take())
        };

        self.cleanup_run();
        (result, trace_buf.map(|buf| (inputs, buf)))
    }
}
