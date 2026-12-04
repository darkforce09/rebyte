//! Post-run memory isolation: reverse undo replay, targeted TB invalidation, and zero-syscall TLB flush.

use super::super::hooks::lazy_pages::pages_of;
use super::memory_map::{HOT_STACK_LOW, PAGE, PHYS_LAZY_POOL, PHYS_STACK_POOL, SENTINEL};
use super::run_state::ZERO_HOT_STACK;
use super::vm::UnicornBackend;
use crate::engines::binary::recomp_link::{SCRATCH, SCRATCH_SIZE};

impl UnicornBackend {
    /// Restores all persistent memory mutated during the run, invalidates translations for any
    /// modified executable pages or fetched pool slots, zeroes the hot stack window, and flushes
    /// Unicorn's software TLB without executing `munmap` syscalls.
    pub(super) fn cleanup_run(&mut self) {
        if !self.emu.get_data().undo.is_empty() {
            let mut undo = std::mem::take(&mut self.emu.get_data_mut().undo);
            let mut exec_pages: Vec<u64> = Vec::new();
            for (address, slice) in undo.iter_rev() {
                let _ = self.emu.mem_write(address, slice);
                if !slice.is_empty() {
                    let (first_page, last_page) = pages_of(address, slice.len());
                    if first_page <= last_page {
                        let state = self.emu.get_data();
                        let mut page = first_page;
                        loop {
                            let is_exec = state
                                .orig
                                .section_of(page)
                                .is_some_and(|sec| sec.executable)
                                || (SCRATCH..SCRATCH + SCRATCH_SIZE).contains(&page)
                                || page == SENTINEL;
                            if is_exec && !exec_pages.contains(&page) {
                                exec_pages.push(page);
                            }
                            if page == last_page {
                                break;
                            }
                            let Some(next) = page.checked_add(PAGE) else {
                                break;
                            };
                            page = next;
                        }
                    }
                }
            }
            undo.clear();
            self.emu.get_data_mut().undo = undo;
            for page in exec_pages {
                if let Some(end) = page.checked_add(PAGE) {
                    let _ = self.emu.ctl_remove_cache(page, end);
                }
            }
        }

        // Invalidate physical pool TBs if this run fetched code from transient pool slots.
        let (fetched_lazy, lazy_len, fetched_stack, stack_pool_len, need_tb_flush) = {
            let state = self.emu.get_data();
            (
                state.fetched_lazy_pool,
                state.lazy.len(),
                state.fetched_stack_pool,
                state.stack_extra_v2p.len(),
                state.fetched >= state.fetched_limit,
            )
        };
        if need_tb_flush {
            let _ = self.emu.ctl_flush_tb();
            self.emu.get_data_mut().fetched = 0;
        } else {
            if fetched_lazy && lazy_len > 0 {
                let _ = self
                    .emu
                    .ctl_remove_cache(PHYS_LAZY_POOL, PHYS_LAZY_POOL + (lazy_len as u64) * PAGE);
            }
            if fetched_stack && stack_pool_len > 0 {
                let _ = self.emu.ctl_remove_cache(
                    PHYS_STACK_POOL,
                    PHYS_STACK_POOL + (stack_pool_len as u64) * PAGE,
                );
            }
        }

        let _ = self.emu.mem_write(HOT_STACK_LOW, &ZERO_HOT_STACK);

        // Unmap only rare >256 KiB overflow stack pages; normal extra stack and lazy pages live
        // in pre-mapped physical pools and tear down via one `ctl_flush_tlb()`.
        if !self.emu.get_data().stack_overflow_pages.is_empty() {
            let mut overflow = std::mem::take(&mut self.emu.get_data_mut().stack_overflow_pages);
            for page in overflow.drain(..) {
                let _ = self.emu.mem_unmap(page, PAGE);
            }
            self.emu.get_data_mut().stack_overflow_pages = overflow;
        }

        let had_virtual_remaps = {
            let state = self.emu.get_data();
            !state.lazy.is_empty() || !state.stack_extra_pages.is_empty()
        };
        if had_virtual_remaps {
            let _ = self.emu.ctl_flush_tlb();
        }

        let state = self.emu.get_data_mut();
        state.stack_extra_pages.clear();
        state.stack_extra_set.clear();
        state.stack_extra_v2p.clear();
        state.lazy.clear();
        state.lazy_pages.clear();
        state.lazy_v2p.clear();
        state.mapped.clear();
        state.parked.clear();
        state.fetched_lazy_pool = false;
        state.fetched_stack_pool = false;
        state.tlb_fault = None;
        state.writes_log.clear();
        if state.writes_log.capacity() > 16_384 {
            state.writes_log.shrink_to(4096);
        }
        state.undo.clear();
    }
}
