//! Compact L1-resident x86-64 CPU register file for `FastVM`.

use super::super::decode::ir::{MemAddr, REG_NONE, REG_RIP};
use super::super::exec::flags::LazyFlags;
use crate::engines::emulator::core::memory_map::TEB_BASE;

/// Register index constants matching x86-64 encoding (`0..=15`).
pub(in crate::engines::emulator::fast_vm) const RAX: usize = 0;
pub(in crate::engines::emulator::fast_vm) const RCX: usize = 1;
pub(in crate::engines::emulator::fast_vm) const RDX: usize = 2;
pub(in crate::engines::emulator::fast_vm) const RSP: usize = 4;
pub(in crate::engines::emulator::fast_vm) const RBP: usize = 5;
pub(in crate::engines::emulator::fast_vm) const RSI: usize = 6;
pub(in crate::engines::emulator::fast_vm) const RDI: usize = 7;
pub(in crate::engines::emulator::fast_vm) const R8: usize = 8;
pub(in crate::engines::emulator::fast_vm) const R9: usize = 9;
pub(in crate::engines::emulator::fast_vm) const R10: usize = 10;
pub(in crate::engines::emulator::fast_vm) const R11: usize = 11;

/// Win64 integer argument register indices (`RCX`, `RDX`, `R8`, `R9`).
pub(in crate::engines::emulator::fast_vm) const WIN64_INT_ARGS: [usize; 4] = [RCX, RDX, R8, R9];

/// Complete architectural x86-64 CPU register state (~450 bytes, L1-cache resident).
#[derive(Debug, Clone)]
pub(in crate::engines::emulator::fast_vm) struct CpuState {
    pub(in crate::engines::emulator::fast_vm) gpr: [u64; 16],
    pub(in crate::engines::emulator::fast_vm) xmm: [u128; 16],
    pub(in crate::engines::emulator::fast_vm) rip: u64,
    pub(in crate::engines::emulator::fast_vm) mxcsr: u32,
    pub(in crate::engines::emulator::fast_vm) flags: LazyFlags,
}

impl Default for CpuState {
    fn default() -> Self {
        Self {
            gpr: [0; 16],
            xmm: [0; 16],
            rip: 0,
            mxcsr: 0x1f80,
            flags: LazyFlags::default(),
        }
    }
}

impl CpuState {
    /// Resets all GPRs, XMMs, MXCSR, and RFLAGS to the exact clean Win64 entry state.
    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn reset(&mut self, rsp: u64) {
        self.gpr = [0; 16];
        self.xmm = [0; 16];
        self.gpr[RAX] = 0xbad2_0000_0000_0000 | (unicorn_engine::RegisterX86::RAX as u32 as u64);
        self.gpr[R10] = 0xbad2_0000_0000_0000 | (unicorn_engine::RegisterX86::R10 as u32 as u64);
        self.gpr[R11] = 0xbad2_0000_0000_0000 | (unicorn_engine::RegisterX86::R11 as u32 as u64);
        self.gpr[RSP] = rsp;
        self.mxcsr = 0x1f80;
        self.flags.reset();
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn read_gpr(&self, reg: u8, width: u8) -> u64 {
        if reg >= 16 {
            return (self.gpr[(reg - 16) as usize] >> 8) & 0xff;
        }
        let val = self.gpr[reg as usize];
        match width {
            1 => val & 0xff,
            2 => val & 0xffff,
            4 => val & 0xffff_ffff,
            _ => val,
        }
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn write_gpr(
        &mut self,
        reg: u8,
        width: u8,
        value: u64,
    ) {
        if reg >= 16 {
            let slot = &mut self.gpr[(reg - 16) as usize];
            *slot = (*slot & !0xff00) | ((value & 0xff) << 8);
            return;
        }
        let slot = &mut self.gpr[reg as usize];
        match width {
            1 => *slot = (*slot & !0xff) | (value & 0xff),
            2 => *slot = (*slot & !0xffff) | (value & 0xffff),
            4 => *slot = value & 0xffff_ffff,
            _ => *slot = value,
        }
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn read_xmm_low64(&self, reg: usize) -> u64 {
        self.xmm[reg] as u64
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn write_xmm_low64_zero_hi(
        &mut self,
        reg: usize,
        low: u64,
    ) {
        self.xmm[reg] = u128::from(low);
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn compute_addr(&self, mem: &MemAddr) -> u64 {
        let mut addr: u64 = if mem.base == REG_RIP {
            let ea = mem.disp as u64;
            return if mem.gs_seg {
                ea.wrapping_add(TEB_BASE)
            } else {
                ea
            };
        } else if mem.base == REG_NONE {
            0
        } else {
            self.gpr[mem.base as usize]
        };
        if mem.index != REG_NONE {
            addr = addr.wrapping_add(
                self.gpr[mem.index as usize].wrapping_shl(u32::from(mem.scale_shift)),
            );
        }
        addr = addr.wrapping_add(mem.disp as u64);
        if mem.addr32 {
            addr &= 0xffff_ffff;
        }
        if mem.gs_seg {
            addr = addr.wrapping_add(TEB_BASE);
        }
        addr
    }
}
