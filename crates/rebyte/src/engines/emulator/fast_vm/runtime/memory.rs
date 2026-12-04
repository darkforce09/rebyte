//! Pure-Rust zero-syscall memory model for `FastVM`: hot stack, dirty-line L1 cache, and fast paths.

use std::sync::Arc;

use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::recomp_link::{FAKE, FAKE_SIZE, LinkedRecomp, SCRATCH, SCRATCH_SIZE};
use crate::engines::emulator::core::fast_hash::{DirtyLine, FastMap, FastSet, WriteMap};
use crate::engines::emulator::core::memory_map::{
    ADDR_MASK_52, ENTRY_RSP, HOT_STACK_HIGH, HOT_STACK_LOW, HOT_STACK_SIZE, LAZY_PAGE_LIMIT, PAGE,
    SENTINEL, STACK_LOW, STACK_TOP, range_unserved,
};
use crate::engines::emulator::core::registers::note_home_write;
use crate::engines::emulator::core::run_result::{ReadEvent, TRACE_READ_LIMIT};
use crate::engines::emulator::core::run_state::TraceBuffer;
use crate::engines::emulator::seeded_values::ValueSource;

const DIRTY_L1_SIZE: usize = 64;
const LAZY_L1_SIZE: usize = 16;
const HOT_STACK_CHUNK: usize = 512;

/// Memory access failure or Unicorn fallback trigger returned by [`FastMemory`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::engines::emulator::fast_vm) enum MemError {
    ReadUnmapped,
    WriteUnmapped,
    WriteProt,
}

impl MemError {
    pub(in crate::engines::emulator::fast_vm) fn fault_label(self) -> &'static str {
        match self {
            Self::ReadUnmapped => "READ_UNMAPPED",
            Self::WriteUnmapped => "WRITE_UNMAPPED",
            Self::WriteProt => "WRITE_PROT",
        }
    }
}

/// Reusable pure-Rust memory engine (~40 KiB baseline footprint, zero `mmap`/`munmap`).
pub(in crate::engines::emulator::fast_vm) struct FastMemory {
    pub(in crate::engines::emulator::fast_vm) orig: Arc<OrigImage>,
    scratch_blobs: Vec<(u64, Vec<u8>)>,
    hot_stack: Box<[u8; HOT_STACK_SIZE]>,
    hot_stack_dirty: u64,
    pub(in crate::engines::emulator::fast_vm) extra_stack_map: FastMap<u64, usize>,
    pub(in crate::engines::emulator::fast_vm) extra_stack_pool: Vec<Box<[u8; PAGE as usize]>>,
    extra_stack_used: usize,
    pub(in crate::engines::emulator::fast_vm) home_written: u8,
    lazy_pages: FastSet<u64>,
    lazy_l1: [u64; LAZY_L1_SIZE],
    pub(in crate::engines::emulator::fast_vm) lazy_limit: usize,
    pub(in crate::engines::emulator::fast_vm) dirty_lines: Vec<DirtyLine>,
    dirty_map: FastMap<u64, u32>,
    dirty_l1_base: [u64; DIRTY_L1_SIZE],
    dirty_l1_idx: [u32; DIRTY_L1_SIZE],
    pub(in crate::engines::emulator::fast_vm) stand_in_lines: Vec<DirtyLine>,
    pub(in crate::engines::emulator::fast_vm) values: ValueSource,
    pub(in crate::engines::emulator::fast_vm) overrides_active: bool,
    pub(in crate::engines::emulator::fast_vm) mem_overrides: Vec<(u64, Vec<u8>)>,
    pub(in crate::engines::emulator::fast_vm) low: u64,
    pub(in crate::engines::emulator::fast_vm) high: u64,
    pub(in crate::engines::emulator::fast_vm) extra_code: Vec<(u64, u64)>,
}

impl FastMemory {
    pub(in crate::engines::emulator::fast_vm) fn new(
        orig: Arc<OrigImage>,
        linked: &LinkedRecomp,
    ) -> Self {
        Self {
            orig,
            scratch_blobs: linked.blobs.clone(),
            hot_stack: Box::new([0u8; HOT_STACK_SIZE]),
            hot_stack_dirty: 0,
            extra_stack_map: FastMap::default(),
            extra_stack_pool: Vec::new(),
            extra_stack_used: 0,
            home_written: 0,
            lazy_pages: FastSet::default(),
            lazy_l1: [u64::MAX; LAZY_L1_SIZE],
            lazy_limit: LAZY_PAGE_LIMIT,
            dirty_lines: Vec::with_capacity(64),
            dirty_map: FastMap::default(),
            dirty_l1_base: [u64::MAX; DIRTY_L1_SIZE],
            dirty_l1_idx: [0; DIRTY_L1_SIZE],
            stand_in_lines: Vec::new(),
            values: ValueSource::new(0),
            overrides_active: false,
            mem_overrides: Vec::new(),
            low: 0,
            high: 0,
            extra_code: Vec::new(),
        }
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn orig(&self) -> &Arc<OrigImage> {
        &self.orig
    }

    pub(in crate::engines::emulator::fast_vm) fn reload_linked(&mut self, linked: &LinkedRecomp) {
        if self.scratch_blobs != linked.blobs {
            self.scratch_blobs = linked.blobs.clone();
        }
    }

    pub(in crate::engines::emulator::fast_vm) fn read_scratch_slice(
        &self,
        addr: u64,
        out: &mut [u8],
    ) {
        out.fill(0);
        let end = addr.saturating_add(out.len() as u64);
        for (base, blob) in &self.scratch_blobs {
            let b_end = base.saturating_add(blob.len() as u64);
            if *base < end && b_end > addr {
                let lo = addr.max(*base);
                let hi = end.min(b_end);
                out[(lo - addr) as usize..(hi - addr) as usize]
                    .copy_from_slice(&blob[(lo - *base) as usize..(hi - *base) as usize]);
            }
        }
    }

    pub(in crate::engines::emulator::fast_vm) fn reset_run(&mut self) {
        let mut mask = self.hot_stack_dirty;
        while mask != 0 {
            let chunk = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            let lo = chunk * HOT_STACK_CHUNK;
            let hi = (lo + HOT_STACK_CHUNK).min(HOT_STACK_SIZE);
            self.hot_stack[lo..hi].fill(0);
        }
        self.hot_stack_dirty = 0;
        if !self.extra_stack_map.is_empty() {
            for slot in 0..self.extra_stack_used {
                self.extra_stack_pool[slot].fill(0);
            }
            self.extra_stack_map.clear();
            self.extra_stack_used = 0;
        }
        self.home_written = 0;
        if !self.lazy_pages.is_empty() {
            self.lazy_pages.clear();
            self.lazy_l1.fill(u64::MAX);
        }
        if !self.dirty_lines.is_empty() {
            self.dirty_lines.clear();
            self.dirty_map.clear();
            self.dirty_l1_base.fill(u64::MAX);
        }
        if !self.stand_in_lines.is_empty() {
            self.stand_in_lines.clear();
        }
    }

    #[cfg(test)]
    pub(in crate::engines::emulator::fast_vm) fn is_clean(&self) -> bool {
        self.lazy_pages.is_empty()
            && self.dirty_lines.is_empty()
            && self.stand_in_lines.is_empty()
            && self.extra_stack_map.is_empty()
    }

    pub(in crate::engines::emulator::fast_vm) fn take_write_map(
        &mut self,
        is_hang: bool,
    ) -> WriteMap {
        if is_hang || self.dirty_lines.is_empty() {
            return WriteMap::default();
        }
        WriteMap::from_unsorted_lines(self.dirty_lines.clone())
    }

    pub(in crate::engines::emulator::fast_vm) fn init_entry_stack(
        &mut self,
        stack_bytes: &[u8; 0x400],
    ) {
        let off = (ENTRY_RSP - HOT_STACK_LOW) as usize;
        self.hot_stack[off..off + stack_bytes.len()].copy_from_slice(stack_bytes);
        self.mark_hot_dirty(off, stack_bytes.len());
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn read_hot_stack(&self, addr: u64, dst: &mut [u8]) {
        let off = (addr - HOT_STACK_LOW) as usize;
        dst.copy_from_slice(&self.hot_stack[off..off + dst.len()]);
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn write_hot_stack(
        &mut self,
        addr: u64,
        bytes: &[u8],
    ) {
        let off = (addr - HOT_STACK_LOW) as usize;
        self.hot_stack[off..off + bytes.len()].copy_from_slice(bytes);
        self.mark_hot_dirty(off, bytes.len());
        note_home_write(&mut self.home_written, addr, addr + bytes.len() as u64);
    }

    #[inline]
    fn mark_hot_dirty(&mut self, lo: usize, len: usize) {
        if len == 0 {
            return;
        }
        let first = lo / HOT_STACK_CHUNK;
        let last = (lo + len - 1) / HOT_STACK_CHUNK;
        let span = last - first + 1;
        let bits = if span >= 64 {
            u64::MAX
        } else {
            ((1u64 << span) - 1) << first
        };
        self.hot_stack_dirty |= bits;
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn extra_stack_slot(&mut self, page: u64) -> usize {
        if let Some(&slot) = self.extra_stack_map.get(&page) {
            return slot;
        }
        let slot = self.extra_stack_used;
        if slot == self.extra_stack_pool.len() {
            self.extra_stack_pool.push(Box::new([0u8; PAGE as usize]));
        }
        self.extra_stack_used += 1;
        self.extra_stack_map.insert(page, slot);
        slot
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn has_lazy_page(&self, page: u64) -> bool {
        let l1_idx = ((page >> 12) as usize) & (LAZY_L1_SIZE - 1);
        self.lazy_l1[l1_idx] == page || self.lazy_pages.contains(&page)
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn touch_lazy_page(&mut self, page: u64) -> bool {
        let l1_idx = ((page >> 12) as usize) & (LAZY_L1_SIZE - 1);
        if self.lazy_l1[l1_idx] == page {
            return true;
        }
        if self.lazy_pages.contains(&page) {
            self.lazy_l1[l1_idx] = page;
            return true;
        }
        if self.lazy_pages.len() >= self.lazy_limit {
            return false;
        }
        self.lazy_pages.insert(page);
        self.lazy_l1[l1_idx] = page;
        true
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn touch_external_fetch(&mut self, va: u64) -> bool {
        let page = va & ADDR_MASK_52 & !(PAGE - 1);
        if (FAKE..FAKE + FAKE_SIZE).contains(&page)
            || self
                .orig
                .section_of(page)
                .is_some_and(|s| !s.writable && !s.executable)
        {
            return false;
        }
        let is_exec_fixed = (SCRATCH..SCRATCH + SCRATCH_SIZE).contains(&page)
            || page == SENTINEL
            || (STACK_LOW..STACK_TOP).contains(&page)
            || self
                .orig
                .section_of(page)
                .is_some_and(|s| !s.writable && s.executable);
        if is_exec_fixed {
            true
        } else {
            self.touch_lazy_page(page)
        }
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn find_dirty_line(
        &self,
        base: u64,
    ) -> Option<&DirtyLine> {
        let l1_slot = ((base >> 6) as usize) & (DIRTY_L1_SIZE - 1);
        if self.dirty_l1_base[l1_slot] == base {
            return Some(&self.dirty_lines[self.dirty_l1_idx[l1_slot] as usize]);
        }
        let &idx = self.dirty_map.get(&base)?;
        Some(&self.dirty_lines[idx as usize])
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn write_dirty_slice(
        &mut self,
        mut addr: u64,
        mut bytes: &[u8],
    ) {
        while !bytes.is_empty() {
            let base = addr & !63;
            let off = (addr & 63) as usize;
            let take = (64 - off).min(bytes.len());
            let l1_slot = ((base >> 6) as usize) & (DIRTY_L1_SIZE - 1);
            let idx = if self.dirty_l1_base[l1_slot] == base {
                self.dirty_l1_idx[l1_slot] as usize
            } else {
                let idx = *self.dirty_map.entry(base).or_insert_with(|| {
                    let new_idx = self.dirty_lines.len() as u32;
                    self.dirty_lines.push(DirtyLine::new(base));
                    new_idx
                });
                self.dirty_l1_base[l1_slot] = base;
                self.dirty_l1_idx[l1_slot] = idx;
                idx as usize
            };
            self.dirty_lines[idx].write_slice(off, &bytes[..take]);
            if !self.stand_in_lines.is_empty() {
                let clear_mask = if take == 64 {
                    u64::MAX
                } else {
                    ((1u64 << take) - 1) << off
                };
                if let Some(line) = self.stand_in_lines.iter_mut().find(|l| l.base == base) {
                    line.mask &= !clear_mask;
                }
            }
            addr = addr.wrapping_add(take as u64);
            bytes = &bytes[take..];
        }
    }

    /// Reads `out.len()` bytes starting at guest virtual `raw_addr` (monomorphized for `TRACED`).
    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn read<const TRACED: bool>(
        &mut self,
        raw_addr: u64,
        out: &mut [u8],
        trace: Option<&mut TraceBuffer>,
    ) -> Result<(), MemError> {
        let size = out.len();
        if size == 0 {
            return Ok(());
        }
        if raw_addr >= HOT_STACK_LOW && raw_addr.saturating_add(size as u64) <= HOT_STACK_HIGH {
            let off = (raw_addr - HOT_STACK_LOW) as usize;
            out.copy_from_slice(&self.hot_stack[off..off + size]);
            return Ok(());
        }
        if range_unserved(raw_addr, size) {
            return Err(MemError::ReadUnmapped);
        }
        let addr = raw_addr & ADDR_MASK_52;
        self.read_slow(addr, out)?;
        if TRACED
            && size <= 8
            && !(STACK_LOW..STACK_TOP).contains(&addr)
            && let Some(buf) = trace
            && !buf.written_addrs.contains(&addr)
            && !(self.low..self.high).contains(&addr)
            && !self.extra_code.iter().any(|&(a, b)| addr >= a && addr < b)
            && buf.reads.len() < TRACE_READ_LIMIT
            && buf.reads_seen.insert((addr, size))
        {
            let mut tmp = [0u8; 8];
            tmp[..size].copy_from_slice(out);
            buf.reads.push(ReadEvent {
                address: addr,
                size,
                value: u64::from_le_bytes(tmp),
            });
        }
        Ok(())
    }

    /// Writes `bytes` starting at guest virtual `raw_addr` (monomorphized for `TRACED`).
    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn write<const TRACED: bool>(
        &mut self,
        raw_addr: u64,
        bytes: &[u8],
        calls_len: usize,
        trace: Option<&mut TraceBuffer>,
    ) -> Result<(), MemError> {
        let size = bytes.len();
        if size == 0 {
            return Ok(());
        }
        if raw_addr >= HOT_STACK_LOW && raw_addr.saturating_add(size as u64) <= HOT_STACK_HIGH {
            let off = (raw_addr - HOT_STACK_LOW) as usize;
            self.hot_stack[off..off + size].copy_from_slice(bytes);
            self.mark_hot_dirty(off, size);
            let end = raw_addr + size as u64;
            if raw_addr < ENTRY_RSP + 0x28 && end > ENTRY_RSP + 8 {
                note_home_write(&mut self.home_written, raw_addr, end);
            }
            return Ok(());
        }
        if range_unserved(raw_addr, size) {
            return Err(MemError::WriteUnmapped);
        }
        let addr = raw_addr & ADDR_MASK_52;
        self.write_slow::<TRACED>(addr, bytes, calls_len, trace)
    }

    /// Host-side non-faulting 8-byte read used by stand-in calls (matches Unicorn's `mem_read_u64`:
    /// reads mapped stack/fixed/already-mapped lazy pages, returns `0` for unmapped lazy pages
    /// without faulting them in).
    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn read_u64_lossy(&mut self, raw_addr: u64) -> u64 {
        if raw_addr >= HOT_STACK_LOW && raw_addr.saturating_add(8) <= HOT_STACK_HIGH {
            let mut buf = [0u8; 8];
            let off = (raw_addr - HOT_STACK_LOW) as usize;
            buf.copy_from_slice(&self.hot_stack[off..off + 8]);
            return u64::from_le_bytes(buf);
        }
        if range_unserved(raw_addr, 8) {
            return 0;
        }
        let addr = raw_addr & ADDR_MASK_52;
        let first_page = addr & !(PAGE - 1);
        let last_page = addr.wrapping_add(7) & !(PAGE - 1);
        for page in [first_page, last_page] {
            let mapped = (STACK_LOW..STACK_TOP).contains(&page)
                || (SCRATCH..SCRATCH + SCRATCH_SIZE).contains(&page)
                || (FAKE..FAKE + FAKE_SIZE).contains(&page)
                || page == SENTINEL
                || self.orig.section_of(page).is_some_and(|s| !s.writable)
                || self.has_lazy_page(page);
            if !mapped {
                return 0;
            }
        }
        let mut buf = [0u8; 8];
        if self.read::<false>(raw_addr, &mut buf, None).is_ok() {
            u64::from_le_bytes(buf)
        } else {
            0
        }
    }
}
