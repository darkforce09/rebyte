//! Register, virtual-to-physical translation, and stack-slot helpers for Unicorn hooks.

use unicorn_engine::{RegisterX86, Unicorn};

use super::super::hooks::lazy_pages::ensure_stack_pages;
use super::memory_map::{
    ADDR_MASK_52, ENTRY_RSP, PAGE, PHYS_LAZY_POOL, PHYS_LAZY_SIZE, PHYS_STACK_POOL,
    PHYS_STACK_SIZE, STACK_LOW, STACK_TOP,
};
use super::run_state::RunState;

/// Marks any Win64 caller home-space 8-byte slots `[ENTRY_RSP+8..ENTRY_RSP+0x28)` touched
/// by `[address, end)` in the 4-bit `home_written` mask.
#[inline]
pub(in crate::engines::emulator) fn note_home_write(home_written: &mut u8, address: u64, end: u64) {
    let home_lo = ENTRY_RSP + 8;
    let home_hi = ENTRY_RSP + 0x28;
    if end <= address || end <= home_lo || address >= home_hi {
        return;
    }
    let lo = address.max(home_lo) - home_lo;
    let hi = end.min(home_hi) - home_lo;
    let first_slot = (lo / 8) as usize;
    let last_slot = ((hi - 1) / 8) as usize;
    for slot in first_slot..=last_slot.min(3) {
        *home_written |= 1u8 << slot;
    }
}

/// Safe byte length (in `0..=24`) for a stubbed call's synthetic write through a stack-pointing
/// argument `value` with per-parameter `cap` (8 for `T**`/`T*&`, the size of a small object the
/// parameter's type names, else 24).
///
/// Prevents stand-in call writes from clobbering the return address (`SENTINEL` at `[ENTRY_RSP..+8)`),
/// adjacent Win64 home-space register spills or locals (e.g. saved `rbx` and `RStringB` beside
/// `&key` in `FUN_140141280` calls), or neighboring incoming Win64 stack arguments (`+0x28..`).
#[inline]
pub(in crate::engines::emulator) fn stack_stand_in_write_len(
    value: u64,
    cap: usize,
    home_written: u8,
) -> usize {
    let cap = cap.min(24);
    if value < ENTRY_RSP {
        cap.min((ENTRY_RSP - value) as usize)
    } else if value < ENTRY_RSP + 8 {
        0
    } else if value < ENTRY_RSP + 0x28 {
        let rel = (value - (ENTRY_RSP + 8)) as usize;
        let start_slot = rel / 8;
        let mut end_rel = (start_slot + 1) * 8;
        for slot in (start_slot + 1)..4 {
            if (home_written & (1u8 << slot)) != 0 {
                break;
            }
            end_rel = (slot + 1) * 8;
        }
        cap.min(end_rel - rel)
    } else {
        let rel = (value - ENTRY_RSP) as usize;
        let slot_end = ((rel / 8) + 1) * 8;
        cap.min(slot_end - rel)
    }
}

#[inline]
pub(in crate::engines::emulator) fn on_stack(value: u64) -> bool {
    (STACK_LOW..STACK_TOP).contains(&value)
}

/// Translates a guest virtual address to its Unicorn physical backing address under
/// `UC_TLB_VIRTUAL` (remapping `PHYS_LAZY_POOL` and `PHYS_STACK_POOL` slots; identity otherwise).
#[inline]
pub(in crate::engines::emulator) fn vaddr_to_paddr(state: &RunState, vaddr: u64) -> u64 {
    let masked = vaddr & ADDR_MASK_52;
    let page = masked & !(PAGE - 1);
    let off = masked & (PAGE - 1);
    if let Some(&slot) = state.lazy_v2p.get(&page) {
        return PHYS_LAZY_POOL + u64::from(slot) * PAGE + off;
    }
    if let Some(&slot) = state.stack_extra_v2p.get(&page) {
        return PHYS_STACK_POOL + u64::from(slot) * PAGE + off;
    }
    masked
}

/// Translates a Unicorn physical address reported by `MEM_WRITE`/`MEM_READ` hooks back to the
/// guest virtual address (`PHYS_LAZY_POOL` and `PHYS_STACK_POOL` reverse lookup in O(1)).
#[inline]
pub(in crate::engines::emulator) fn paddr_to_vaddr(state: &RunState, paddr: u64) -> u64 {
    if (PHYS_LAZY_POOL..PHYS_LAZY_POOL + PHYS_LAZY_SIZE).contains(&paddr) {
        let slot = ((paddr - PHYS_LAZY_POOL) >> 12) as usize;
        return state.lazy_slot_vaddr[slot] | (paddr & (PAGE - 1));
    }
    if (PHYS_STACK_POOL..PHYS_STACK_POOL + PHYS_STACK_SIZE).contains(&paddr) {
        let slot = ((paddr - PHYS_STACK_POOL) >> 12) as usize;
        return state.stack_slot_vaddr[slot] | (paddr & (PAGE - 1));
    }
    paddr
}

/// Reads guest virtual memory across arbitrary page boundaries through `vaddr_to_paddr`.
pub(in crate::engines::emulator) fn read_vmem(
    emu: &Unicorn<RunState>,
    mut vaddr: u64,
    mut out: &mut [u8],
) -> bool {
    let state = emu.get_data();
    while !out.is_empty() {
        let off = (vaddr & (PAGE - 1)) as usize;
        let chunk = (PAGE as usize - off).min(out.len());
        let paddr = vaddr_to_paddr(state, vaddr);
        if emu.mem_read(paddr, &mut out[..chunk]).is_err() {
            return false;
        }
        vaddr = vaddr.wrapping_add(chunk as u64);
        out = &mut out[chunk..];
    }
    true
}

/// Writes guest virtual memory across arbitrary page boundaries through `vaddr_to_paddr`.
pub(in crate::engines::emulator) fn write_vmem(
    emu: &mut Unicorn<RunState>,
    mut vaddr: u64,
    mut bytes: &[u8],
) -> bool {
    while !bytes.is_empty() {
        let off = (vaddr & (PAGE - 1)) as usize;
        let chunk = (PAGE as usize - off).min(bytes.len());
        let paddr = vaddr_to_paddr(emu.get_data(), vaddr);
        if emu.mem_write(paddr, &bytes[..chunk]).is_err() {
            return false;
        }
        vaddr = vaddr.wrapping_add(chunk as u64);
        bytes = &bytes[chunk..];
    }
    true
}

#[inline]
pub(in crate::engines::emulator) fn read_reg(
    emu: &Unicorn<RunState>,
    register: RegisterX86,
) -> u64 {
    emu.reg_read(register).unwrap_or(0)
}

#[inline]
pub(in crate::engines::emulator) fn read_xmm(
    emu: &Unicorn<RunState>,
    register: RegisterX86,
) -> u64 {
    emu.reg_read_long(register)
        .map(|bytes| u64::from_le_bytes(bytes[..8].try_into().unwrap_or([0; 8])))
        .unwrap_or(0)
}

#[inline]
pub(in crate::engines::emulator) fn write_xmm(
    emu: &mut Unicorn<RunState>,
    register: RegisterX86,
    low: u64,
) {
    let mut bytes = [0u8; 16];
    bytes[..8].copy_from_slice(&low.to_le_bytes());
    let _ = emu.reg_write_long(register, &bytes);
}

pub(in crate::engines::emulator) fn mem_read_u64(emu: &mut Unicorn<RunState>, address: u64) -> u64 {
    let mut out = [0u8; 8];
    if read_vmem(emu, address, &mut out) {
        return u64::from_le_bytes(out);
    }
    if on_stack(address) && ensure_stack_pages(emu, address, 8) && read_vmem(emu, address, &mut out)
    {
        return u64::from_le_bytes(out);
    }
    0
}
