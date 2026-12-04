//! Slow-path page walking, dirty-line overlays, and stand-in writes for [`FastMemory`].

use super::memory::{FastMemory, MemError};
use crate::engines::binary::recomp_link::{FAKE, FAKE_SIZE, SCRATCH, SCRATCH_SIZE};
use crate::engines::emulator::core::fast_hash::DirtyLine;
use crate::engines::emulator::core::memory_map::{
    ADDR_MASK_52, PAGE, SENTINEL, STACK_LOW, STACK_TOP, fill_fixed_tls_slice, in_hot_stack,
    range_unserved,
};
use crate::engines::emulator::core::registers::note_home_write;
use crate::engines::emulator::core::run_result::{TRACE_WRITE_LIMIT, WriteEvent};
use crate::engines::emulator::core::run_state::TraceBuffer;

impl FastMemory {
    pub(in crate::engines::emulator::fast_vm) fn read_lazy_clean(&self, addr: u64, out: &mut [u8]) {
        if !fill_fixed_tls_slice(addr, out) {
            if self.values.real_globals && self.orig.section_of(addr & !(PAGE - 1)).is_some() {
                self.orig.read_into(addr, out);
            } else {
                self.values.fill_slice(addr, out);
            }
        }
        if self.overrides_active && !self.mem_overrides.is_empty() {
            let end = addr.saturating_add(out.len() as u64);
            for (ov_addr, ov_bytes) in &self.mem_overrides {
                let ov_end = ov_addr.saturating_add(ov_bytes.len() as u64);
                if *ov_addr < end && ov_end > addr {
                    let lo = addr.max(*ov_addr);
                    let hi = end.min(ov_end);
                    out[(lo - addr) as usize..(hi - addr) as usize].copy_from_slice(
                        &ov_bytes[(lo - *ov_addr) as usize..(hi - *ov_addr) as usize],
                    );
                }
            }
        }
    }

    fn overlay_line_slice(line: &DirtyLine, off: usize, out: &mut [u8]) {
        let take = out.len();
        let req_mask = if take == 64 {
            u64::MAX
        } else {
            ((1u64 << take) - 1) << off
        };
        let hit = line.mask & req_mask;
        if hit == req_mask {
            out.copy_from_slice(&line.data[off..off + take]);
        } else if hit != 0 {
            for (i, dst) in out.iter_mut().enumerate() {
                if (line.mask & (1u64 << (off + i))) != 0 {
                    *dst = line.data[off + i];
                }
            }
        }
    }

    pub(in crate::engines::emulator::fast_vm) fn overlay_dirty(
        &self,
        mut addr: u64,
        mut out: &mut [u8],
    ) {
        let has_dirty = !self.dirty_lines.is_empty();
        let has_stand_in = !self.stand_in_lines.is_empty();
        if !has_dirty && !has_stand_in {
            return;
        }
        while !out.is_empty() {
            let base = addr & !63;
            let off = (addr & 63) as usize;
            let take = (64 - off).min(out.len());
            if has_dirty && let Some(line) = self.find_dirty_line(base) {
                Self::overlay_line_slice(line, off, &mut out[..take]);
            }
            if has_stand_in && let Some(line) = self.stand_in_lines.iter().find(|l| l.base == base)
            {
                Self::overlay_line_slice(line, off, &mut out[..take]);
            }
            addr = addr.wrapping_add(take as u64);
            out = &mut out[take..];
        }
    }

    pub(in crate::engines::emulator::fast_vm) fn read_slow(
        &mut self,
        mut addr: u64,
        mut out: &mut [u8],
    ) -> Result<(), MemError> {
        while !out.is_empty() {
            let page = addr & !(PAGE - 1);
            let off = (addr & (PAGE - 1)) as usize;
            let take = (PAGE as usize - off).min(out.len());
            let dst = &mut out[..take];
            if in_hot_stack(page) {
                self.read_hot_stack(addr, dst);
            } else if (STACK_LOW..STACK_TOP).contains(&page) {
                if let Some(&slot) = self.extra_stack_map.get(&page) {
                    dst.copy_from_slice(&self.extra_stack_pool[slot][off..off + take]);
                } else {
                    dst.fill(0);
                }
            } else if (SCRATCH..SCRATCH + SCRATCH_SIZE).contains(&page) {
                self.read_scratch_slice(addr, dst);
            } else if (FAKE..FAKE + FAKE_SIZE).contains(&page) || page == SENTINEL {
                dst.fill(0);
                self.overlay_dirty(addr, dst);
            } else if self.orig.section_of(page).is_some_and(|sec| !sec.writable) {
                self.orig.read_into(addr, dst);
            } else {
                if !self.touch_lazy_page(page) {
                    return Err(MemError::ReadUnmapped);
                }
                let base = addr & !63;
                let line_off = (addr & 63) as usize;
                let fast_hit = self.stand_in_lines.is_empty()
                    && line_off + take <= 64
                    && self.find_dirty_line(base).is_some_and(|line| {
                        let req = if take == 64 {
                            u64::MAX
                        } else {
                            ((1u64 << take) - 1) << line_off
                        };
                        if (line.mask & req) == req {
                            dst.copy_from_slice(&line.data[line_off..line_off + take]);
                            true
                        } else {
                            false
                        }
                    });
                if !fast_hit {
                    self.read_lazy_clean(addr, dst);
                    self.overlay_dirty(addr, dst);
                }
            }
            addr = addr.wrapping_add(take as u64);
            out = &mut out[take..];
        }
        Ok(())
    }

    pub(in crate::engines::emulator::fast_vm) fn write_slow<const TRACED: bool>(
        &mut self,
        mut addr: u64,
        mut bytes: &[u8],
        calls_len: usize,
        mut trace: Option<&mut TraceBuffer>,
    ) -> Result<(), MemError> {
        let orig_addr = addr;
        let orig_bytes = bytes;
        let mut first_chunk = true;
        while !bytes.is_empty() {
            let page = addr & !(PAGE - 1);
            let off = (addr & (PAGE - 1)) as usize;
            let take = (PAGE as usize - off).min(bytes.len());
            let chunk = &bytes[..take];
            if in_hot_stack(page) {
                self.write_hot_stack(addr, chunk);
            } else if (STACK_LOW..STACK_TOP).contains(&page) {
                let slot = self.extra_stack_slot(page);
                self.extra_stack_pool[slot][off..off + take].copy_from_slice(chunk);
            } else if (SCRATCH..SCRATCH + SCRATCH_SIZE).contains(&page)
                || self.orig.section_of(page).is_some_and(|s| !s.writable)
            {
                self.record_non_stack_write::<TRACED>(
                    orig_addr,
                    orig_bytes,
                    calls_len,
                    trace.as_deref_mut(),
                );
                return Err(MemError::WriteProt);
            } else if (FAKE..FAKE + FAKE_SIZE).contains(&page) || page == SENTINEL {
                self.record_non_stack_write::<TRACED>(addr, chunk, calls_len, trace.as_deref_mut());
            } else {
                if !self.touch_lazy_page(page) {
                    if !first_chunk {
                        // Match Unicorn: once page 1's TLB hit allowed `on_write` to run for the
                        // whole store before page 2 faulted, all `orig_bytes` were observed.
                        self.record_non_stack_write::<TRACED>(
                            orig_addr,
                            orig_bytes,
                            calls_len,
                            trace.as_deref_mut(),
                        );
                    }
                    return Err(MemError::WriteUnmapped);
                }
                self.record_non_stack_write::<TRACED>(addr, chunk, calls_len, trace.as_deref_mut());
            }
            first_chunk = false;
            addr = addr.wrapping_add(take as u64);
            bytes = &bytes[take..];
        }
        Ok(())
    }

    #[inline]
    fn record_non_stack_write<const TRACED: bool>(
        &mut self,
        addr: u64,
        chunk: &[u8],
        calls_len: usize,
        trace: Option<&mut TraceBuffer>,
    ) {
        self.write_dirty_slice(addr, chunk);
        if TRACED && let Some(buf) = trace {
            let mut cur = addr;
            let mut rem = chunk;
            while !rem.is_empty() {
                let step = rem.len().min(8);
                let mut raw = [0u8; 8];
                raw[..step].copy_from_slice(&rem[..step]);
                let raw_val = u64::from_le_bytes(raw);
                super::checkpoints::note_traced_write(buf, cur, step, raw_val);
                if buf.writes.len() < TRACE_WRITE_LIMIT {
                    buf.writes.push(WriteEvent {
                        after_calls: calls_len,
                        address: cur,
                        size: step,
                        value: raw_val,
                    });
                }
                for i in 0..step {
                    buf.written_addrs.insert(cur.wrapping_add(i as u64));
                }
                cur = cur.wrapping_add(step as u64);
                rem = &rem[step..];
            }
        }
    }

    /// Stand-in call write helper: mutates stack or arena memory without recording into `WriteMap`.
    pub(in crate::engines::emulator::fast_vm) fn stand_in_write(
        &mut self,
        raw_addr: u64,
        bytes: &[u8],
        in_stack: bool,
    ) {
        if bytes.is_empty() || range_unserved(raw_addr, bytes.len()) {
            return;
        }
        let mut addr = raw_addr & ADDR_MASK_52;
        if in_stack {
            let mut rem = bytes;
            while !rem.is_empty() {
                let page = addr & !(PAGE - 1);
                let off = (addr & (PAGE - 1)) as usize;
                let take = (PAGE as usize - off).min(rem.len());
                if in_hot_stack(page) {
                    self.write_hot_stack(addr, &rem[..take]);
                } else if (STACK_LOW..STACK_TOP).contains(&page) {
                    let slot = self.extra_stack_slot(page);
                    self.extra_stack_pool[slot][off..off + take].copy_from_slice(&rem[..take]);
                    note_home_write(&mut self.home_written, addr, addr + take as u64);
                }
                addr = addr.wrapping_add(take as u64);
                rem = &rem[take..];
            }
            return;
        }
        let first_page = addr & !(PAGE - 1);
        let last_page = addr.wrapping_add(bytes.len() as u64 - 1) & !(PAGE - 1);
        let mut page = first_page;
        loop {
            if !((SCRATCH..SCRATCH + SCRATCH_SIZE).contains(&page)
                || (FAKE..FAKE + FAKE_SIZE).contains(&page)
                || page == SENTINEL
                || self.orig.section_of(page).is_some_and(|s| !s.writable))
                && !self.touch_lazy_page(page)
            {
                return;
            }
            if page == last_page {
                break;
            }
            let Some(next) = page.checked_add(PAGE) else {
                return;
            };
            page = next;
        }
        let mut rem = bytes;
        while !rem.is_empty() {
            let base = addr & !63;
            let off = (addr & 63) as usize;
            let take = (64 - off).min(rem.len());
            if let Some(line) = self.stand_in_lines.iter_mut().find(|l| l.base == base) {
                line.write_slice(off, &rem[..take]);
            } else {
                let mut line = DirtyLine::new(base);
                line.write_slice(off, &rem[..take]);
                self.stand_in_lines.push(line);
            }
            addr = addr.wrapping_add(take as u64);
            rem = &rem[take..];
        }
    }
}
