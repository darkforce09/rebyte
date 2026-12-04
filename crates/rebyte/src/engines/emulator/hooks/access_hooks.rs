//! Unicorn memory-write, home-guard, trace-read, and basic-block hooks.

use unicorn_engine::unicorn_const::MemType;
use unicorn_engine::{RegisterX86, Unicorn};

use super::super::core::memory_map::{PAGE, PHYS_LAZY_POOL, PHYS_LAZY_SIZE, SENTINEL};
use super::super::core::registers::{
    mem_read_u64, note_home_write, on_stack, paddr_to_vaddr, read_reg,
};
use super::super::core::run_result::{
    ReadEvent, Status, TRACE_READ_LIMIT, TRACE_WRITE_LIMIT, WriteEvent,
};
use super::super::core::run_state::{RawWrite, RunState};
use super::lazy_pages::pages_of;
use super::stand_in_calls::leave;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::recomp_link::{SCRATCH, SCRATCH_SIZE};

/// Records writes overlapping the 32-byte Win64 caller home space (`[ENTRY_RSP+8..ENTRY_RSP+0x28)`).
pub(in crate::engines::emulator) fn on_home_write(
    emu: &mut Unicorn<RunState>,
    _kind: MemType,
    address: u64,
    size: usize,
    _value: i64,
) -> bool {
    if size > 0 {
        note_home_write(
            &mut emu.get_data_mut().home_written,
            address,
            address.wrapping_add(size as u64),
        );
    }
    true
}

/// Returns `true` when every page touched by `[address, address + size)` belongs to a
/// non-writable PE section (`.text` or `.rdata`), which maps without `Prot::WRITE` and faults
/// `WRITE_PROT` without mutating any bytes.
fn is_readonly_pe_section(orig: &OrigImage, address: u64, size: usize) -> bool {
    let (first_page, last_page) = pages_of(address, size);
    if first_page > last_page {
        return false;
    }
    let mut page = first_page;
    loop {
        let ro = orig.section_of(page).is_some_and(|sec| !sec.writable);
        if !ro {
            return false;
        }
        if page == last_page {
            break;
        }
        let Some(next) = page.checked_add(PAGE) else {
            return false;
        };
        page = next;
    }
    true
}

/// Records non-stack writes into `writes_log` (translating `PHYS_LAZY_POOL` physical addresses
/// back to guest virtual addresses in O(1)) and saves original bytes into `undo` for persistent
/// writable regions (`FAKE`, `SENTINEL`, or explicitly writable PE sections).
pub(in crate::engines::emulator) fn on_write(
    emu: &mut Unicorn<RunState>,
    _kind: MemType,
    paddr: u64,
    size: usize,
    value: i64,
) -> bool {
    let in_lazy_pool = (PHYS_LAZY_POOL..PHYS_LAZY_POOL + PHYS_LAZY_SIZE).contains(&paddr);
    let address = if in_lazy_pool {
        let slot = ((paddr - PHYS_LAZY_POOL) >> 12) as usize;
        emu.get_data().lazy_slot_vaddr[slot] | (paddr & (PAGE - 1))
    } else {
        if size > 0 {
            let needs_undo = {
                let state = emu.get_data();
                let in_scratch = paddr
                    .checked_add(size as u64)
                    .is_some_and(|end| paddr >= SCRATCH && end <= SCRATCH + SCRATCH_SIZE);
                let in_ro_pe = !in_scratch && is_readonly_pe_section(&state.orig, paddr, size);
                !in_scratch && !in_ro_pe
            };
            if needs_undo {
                let mut small = [0u8; 64];
                let mut big;
                let old: &mut [u8] = if size <= small.len() {
                    &mut small[..size]
                } else {
                    big = vec![0u8; size];
                    &mut big
                };
                if emu.mem_read(paddr, old).is_ok() {
                    emu.get_data_mut().undo.push(paddr, old);
                }
            }
        }
        paddr
    };
    let state = emu.get_data_mut();
    let raw_val = value as u64;
    if let Some(trace) = state.trace.as_mut() {
        if trace.writes.len() < TRACE_WRITE_LIMIT {
            trace.writes.push(WriteEvent {
                after_calls: state.calls.len(),
                address,
                size,
                value: raw_val,
            });
        }
        for index in 0..size {
            trace
                .written_addrs
                .insert(address.wrapping_add(index as u64));
        }
    }
    state.writes_log.push(RawWrite {
        address,
        size: u16::try_from(size).unwrap_or(u16::MAX),
        value: raw_val,
    });
    true
}

/// Captures initial non-stack memory reads during [`Emulator::run_traced`] only.
pub(in crate::engines::emulator) fn on_read_trace(
    emu: &mut Unicorn<RunState>,
    _kind: MemType,
    paddr: u64,
    size: usize,
    _value: i64,
) -> bool {
    if size == 0 || size > 8 {
        return true;
    }
    let address = paddr_to_vaddr(emu.get_data(), paddr);
    if on_stack(address) {
        return true;
    }
    let should_read = {
        let state = emu.get_data();
        let Some(trace) = state.trace.as_ref() else {
            return true;
        };
        if trace.written_addrs.contains(&address) {
            return true;
        }
        if (state.low..state.high).contains(&address)
            || state.extra.iter().any(|(a, b)| (*a..*b).contains(&address))
        {
            return true;
        }
        trace.reads.len() < TRACE_READ_LIMIT && !trace.reads_seen.contains(&(address, size))
    };
    if !should_read {
        return true;
    }
    let mut buf = [0u8; 8];
    if emu.mem_read(paddr, &mut buf[..size]).is_ok() {
        let value = u64::from_le_bytes(buf);
        if let Some(trace) = emu.get_data_mut().trace.as_mut()
            && trace.reads.len() < TRACE_READ_LIMIT
            && trace.reads_seen.insert((address, size))
        {
            trace.reads.push(ReadEvent {
                address,
                size,
                value,
            });
        }
    }
    true
}

pub(in crate::engines::emulator) fn on_block(emu: &mut Unicorn<RunState>, address: u64, size: u32) {
    let (inside, extra, indirect_site) = {
        let state = emu.get_data();
        let inside = (state.low..state.high).contains(&address);
        let extra = state.extra.iter().any(|(a, b)| (*a..*b).contains(&address));
        let indirect_site = if extra {
            match (state.call_sites.as_ref(), state.last_recomp_block) {
                (Some(cs), Some((blk_start, blk_len))) => {
                    cs.indirect_site_in_block(blk_start, blk_len)
                }
                _ => (None, false),
            }
        } else {
            (None, false)
        };
        (inside, extra, indirect_site)
    };
    let indirect_reentry = if indirect_site.1 {
        true
    } else if let Some(expected_ret) = indirect_site.0 {
        let rsp = read_reg(emu, RegisterX86::RSP);
        mem_read_u64(emu, rsp) == expected_ret
    } else {
        false
    };
    if (inside || extra) && !indirect_reentry {
        let over = {
            let state = emu.get_data_mut();
            state.count += 1;
            if extra {
                state.last_recomp_block = Some((address, size));
            }
            if inside && state.need_coverage {
                let off = (address - state.low) as usize;
                if let Some(slot) = state.covered_max.get_mut(off) {
                    if size > *slot {
                        if *slot == 0 {
                            state.covered_dirty.push(off);
                        }
                        *slot = size;
                    }
                } else {
                    state.covered_overflow.insert((address - state.low, size));
                }
            }
            state.count > state.block_limit
        };
        if over {
            emu.get_data_mut().status = Status::Hang;
            let _ = emu.emu_stop();
        }
        return;
    }
    if address == SENTINEL {
        emu.get_data_mut().status = Status::Ok;
        let _ = emu.emu_stop();
        return;
    }
    if emu.get_data().calls.len() >= 100_000 {
        emu.get_data_mut().status = Status::Hang;
        let _ = emu.emu_stop();
        return;
    }
    leave(emu, address);
    let _ = emu.emu_stop();
}
