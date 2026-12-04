//! Zero-syscall `UC_TLB_VIRTUAL` page resolution and deterministic lazy page filling.

use unicorn_engine::Unicorn;
use unicorn_engine::unicorn_const::{MemType, Prot, TlbEntry, uc_error};

use super::super::core::memory_map::{
    ADDR_MASK_52, EXTRA_STACK_POOL_PAGES, LAZY_PAGE_LIMIT, PAGE, PHYS_LAZY_POOL, PHYS_STACK_POOL,
    SENTINEL, fill_fixed_tls_slice, in_hot_stack, range_unserved, unserved,
};
use super::super::core::registers::on_stack;
use super::super::core::run_state::{PAGE_CACHE_LIMIT, RunState, ZERO_PAGE};
use crate::engines::binary::recomp_link::{FAKE, FAKE_SIZE, SCRATCH, SCRATCH_SIZE};

/// Granularity for lazy read-only PE section mapping (256 KiB clamped to each PE section).
/// Keeps per-emulator PE RSS small while bounding QEMU `MemoryRegion` count.
const PE_CHUNK_SIZE: u64 = 64 * PAGE;

/// Maps the aligned read-only PE chunk containing `page` if `page` lies in a non-writable PE
/// section. Returns `Some((ok, executable))` if `page` lies in a non-writable PE section, or
/// `None` otherwise.
fn try_map_ro_pe_chunk(emu: &mut Unicorn<RunState>, page: u64) -> Option<(bool, bool)> {
    let (sec_start, sec_end, executable) = {
        let sec = emu
            .get_data()
            .orig
            .section_of(page)
            .filter(|sec| !sec.writable)?;
        let start = sec.start & !(PAGE - 1);
        let end = (sec.start.saturating_add(sec.size).saturating_add(PAGE - 1)) & !(PAGE - 1);
        (start, end, sec.executable)
    };
    let aligned_start = page & !(PE_CHUNK_SIZE - 1);
    let chunk_start = aligned_start.max(sec_start);
    let chunk_end = aligned_start.saturating_add(PE_CHUNK_SIZE).min(sec_end);
    if chunk_end <= chunk_start {
        return Some((false, executable));
    }
    if emu.get_data().pe_pages.contains(&chunk_start) {
        return Some((true, executable));
    }
    let prot = if executable {
        Prot::READ | Prot::EXEC
    } else {
        Prot::READ
    };
    let chunk_len = (chunk_end - chunk_start) as usize;
    if emu.mem_map(chunk_start, chunk_len as u64, prot).is_err() {
        return Some((false, executable));
    }
    let mut fill = vec![0u8; chunk_len];
    emu.get_data().orig.read_into(chunk_start, &mut fill);
    let _ = emu.mem_write(chunk_start, &fill);
    emu.get_data_mut().pe_pages.insert(chunk_start);
    Some((true, executable))
}

pub(in crate::engines::emulator) fn zero_range(
    emu: &mut Unicorn<RunState>,
    mut address: u64,
    mut len: usize,
) {
    while len > 0 {
        let chunk = len.min(ZERO_PAGE.len());
        let _ = emu.mem_write(address, &ZERO_PAGE[..chunk]);
        address += chunk as u64;
        len -= chunk;
    }
}

/// The first and the last page of a range.
#[inline]
pub(in crate::engines::emulator) fn pages_of(address: u64, size: usize) -> (u64, u64) {
    (
        address & !(PAGE - 1),
        address.wrapping_add(size.max(1) as u64).wrapping_sub(1) & !(PAGE - 1),
    )
}

#[inline]
fn fault_for_unmapped(kind: MemType) -> uc_error {
    match kind {
        MemType::READ | MemType::READ_UNMAPPED => uc_error::READ_UNMAPPED,
        MemType::WRITE | MemType::WRITE_UNMAPPED => uc_error::WRITE_UNMAPPED,
        MemType::FETCH | MemType::FETCH_UNMAPPED => uc_error::FETCH_UNMAPPED,
        _ => uc_error::EXCEPTION,
    }
}

/// Assigns or retrieves a physical backing page inside `PHYS_LAZY_POOL` for virtual `page`,
/// enforcing `lazy_limit` with zero `mmap`/`munmap` syscalls.
fn ensure_lazy_page_paddr(emu: &mut Unicorn<RunState>, page: u64) -> Option<u64> {
    let page = page & ADDR_MASK_52;
    if let Some(&slot) = emu.get_data().lazy_v2p.get(&page) {
        return Some(PHYS_LAZY_POOL + u64::from(slot) * PAGE);
    }
    let (slot, limit) = {
        let state = emu.get_data();
        (state.lazy.len(), state.lazy_limit.min(LAZY_PAGE_LIMIT))
    };
    if slot >= limit {
        return None;
    }
    let paddr = PHYS_LAZY_POOL + (slot as u64) * PAGE;
    let mut fill = [0u8; PAGE as usize];
    let bypass_cache = emu.get_data().overrides_active;
    if !bypass_cache && let Some(bytes) = emu.get_data().page_cache.get(&page) {
        fill.copy_from_slice(bytes.as_slice());
    } else {
        {
            let state = emu.get_data();
            if !fill_fixed_tls_slice(page, &mut fill) {
                if state.orig.section_of(page).is_some() && state.values.real_globals {
                    state.orig.read_into(page, &mut fill);
                } else {
                    state.values.fill_slice(page, &mut fill);
                }
            }
            if !state.mem_overrides.is_empty() {
                let page_end = page.saturating_add(PAGE);
                for (ov_addr, ov_bytes) in &state.mem_overrides {
                    let ov_end = ov_addr.saturating_add(ov_bytes.len() as u64);
                    if *ov_addr < page_end && ov_end > page {
                        let lo = (*ov_addr).max(page);
                        let hi = ov_end.min(page_end);
                        let dst_off = (lo - page) as usize;
                        let src_off = (lo - *ov_addr) as usize;
                        let len = (hi - lo) as usize;
                        fill[dst_off..dst_off + len]
                            .copy_from_slice(&ov_bytes[src_off..src_off + len]);
                    }
                }
            }
        }
        if !bypass_cache {
            let state = emu.get_data_mut();
            if state.page_cache.len() < PAGE_CACHE_LIMIT {
                state.page_cache.insert(page, Box::new(fill));
            }
        }
    }
    if emu.mem_write(paddr, &fill).is_err() {
        return None;
    }
    let state = emu.get_data_mut();
    state.lazy.push(page);
    state.lazy_pages.insert(page);
    state.lazy_v2p.insert(page, slot as u16);
    state.lazy_slot_vaddr[slot] = page;
    Some(paddr)
}

/// Assigns or retrieves a zero-initialized physical backing page for a transient extra stack page
/// outside the 20 KiB hot stack window (using `PHYS_STACK_POOL` with zero syscalls up to 256 KiB).
fn ensure_extra_stack_paddr(emu: &mut Unicorn<RunState>, page: u64) -> Option<u64> {
    if in_hot_stack(page) {
        return Some(page);
    }
    if let Some(&slot) = emu.get_data().stack_extra_v2p.get(&page) {
        return Some(PHYS_STACK_POOL + u64::from(slot) * PAGE);
    }
    if emu.get_data().stack_extra_set.contains(&page) {
        return Some(page);
    }
    let used_pool = emu.get_data().stack_extra_v2p.len();
    if used_pool < EXTRA_STACK_POOL_PAGES {
        let paddr = PHYS_STACK_POOL + (used_pool as u64) * PAGE;
        if emu.mem_write(paddr, &ZERO_PAGE).is_err() {
            return None;
        }
        let state = emu.get_data_mut();
        state.stack_extra_pages.push(page);
        state.stack_extra_set.insert(page);
        state.stack_extra_v2p.insert(page, used_pool as u16);
        state.stack_slot_vaddr[used_pool] = page;
        Some(paddr)
    } else {
        if emu.mem_map(page, PAGE, Prot::ALL).is_err() {
            return None;
        }
        let state = emu.get_data_mut();
        state.stack_extra_pages.push(page);
        state.stack_extra_set.insert(page);
        state.stack_overflow_pages.push(page);
        Some(page)
    }
}

/// `UC_TLB_VIRTUAL` software TLB miss handler: resolves every guest virtual page to either an
/// identity-mapped fixed region (`SCRATCH`, `FAKE`, `SENTINEL`, `HOT_STACK`, RO PE chunks) or a
/// zero-syscall slot inside `PHYS_LAZY_POOL` / `PHYS_STACK_POOL`.
pub(in crate::engines::emulator) fn on_tlb_fill(
    emu: &mut Unicorn<RunState>,
    vaddr_page: u64,
    mem_type: MemType,
) -> Option<TlbEntry> {
    let page = vaddr_page & ADDR_MASK_52 & !(PAGE - 1);
    if unserved(page) {
        emu.get_data_mut().tlb_fault = Some(fault_for_unmapped(mem_type));
        return None;
    }
    // `SCRATCH`: identity mapped; return `Prot::ALL` on TLB so `MEM_WRITE` hook fires before
    // QEMU's `mr->perms` (`Prot::READ | Prot::EXEC`) raises `UC_ERR_WRITE_PROT` cleanly.
    if (SCRATCH..SCRATCH + SCRATCH_SIZE).contains(&page) {
        return Some(TlbEntry {
            paddr: page,
            perms: Prot::ALL,
        });
    }
    // `FAKE`: non-executable so `FETCH` traps via `FETCH_PROT -> leave()`.
    if (FAKE..FAKE + FAKE_SIZE).contains(&page) {
        if mem_type == MemType::FETCH {
            emu.get_data_mut().tlb_fault = Some(uc_error::FETCH_PROT);
            return None;
        }
        return Some(TlbEntry {
            paddr: page,
            perms: Prot::READ | Prot::WRITE,
        });
    }
    if page == SENTINEL || in_hot_stack(page) {
        return Some(TlbEntry {
            paddr: page,
            perms: Prot::ALL,
        });
    }
    if let Some((ok, executable)) = try_map_ro_pe_chunk(emu, page) {
        if !ok {
            emu.get_data_mut().tlb_fault = Some(fault_for_unmapped(mem_type));
            return None;
        }
        if !executable && mem_type == MemType::FETCH {
            emu.get_data_mut().tlb_fault = Some(uc_error::FETCH_PROT);
            return None;
        }
        // For non-writable PE sections (`.text` = `Prot::READ | Prot::EXEC`, `.rdata` = `Prot::READ`),
        // `mr->perms` enforces `UC_ERR_WRITE_PROT` after `MEM_WRITE` hook without mutating code/data,
        // while reads and (for `.text`) fetches succeed without extra TLB faults.
        return Some(TlbEntry {
            paddr: page,
            perms: if executable {
                Prot::ALL
            } else {
                Prot::READ | Prot::WRITE
            },
        });
    }
    if on_stack(page) {
        let Some(paddr) = ensure_extra_stack_paddr(emu, page) else {
            emu.get_data_mut().tlb_fault = Some(fault_for_unmapped(mem_type));
            return None;
        };
        if mem_type == MemType::FETCH {
            let state = emu.get_data_mut();
            state.fetched += 1;
            state.fetched_stack_pool = true;
            state.tlb_fault = Some(uc_error::FETCH_PROT);
            return None;
        }
        return Some(TlbEntry {
            paddr,
            perms: Prot::READ | Prot::WRITE,
        });
    }
    // Prevent QEMU's TB translator from speculatively mapping a second lazy page when decoding
    // dead data bytes past a page-end external virtual-call target (on_block / FETCH_PROT
    // immediately calls `leave()` on `pc` without executing the translated bytes).
    if mem_type == MemType::FETCH
        && let Ok(pc) = emu.pc_read()
        && page != (pc & ADDR_MASK_52 & !(PAGE - 1))
    {
        emu.get_data_mut().tlb_fault = Some(uc_error::FETCH_UNMAPPED);
        return None;
    }
    let Some(paddr) = ensure_lazy_page_paddr(emu, page) else {
        emu.get_data_mut().tlb_fault = Some(fault_for_unmapped(mem_type));
        return None;
    };
    if mem_type == MemType::FETCH {
        // `PHYS_LAZY_POOL` is mapped `Prot::READ | Prot::WRITE` (non-exec) so QEMU never
        // translates dead TBs on lazy data pages or triggers `tb_invalidate_phys_page_fast`
        // (which can longjmp out of Unicorn 2.1.5's unaligned-store loop and leak
        // `uc->size_recur_mem`, silently disabling `UC_HOOK_MEM_WRITE`).
        let state = emu.get_data_mut();
        state.fetched += 1;
        state.fetched_lazy_pool = true;
        state.tlb_fault = Some(uc_error::FETCH_PROT);
        return None;
    }
    Some(TlbEntry {
        paddr,
        perms: Prot::READ | Prot::WRITE,
    })
}

/// Maps every on-demand lazy page in `[address, address + size)` (used by stand-in calls),
/// enforcing `lazy_limit` on every unmapped page in the range and rejecting unserved/wrapped
/// ranges. Returns `true` only when every page in `[first, last]` is mapped.
pub(in crate::engines::emulator) fn map_range(
    emu: &mut Unicorn<RunState>,
    address: u64,
    size: usize,
) -> bool {
    if range_unserved(address, size) {
        return false;
    }
    let (first, last) = pages_of(address, size);
    if first > last {
        return false;
    }
    let mut page = first;
    loop {
        if let Some((ok, _)) = try_map_ro_pe_chunk(emu, page) {
            if !ok {
                return false;
            }
        } else if (SCRATCH..SCRATCH + SCRATCH_SIZE).contains(&page)
            || (FAKE..FAKE + FAKE_SIZE).contains(&page)
            || page == SENTINEL
        {
            // Permanently mapped identity regions.
        } else if ensure_lazy_page_paddr(emu, page).is_none() {
            return false;
        }
        if page == last {
            break;
        }
        let Some(next) = page.checked_add(PAGE) else {
            break;
        };
        page = next;
    }
    true
}

/// Ensures every stack page in `[address, address + size)` has a zero-initialized backing slot.
pub(in crate::engines::emulator) fn ensure_stack_pages(
    emu: &mut Unicorn<RunState>,
    address: u64,
    size: usize,
) -> bool {
    if size == 0 {
        return true;
    }
    let Some(last_byte) = address.checked_add(size as u64 - 1) else {
        return false;
    };
    if !on_stack(address) || !on_stack(last_byte) {
        return false;
    }
    let (first, last) = pages_of(address, size);
    let mut page = first;
    loop {
        if ensure_extra_stack_paddr(emu, page).is_none() {
            return false;
        }
        if page == last {
            break;
        }
        let Some(next) = page.checked_add(PAGE) else {
            break;
        };
        page = next;
    }
    true
}
