//! Address layout, page limits, stack boundaries, physical pools, and overridable-memory checks.

use unicorn_engine::RegisterX86;

use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::recomp_link::{FAKE, FAKE_SIZE, SCRATCH, SCRATCH_SIZE};

/// Lowest virtual address of the simulated stack.
pub const STACK_LOW: u64 = 0x7f00_0000_0000;
/// Total size of the simulated stack.
pub const STACK_SIZE: u64 = 0x20_0000;
/// Exclusive upper bound of the simulated stack (`STACK_LOW + STACK_SIZE`).
pub const STACK_TOP: u64 = STACK_LOW + STACK_SIZE;
/// Initial `RSP` at function entry: `[ENTRY_RSP..ENTRY_RSP+8]` holds `SENTINEL` and
/// `[ENTRY_RSP+8..ENTRY_RSP+0x28]` holds the caller's 32-byte Win64 home space.
pub const ENTRY_RSP: u64 = STACK_LOW + STACK_SIZE - 0x8000;
/// Lower bound of the permanently mapped hot stack window (16 KiB below `ENTRY_RSP`).
pub(in crate::engines::emulator) const HOT_STACK_LOW: u64 = ENTRY_RSP - 0x4000;
/// Exclusive upper bound of the permanently mapped hot stack window (4 KiB above `ENTRY_RSP`).
pub(in crate::engines::emulator) const HOT_STACK_HIGH: u64 = ENTRY_RSP + 0x1000;
/// Size in bytes of the permanently mapped hot stack window (20 KiB).
pub(in crate::engines::emulator) const HOT_STACK_SIZE: usize =
    (HOT_STACK_HIGH - HOT_STACK_LOW) as usize;
/// Inclusive start address of the Win64 caller home-space write-guard hook.
pub(in crate::engines::emulator) const HOME_GUARD_START: u64 = ENTRY_RSP + 1;
/// Inclusive end address of the Win64 caller home-space write-guard hook.
pub(in crate::engines::emulator) const HOME_GUARD_END: u64 = ENTRY_RSP + 0x27;
/// Return address placed on the stack at entry to detect function return.
pub const SENTINEL: u64 = 0x6fff_f000_0000;
/// Synthetic Win64 TEB base (`GS_BASE`) mapped identically in `FastVM` and `UnicornBackend`:
/// `gs:[0x30]` holds `TEB_BASE` and `gs:[0x58]` holds [`TLS_ARRAY_BASE`].
pub const TEB_BASE: u64 = 0x6fff_e000_0000;
/// Synthetic Win64 `ThreadLocalStoragePointer` table page (`512` qwords -> [`TLS_SLOT_BASE`]).
pub const TLS_ARRAY_BASE: u64 = 0x6fff_e001_0000;
/// Default thread-local storage slot page (normal lazy seeded & overridable memory, e.g.
/// MSVC `_Init_thread_epoch` at `+0x4`).
pub const TLS_SLOT_BASE: u64 = 0x6fff_e002_0000;
/// What `rax` and `xmm0` hold when a run ends at a call that never returns, so both versions
/// report the same result whatever their registers held.
pub(in crate::engines::emulator) const NORETURN_RESULT: u64 = 0xbad3_0000_0000_0000;
/// How often a stand-in call changes one field of the object in the function's first argument.
pub(in crate::engines::emulator) const FIELD_CHANGE_CHANCE: f64 = 0.25;
/// Mixed into the seed of the stream that picks which field a stand-in call changes.
pub(in crate::engines::emulator) const FIELD_CHANGE_STREAM: u64 = 0x9e37_79b9;
/// Virtual memory page size in bytes.
pub const PAGE: u64 = 0x1000;
/// Basic blocks per run before it counts as a hang.
pub const BLOCK_LIMIT: u64 = 6_000;
/// Maximum number of lazily mapped non-stack, non-PE heap/arena pages per run (2 MiB).
/// Bounds memory churn on runaway large-stride seeded loops while remaining generous
/// for legitimate single-function heap traversals (read-only PE chunks and stack are exempt).
pub const LAZY_PAGE_LIMIT: usize = 512;
/// Pre-mapped physical backing pool for all `LAZY_PAGE_LIMIT` pages under `UC_TLB_VIRTUAL`.
/// Eliminates per-seed `mmap`/`munmap` syscalls, QEMU `FlatView` rebuilds, and page parking.
pub(in crate::engines::emulator) const PHYS_LAZY_POOL: u64 = 0x7e00_0000_0000;
/// Byte size of [`PHYS_LAZY_POOL`] (`512 * 4 KiB = 2 MiB`).
pub(in crate::engines::emulator) const PHYS_LAZY_SIZE: u64 = (LAZY_PAGE_LIMIT as u64) * PAGE;
/// Number of pre-mapped extra stack pages outside the 20 KiB hot stack window (`256 KiB`).
pub(in crate::engines::emulator) const EXTRA_STACK_POOL_PAGES: usize = 64;
/// Pre-mapped physical backing pool for transient deep/high stack pages under `UC_TLB_VIRTUAL`.
pub(in crate::engines::emulator) const PHYS_STACK_POOL: u64 = 0x7e10_0000_0000;
/// Byte size of [`PHYS_STACK_POOL`] (`64 * 4 KiB = 256 KiB`).
pub(in crate::engines::emulator) const PHYS_STACK_SIZE: u64 =
    (EXTRA_STACK_POOL_PAGES as u64) * PAGE;
/// Legacy constant preserved for public API compatibility (all `LAZY_PAGE_LIMIT` pages now stay
/// resident in [`PHYS_LAZY_POOL`] without parking).
pub const LAZY_MAPPED: usize = 32;
/// Jumps into on-demand pages before the emulator's translations are dropped. The emulator
/// translates each such page's bytes, and that translation is dead once the page goes: it
/// only fills the emulator's code buffer, and on Windows Unicorn 2.1.5 dies of a full
/// buffer (1 GiB, reached after about 350,000 such jumps) instead of starting it again.
pub const FETCHED_PAGE_LIMIT: usize = 4096;
/// The page the emulator names for an access to the last page of the address space (it
/// reports addresses cut to 52 bits). Unicorn 2.1.5 does not survive the hook mapping
/// memory for that access; both backends leave such an access unmapped so the run ends
/// identically as a fault, whether the access reads, writes or fetches.
pub const UNSERVED_PAGE: u64 = 0x000f_ffff_ffff_f000;

/// 52-bit virtual address mask matching Unicorn 2.1.5's x86-64 address truncation.
pub(in crate::engines::emulator) const ADDR_MASK_52: u64 = 0x000f_ffff_ffff_ffff;

/// Whether the emulator names [`UNSERVED_PAGE`] for an access at `address`.
#[inline]
pub(in crate::engines::emulator) fn unserved(address: u64) -> bool {
    address & UNSERVED_PAGE == UNSERVED_PAGE
}

/// Whether `address` lies inside the permanently mapped 20 KiB hot stack window.
#[inline]
pub(in crate::engines::emulator) fn in_hot_stack(address: u64) -> bool {
    (HOT_STACK_LOW..HOT_STACK_HIGH).contains(&address)
}

/// Whether `[address, address + size)` wraps the 64-bit address space or touches any
/// page whose 52-bit truncated address matches [`UNSERVED_PAGE`].
#[inline]
pub(in crate::engines::emulator) fn range_unserved(address: u64, size: usize) -> bool {
    let Some(last) = address.checked_add(size.max(1) as u64 - 1) else {
        return true;
    };
    unserved(address) || unserved(last) || (address >> 52) != (last >> 52)
}

pub(in crate::engines::emulator) const INT_REGS: [RegisterX86; 4] = [
    RegisterX86::RCX,
    RegisterX86::RDX,
    RegisterX86::R8,
    RegisterX86::R9,
];
pub(in crate::engines::emulator) const XMM_REGS: [RegisterX86; 4] = [
    RegisterX86::XMM0,
    RegisterX86::XMM1,
    RegisterX86::XMM2,
    RegisterX86::XMM3,
];

/// Fills `out` with synthetic Win64 TEB (`TEB_BASE`) or TLS pointer-table (`TLS_ARRAY_BASE`)
/// bytes when `addr` lies on either fixed TLS metadata page, returning `true` if handled.
/// Shared verbatim by `FastVM` and `UnicornBackend` for bit-exact `GS:` parity.
pub(in crate::engines::emulator) fn fill_fixed_tls_slice(addr: u64, out: &mut [u8]) -> bool {
    let page = addr & !(PAGE - 1);
    if page != TEB_BASE && page != TLS_ARRAY_BASE {
        return false;
    }
    let off = (addr & (PAGE - 1)) as usize;
    if page == TEB_BASE {
        out.fill(0);
        for (field_off, val) in [(0x30usize, TEB_BASE), (0x58usize, TLS_ARRAY_BASE)] {
            let bytes = val.to_le_bytes();
            let lo = off.max(field_off);
            let hi = (off + out.len()).min(field_off + 8);
            if lo < hi {
                out[lo - off..hi - off].copy_from_slice(&bytes[lo - field_off..hi - field_off]);
            }
        }
        return true;
    }
    let slot_bytes = TLS_SLOT_BASE.to_le_bytes();
    for (i, dst) in out.iter_mut().enumerate() {
        *dst = slot_bytes[(off + i) & 7];
    }
    true
}

/// Returns whether `[address, address + size)` may safely carry a coverage-guided initial
/// memory override (only lazy/writable regions: never read-only PE sections, stack, scratch,
/// fake vftable area, sentinel, fixed TEB/TLS-table pages, or the unserved tail page).
pub fn is_overridable_mem(orig: &OrigImage, address: u64, size: usize) -> bool {
    if size == 0 || size > 64 {
        return false;
    }
    let end = match address.checked_add(size as u64) {
        Some(end) => end,
        None => return false,
    };
    if range_unserved(address, size) {
        return false;
    }
    let overlaps = |lo: u64, len: u64| address < lo.saturating_add(len) && end > lo;
    if overlaps(STACK_LOW, STACK_SIZE)
        || overlaps(SCRATCH, SCRATCH_SIZE)
        || overlaps(FAKE, FAKE_SIZE)
        || overlaps(SENTINEL, PAGE)
        || overlaps(TEB_BASE, PAGE)
        || overlaps(TLS_ARRAY_BASE, PAGE)
    {
        return false;
    }
    for section in orig.sections.iter().filter(|s| !s.writable) {
        let start = section.start & !(PAGE - 1);
        let len = (section.start + section.size - start + PAGE - 1) & !(PAGE - 1);
        if overlaps(start, len) {
            return false;
        }
    }
    true
}
