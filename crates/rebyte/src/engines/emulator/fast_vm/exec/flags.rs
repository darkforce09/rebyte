//! Exact lazy x86-64 RFLAGS engine (`CF/PF/AF/ZF/SF/OF/DF`) for `FastVM`.

use super::super::decode::ir::CondCode;

/// Clean user-mode Win64 `RFLAGS` value (`IF=1`, reserved bit 1 set, `DF=0`, arithmetic flags 0).
pub(in crate::engines::emulator::fast_vm) const CLEAN_RFLAGS: u64 = 0x202;

/// RFLAGS bit positions.
pub(in crate::engines::emulator::fast_vm) const FLAG_CF: u64 = 1 << 0;
pub(in crate::engines::emulator::fast_vm) const FLAG_PF: u64 = 1 << 2;
pub(in crate::engines::emulator::fast_vm) const FLAG_AF: u64 = 1 << 4;
pub(in crate::engines::emulator::fast_vm) const FLAG_ZF: u64 = 1 << 6;
pub(in crate::engines::emulator::fast_vm) const FLAG_SF: u64 = 1 << 7;
pub(in crate::engines::emulator::fast_vm) const FLAG_DF: u64 = 1 << 10;
pub(in crate::engines::emulator::fast_vm) const FLAG_OF: u64 = 1 << 11;

const ARITH_MASK: u64 = FLAG_CF | FLAG_PF | FLAG_AF | FLAG_ZF | FLAG_SF | FLAG_OF;

/// Deferred arithmetic flag computation state.
#[derive(Debug, Clone, Copy)]
pub(in crate::engines::emulator::fast_vm) enum LazyOp {
    Materialized,
    Add,
    Adc,
    Sub,
    Sbb,
    Inc,
    Dec,
    Neg,
    Logic,
    Shl,
    Shr,
    Sar,
}

/// Lazy arithmetic flags (`CF/PF/AF/ZF/SF/OF`) plus direct direction flag (`DF`).
#[derive(Debug, Clone, Copy)]
pub(in crate::engines::emulator::fast_vm) struct LazyFlags {
    op: LazyOp,
    width: u8,
    dst: u64,
    src: u64,
    res: u64,
    aux_cf: bool,
    arith_bits: u64,
    pub(in crate::engines::emulator::fast_vm) df: bool,
}

impl Default for LazyFlags {
    #[inline]
    fn default() -> Self {
        Self {
            op: LazyOp::Materialized,
            width: 8,
            dst: 0,
            src: 0,
            res: 0,
            aux_cf: false,
            arith_bits: 0,
            df: false,
        }
    }
}

#[inline]
pub(in crate::engines::emulator::fast_vm) const fn width_mask(width: u8) -> u64 {
    match width {
        1 => 0xff,
        2 => 0xffff,
        4 => 0xffff_ffff,
        _ => u64::MAX,
    }
}

#[inline]
pub(in crate::engines::emulator::fast_vm) const fn sign_bit(width: u8) -> u64 {
    match width {
        1 => 0x80,
        2 => 0x8000,
        4 => 0x8000_0000,
        _ => 0x8000_0000_0000_0000,
    }
}

#[inline]
pub(in crate::engines::emulator::fast_vm) const fn sign_extend(val: u64, width: u8) -> i64 {
    match width {
        1 => val as i8 as i64,
        2 => val as i16 as i64,
        4 => val as i32 as i64,
        _ => val as i64,
    }
}

#[inline]
pub(in crate::engines::emulator::fast_vm) fn parity_even(low_byte: u8) -> bool {
    (low_byte.count_ones() & 1) == 0
}

impl LazyFlags {
    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn reset(&mut self) {
        self.op = LazyOp::Materialized;
        self.arith_bits = 0;
        self.df = false;
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn set_add(
        &mut self,
        width: u8,
        dst: u64,
        src: u64,
        res: u64,
    ) {
        self.op = LazyOp::Add;
        self.width = width;
        self.dst = dst;
        self.src = src;
        self.res = res;
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn set_adc(
        &mut self,
        width: u8,
        dst: u64,
        src: u64,
        res: u64,
        cin: bool,
    ) {
        self.op = LazyOp::Adc;
        self.width = width;
        self.dst = dst;
        self.src = src;
        self.res = res;
        self.aux_cf = cin;
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn set_sub(
        &mut self,
        width: u8,
        dst: u64,
        src: u64,
        res: u64,
    ) {
        self.op = LazyOp::Sub;
        self.width = width;
        self.dst = dst;
        self.src = src;
        self.res = res;
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn set_sbb(
        &mut self,
        width: u8,
        dst: u64,
        src: u64,
        res: u64,
        cin: bool,
    ) {
        self.op = LazyOp::Sbb;
        self.width = width;
        self.dst = dst;
        self.src = src;
        self.res = res;
        self.aux_cf = cin;
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn set_inc(&mut self, width: u8, dst: u64, res: u64) {
        let cf = self.cf();
        self.op = LazyOp::Inc;
        self.width = width;
        self.dst = dst;
        self.res = res;
        self.aux_cf = cf;
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn set_dec(&mut self, width: u8, dst: u64, res: u64) {
        let cf = self.cf();
        self.op = LazyOp::Dec;
        self.width = width;
        self.dst = dst;
        self.res = res;
        self.aux_cf = cf;
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn set_neg(&mut self, width: u8, src: u64, res: u64) {
        self.op = LazyOp::Neg;
        self.width = width;
        self.src = src;
        self.res = res;
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn set_logic(&mut self, width: u8, res: u64) {
        self.op = LazyOp::Logic;
        self.width = width;
        self.res = res;
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn set_shift(
        &mut self,
        op: LazyOp,
        width: u8,
        dst: u64,
        count: u64,
        res: u64,
    ) {
        self.op = op;
        self.width = width;
        self.dst = dst;
        self.src = count;
        self.res = res;
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn set_materialized(&mut self, arith_bits: u64) {
        self.op = LazyOp::Materialized;
        self.arith_bits = arith_bits & ARITH_MASK;
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn set_cf_only(&mut self, cf: bool) {
        let mut bits = self.materialize_arith();
        if cf {
            bits |= FLAG_CF;
        } else {
            bits &= !FLAG_CF;
        }
        self.set_materialized(bits);
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn set_cf_of_only(&mut self, cf: bool, of: bool) {
        let mut bits = self.materialize_arith() & !(FLAG_CF | FLAG_OF);
        if cf {
            bits |= FLAG_CF;
        }
        if of {
            bits |= FLAG_OF;
        }
        self.set_materialized(bits);
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn set_zf_only(&mut self, zf: bool) {
        let mut bits = self.materialize_arith();
        if zf {
            bits |= FLAG_ZF;
        } else {
            bits &= !FLAG_ZF;
        }
        self.set_materialized(bits);
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn set_szp_cf_of(
        &mut self,
        width: u8,
        res: u64,
        cf: bool,
        of: bool,
    ) {
        let masked = res & width_mask(width);
        let mut bits = 0u64;
        if cf {
            bits |= FLAG_CF;
        }
        if parity_even(masked as u8) {
            bits |= FLAG_PF;
        }
        if masked == 0 {
            bits |= FLAG_ZF;
        }
        if (masked & sign_bit(width)) != 0 {
            bits |= FLAG_SF;
        }
        if of {
            bits |= FLAG_OF;
        }
        self.set_materialized(bits);
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn zf(&self) -> bool {
        match self.op {
            LazyOp::Materialized => (self.arith_bits & FLAG_ZF) != 0,
            _ => (self.res & width_mask(self.width)) == 0,
        }
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn sf(&self) -> bool {
        match self.op {
            LazyOp::Materialized => (self.arith_bits & FLAG_SF) != 0,
            _ => (self.res & sign_bit(self.width)) != 0,
        }
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn pf(&self) -> bool {
        match self.op {
            LazyOp::Materialized => (self.arith_bits & FLAG_PF) != 0,
            _ => parity_even(self.res as u8),
        }
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn cf(&self) -> bool {
        let mask = width_mask(self.width);
        match self.op {
            LazyOp::Materialized => (self.arith_bits & FLAG_CF) != 0,
            LazyOp::Add => (self.res & mask) < (self.dst & mask),
            LazyOp::Adc => {
                let sum = u128::from(self.dst & mask)
                    + u128::from(self.src & mask)
                    + u128::from(self.aux_cf);
                (sum >> (u32::from(self.width) * 8)) != 0
            }
            LazyOp::Sub => (self.dst & mask) < (self.src & mask),
            LazyOp::Sbb => {
                u128::from(self.dst & mask) < u128::from(self.src & mask) + u128::from(self.aux_cf)
            }
            LazyOp::Inc | LazyOp::Dec => self.aux_cf,
            LazyOp::Neg => (self.src & mask) != 0,
            LazyOp::Logic => false,
            LazyOp::Shl => {
                let bits = u32::from(self.width) * 8;
                let count = self.src as u32;
                count > 0 && count <= bits && ((self.dst >> (bits - count)) & 1) != 0
            }
            LazyOp::Shr => {
                let bits = u32::from(self.width) * 8;
                let count = self.src as u32;
                count > 0 && count <= bits && ((self.dst >> (count - 1)) & 1) != 0
            }
            LazyOp::Sar => {
                let bits = u32::from(self.width) * 8;
                let count = self.src as u32;
                count > 0 && ((self.dst >> (count - 1).min(bits - 1)) & 1) != 0
            }
        }
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn of(&self) -> bool {
        let sb = sign_bit(self.width);
        let mask = width_mask(self.width);
        match self.op {
            LazyOp::Materialized => (self.arith_bits & FLAG_OF) != 0,
            LazyOp::Add | LazyOp::Adc => {
                ((!(self.dst ^ self.src) & (self.dst ^ self.res)) & sb) != 0
            }
            LazyOp::Sub | LazyOp::Sbb => {
                (((self.dst ^ self.src) & (self.dst ^ self.res)) & sb) != 0
            }
            LazyOp::Inc => (self.res & mask) == sb,
            LazyOp::Dec => (self.dst & mask) == sb,
            LazyOp::Neg => (self.src & mask) == sb,
            LazyOp::Logic | LazyOp::Sar => false,
            LazyOp::Shl => ((self.res & sb) != 0) ^ self.cf(),
            LazyOp::Shr => (self.dst & sb) != 0,
        }
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn af(&self) -> bool {
        match self.op {
            LazyOp::Materialized => (self.arith_bits & FLAG_AF) != 0,
            LazyOp::Add | LazyOp::Adc | LazyOp::Sub | LazyOp::Sbb => {
                ((self.dst ^ self.src ^ self.res) & 0x10) != 0
            }
            LazyOp::Inc | LazyOp::Dec => ((self.dst ^ 1 ^ self.res) & 0x10) != 0,
            LazyOp::Neg => (self.src & 0x0f) != 0,
            LazyOp::Logic | LazyOp::Shl | LazyOp::Shr | LazyOp::Sar => false,
        }
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn materialize_arith(&self) -> u64 {
        if matches!(self.op, LazyOp::Materialized) {
            return self.arith_bits;
        }
        let mut bits = 0u64;
        if self.cf() {
            bits |= FLAG_CF;
        }
        if self.pf() {
            bits |= FLAG_PF;
        }
        if self.af() {
            bits |= FLAG_AF;
        }
        if self.zf() {
            bits |= FLAG_ZF;
        }
        if self.sf() {
            bits |= FLAG_SF;
        }
        if self.of() {
            bits |= FLAG_OF;
        }
        bits
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn materialize_rflags(&self) -> u64 {
        CLEAN_RFLAGS | self.materialize_arith() | if self.df { FLAG_DF } else { 0 }
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn load_rflags(&mut self, rflags: u64) {
        self.set_materialized(rflags);
        self.df = (rflags & FLAG_DF) != 0;
    }

    #[inline]
    pub(in crate::engines::emulator::fast_vm) fn eval_cc(&self, cc: CondCode) -> bool {
        match cc {
            CondCode::O => self.of(),
            CondCode::No => !self.of(),
            CondCode::B => self.cf(),
            CondCode::Ae => !self.cf(),
            CondCode::E => self.zf(),
            CondCode::Ne => !self.zf(),
            CondCode::Be => self.cf() || self.zf(),
            CondCode::A => !self.cf() && !self.zf(),
            CondCode::S => self.sf(),
            CondCode::Ns => !self.sf(),
            CondCode::P => self.pf(),
            CondCode::Np => !self.pf(),
            CondCode::L => self.sf() != self.of(),
            CondCode::Ge => self.sf() == self.of(),
            CondCode::Le => self.zf() || (self.sf() != self.of()),
            CondCode::G => !self.zf() && (self.sf() == self.of()),
        }
    }
}
