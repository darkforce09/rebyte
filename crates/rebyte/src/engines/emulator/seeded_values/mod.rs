//! Seeded values: what untouched memory, arguments and stubbed results hold.
//!
//! The streams are this checker's own (a splitmix64 generator, not Python's Mersenne Twister):
//! verdicts must match, seed by seed they need not.

use crate::engines::binary::signature::SlotKind;

/// Where seeded arena pointers point.
pub const ARENA: u64 = 0x2000_0000_0000;

const UNIT_BITS: u32 = 53;
const UNIT_SCALE: f64 = (1u64 << UNIT_BITS) as f64;
const THRESH_015: u64 = (0.15 * UNIT_SCALE) as u64;
const THRESH_030: u64 = (0.30 * UNIT_SCALE) as u64;
const THRESH_035: u64 = (0.35 * UNIT_SCALE) as u64;
const THRESH_070: u64 = (0.70 * UNIT_SCALE) as u64;
const THRESH_085: u64 = (0.85 * UNIT_SCALE) as u64;
const THRESH_090: u64 = (0.90 * UNIT_SCALE) as u64;

#[inline]
fn prob_to_thresh(probability: f64) -> u64 {
    if probability <= 0.0 {
        0
    } else if probability >= 1.0 {
        1u64 << UNIT_BITS
    } else {
        (probability * UNIT_SCALE) as u64
    }
}

/// The counts the first words of a seeded object hold where the function counts references:
/// 1 is the last reference (the release frees the object), 2 one more than that.
const COUNTS: [u32; 5] = [1, 1, 2, 2, 3];
/// How often such a word holds one of [`COUNTS`] and not what it would hold otherwise.
const COUNT_SHARE: f64 = 0.6;
/// Offsets inside a 64 KiB arena block at which a seeded object starts. The word after each
/// (where an object with a vftable keeps its count) is seeded like any other word.
const OBJECT_STARTS: [u64; 3] = [0x00, 0x10, 0x40];
const INTS: &[i32] = &[
    0,
    0,
    0,
    1,
    1,
    2,
    3,
    4,
    5,
    7,
    8,
    15,
    16,
    31,
    32,
    33,
    64,
    100,
    255,
    256,
    1000,
    65535,
    -1,
    -1,
    -2,
    -5,
    -100,
    0x7fff_ffff,
    -0x8000_0000,
];
const FLOATS: &[f64] = &[
    0.0,
    0.0,
    1.0,
    1.0,
    -1.0,
    0.5,
    2.0,
    3.7,
    10.0,
    50.0,
    100.0,
    0.25,
    1e-3,
    1e6,
    -0.0,
    -7.5,
    f64::INFINITY,
    f64::NAN,
];

/// A deterministic generator: splitmix64.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    /// Creates a deterministic generator from `seed`.
    #[inline]
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// Draws the next 64-bit pseudo-random word.
    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// Uniformly below `n`.
    #[inline]
    pub fn below(&mut self, n: u64) -> u64 {
        (((self.next_u64() as u128) * (n as u128)) >> 64) as u64
    }

    /// Uniformly in `[0, 1)`.
    #[inline]
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / UNIT_SCALE
    }

    /// Returns `true` when the next 53-bit draw is strictly below `thresh`.
    #[inline]
    pub fn chance_thresh(&mut self, thresh: u64) -> bool {
        (self.next_u64() >> 11) < thresh
    }

    /// Returns `true` with the given `probability` in `[0.0, 1.0]`.
    #[inline]
    pub fn chance(&mut self, probability: f64) -> bool {
        self.unit() < probability
    }

    /// Picks a random element from a non-empty slice.
    #[inline]
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }
}

/// The bits of a float value as the emulator passes it.
#[inline]
pub fn float_bits(value: f64, bits: u32) -> u64 {
    if bits == 32 {
        (value as f32).to_bits() as u64
    } else {
        value.to_bits()
    }
}

/// Whether float bits are a NaN (any NaN equals any NaN in a comparison).
#[inline]
pub fn is_nan(bits: u64, width: u32) -> bool {
    if width == 32 {
        bits as u32 & 0x7f80_0000 == 0x7f80_0000 && bits as u32 & 0x7f_ffff != 0
    } else {
        bits & 0x7ff0_0000_0000_0000 == 0x7ff0_0000_0000_0000 && bits & 0xf_ffff_ffff_ffff != 0
    }
}

/// One seed's profile: how often memory holds pointers, zeros, floats, and a few hot values
/// repeated across the whole run, so independent places hold equal values often enough to reach
/// boundary cases (`x == size`, `a == b`).
#[derive(Debug, Clone)]
pub struct ValueSource {
    pub seed: u64,
    pointer_thresh: u64,
    zero_thresh: u64,
    pub real_globals: bool,
    float_thresh: u64,
    hot_ints: [i32; 3],
    hot_floats: [f64; 3],
    hot_thresh: u64,
    /// Immediates and float constants of the function under test, favoured in every draw.
    /// Wider than the packed 32 bits: neighbours of extreme immediates overflow them.
    pub extra_ints: Vec<i64>,
    pub extra_floats: Vec<f64>,
    /// RIP-relative `lea` addresses referenced by the function (drawn when `use_extra_ptrs` is set).
    pub extra_ptrs: Vec<u64>,
    pub use_extra_ptrs: bool,
    /// Addresses the function under test compares a value with
    /// ([`crate::engines::binary::disasm::compared_addresses`]): a 64-bit argument or stubbed result is
    /// one of them often enough to take `p == &global`. Memory is not seeded with them.
    pub extra_pointers: Vec<u64>,
    /// The function under test tests the sign of an indirect call's result
    /// ([`crate::engines::binary::disasm::tests_result_sign`]): the result of a call with no known
    /// signature is negative, zero or one often enough to take each side.
    pub signed_results: bool,
    /// The function updates a counter with a locked instruction (`lock xadd`, `lock dec`, `lock inc`):
    /// the first words of seeded objects then hold small counts often enough to reach "count hits zero".
    pub counted_objects: bool,
}

impl ValueSource {
    /// Creates a seeded value source initialised for `seed`.
    pub fn new(seed: u64) -> Self {
        let mut values = Self {
            seed: 0,
            pointer_thresh: 0,
            zero_thresh: 0,
            real_globals: false,
            float_thresh: 0,
            hot_ints: [0; 3],
            hot_floats: [0.0; 3],
            hot_thresh: 0,
            extra_ints: Vec::new(),
            extra_floats: Vec::new(),
            extra_ptrs: Vec::new(),
            use_extra_ptrs: false,
            extra_pointers: Vec::new(),
            signed_results: false,
            counted_objects: false,
        };
        values.reset_seed(seed);
        values
    }

    /// Switches to `seed` in place while keeping `extra_ints`, `extra_floats`, `extra_ptrs`,
    /// and `extra_pointers` allocated.
    pub fn reset_seed(&mut self, seed: u64) {
        let mut profile = Rng::new(seed.wrapping_mul(7919).wrapping_add(1));
        self.seed = seed;
        self.pointer_thresh = prob_to_thresh(*profile.pick(&[0.2, 0.45, 0.7]));
        self.zero_thresh = prob_to_thresh(*profile.pick(&[0.0, 0.1, 0.3]));
        self.real_globals = profile.chance(0.5);
        self.float_thresh = prob_to_thresh(*profile.pick(&[0.15, 0.4, 0.9]));
        self.hot_ints = std::array::from_fn(|_| *profile.pick(INTS));
        self.hot_floats = std::array::from_fn(|_| *profile.pick(FLOATS));
        self.hot_thresh = prob_to_thresh(*profile.pick(&[0.0, 0.25, 0.5]));
        self.use_extra_ptrs = false;
    }

    /// Applies coverage-guided profile overrides for one run (after [`reset_seed`]).
    pub fn apply_bias(
        &mut self,
        zero_pct: Option<u8>,
        ptr_pct: Option<u8>,
        real_globals: Option<bool>,
        use_extra_ptrs: bool,
    ) {
        if let Some(pct) = zero_pct {
            self.zero_thresh = prob_to_thresh(f64::from(pct.min(100)) / 100.0);
        }
        if let Some(pct) = ptr_pct {
            self.pointer_thresh = prob_to_thresh(f64::from(pct.min(100)) / 100.0);
        }
        if let Some(real) = real_globals {
            self.real_globals = real;
        }
        self.use_extra_ptrs = use_extra_ptrs;
    }

    /// Draws a seeded 64-bit pointer into `ARENA` (or an `extra_ptrs` target).
    #[inline]
    pub fn pointer(&self, rng: &mut Rng) -> u64 {
        if self.use_extra_ptrs && !self.extra_ptrs.is_empty() && rng.chance_thresh(THRESH_035) {
            return *rng.pick(&self.extra_ptrs);
        }
        ARENA + (rng.below(1 << 14) << 16) + rng.pick(&[0, 0, 0, 0x10, 0x40])
    }

    /// Draws a seeded integer from the hot values, `extra_ints`, or the integer table.
    #[inline]
    pub fn integer(&self, rng: &mut Rng) -> i64 {
        if rng.chance_thresh(self.hot_thresh) {
            let delta = rng.pick(&[0, 0, 0, 1, -1]);
            return rng.pick(&self.hot_ints).wrapping_add(*delta) as i64;
        }
        if !self.extra_ints.is_empty() && rng.chance_thresh(THRESH_035) {
            return *rng.pick(&self.extra_ints);
        }
        *rng.pick(INTS) as i64
    }

    /// Draws a seeded floating-point value from the hot values, `extra_floats`, or float table.
    #[inline]
    pub fn real(&self, rng: &mut Rng) -> f64 {
        if rng.chance_thresh(self.hot_thresh) {
            return *rng.pick(&self.hot_floats);
        }
        if !self.extra_floats.is_empty() && rng.chance_thresh(THRESH_035) {
            return *rng.pick(&self.extra_floats);
        }
        *rng.pick(FLOATS)
    }

    /// Eight bytes of seeded memory: zeros, a pointer, floats, integers, or a mix.
    #[inline]
    pub fn slot(&self, rng: &mut Rng) -> [u8; 8] {
        if rng.chance_thresh(self.zero_thresh) {
            return [0; 8];
        }
        if rng.chance_thresh(self.pointer_thresh) {
            return self.pointer(rng).to_le_bytes();
        }
        if rng.chance_thresh(self.float_thresh) {
            let mut out = [0u8; 8];
            out[..4].copy_from_slice(&(self.real(rng) as f32).to_le_bytes());
            out[4..].copy_from_slice(&(self.real(rng) as f32).to_le_bytes());
            return out;
        }
        let roll = rng.next_u64() >> 11;
        if roll < THRESH_070 {
            let mut out = [0u8; 8];
            out[..4].copy_from_slice(&(self.integer(rng) as i32).to_le_bytes());
            out[4..].copy_from_slice(&(self.integer(rng) as i32).to_le_bytes());
            out
        } else if roll < THRESH_090 {
            let mut out = [0u8; 8];
            out[..4].copy_from_slice(&(self.integer(rng) as i32).to_le_bytes());
            out[4..].copy_from_slice(&(self.real(rng) as f32).to_le_bytes());
            out
        } else {
            self.integer(rng).to_le_bytes()
        }
    }

    /// Deterministic 8-byte seeded slot at an 8-byte-aligned address `qword_addr` in O(1),
    /// enabling bit-identical on-demand reads in `FastVM` and page fills in `Unicorn`.
    #[inline]
    pub fn slot_at(&self, qword_addr: u64) -> [u8; 8] {
        let mut rng = Rng::new((self.seed << 40) ^ qword_addr);
        let mut out = self.slot(&mut rng);
        if self.counted_objects && Self::starts_object(qword_addr) {
            let value = u64::from_le_bytes(out);
            if value as u32 != 0 && !self.is_pointer(value) && rng.chance(COUNT_SHARE) {
                out[..4].copy_from_slice(&rng.pick(&COUNTS).to_le_bytes());
            }
        }
        out
    }

    /// Whether `qword_addr` is where [`Self::pointer`] lets a seeded object start.
    #[inline]
    fn starts_object(qword_addr: u64) -> bool {
        qword_addr >= ARENA && OBJECT_STARTS.contains(&(qword_addr & 0xffff))
    }

    /// Whether a seeded slot holds one of the pointers [`Self::pointer`] hands out.
    #[inline]
    fn is_pointer(&self, value: u64) -> bool {
        (ARENA..ARENA + (1 << 31)).contains(&value) || self.extra_ptrs.contains(&value)
    }

    /// Fills `out` with deterministic per-qword seeded untouched memory starting at `address`.
    pub fn fill_slice(&self, address: u64, out: &mut [u8]) {
        if out.is_empty() {
            return;
        }
        let mut cur_addr = address;
        let mut pos = 0usize;
        let misalign = (cur_addr & 7) as usize;
        if misalign != 0 {
            let qword = self.slot_at(cur_addr & !7);
            let take = (8 - misalign).min(out.len());
            out[..take].copy_from_slice(&qword[misalign..misalign + take]);
            cur_addr = cur_addr.wrapping_add(take as u64);
            pos = take;
        }
        let (chunks, rem) = out[pos..].as_chunks_mut::<8>();
        for chunk in chunks {
            *chunk = self.slot_at(cur_addr);
            cur_addr = cur_addr.wrapping_add(8);
        }
        if !rem.is_empty() {
            let slot = self.slot_at(cur_addr);
            rem.copy_from_slice(&slot[..rem.len()]);
        }
    }

    /// Any float of the value source's table, unweighted by profile.
    #[inline]
    pub fn any_float(rng: &mut Rng) -> f64 {
        *rng.pick(FLOATS)
    }

    /// The result of a call with no known signature, when the function tests such a result's
    /// sign: `-1`, `0` or `1` three times in ten, `None` otherwise. Nothing is drawn for any
    /// other function, which keeps the stream, and so the runs, it had.
    #[inline]
    pub fn signed_result(&self, rng: &mut Rng) -> Option<u64> {
        (self.signed_results && rng.chance_thresh(THRESH_030)).then(|| *rng.pick(&[u64::MAX, 0, 1]))
    }

    /// A seeded argument or stand-in call result of the given shape.
    #[inline]
    pub fn typed(&self, rng: &mut Rng, kind: SlotKind, bits: u32) -> u64 {
        if kind == SlotKind::Float {
            return float_bits(self.real(rng), bits);
        }
        if bits == 64 {
            // Drawn only when the function compares addresses: every other function keeps the
            // stream, and so the runs, it had.
            if !self.extra_pointers.is_empty() && rng.chance_thresh(THRESH_015) {
                return *rng.pick(&self.extra_pointers);
            }
            return if rng.chance_thresh(THRESH_085) {
                self.pointer(rng)
            } else {
                *rng.pick(&[0, 1, 8])
            };
        }
        (self.integer(rng) as u64) & ((1u64 << bits) - 1)
    }
}
