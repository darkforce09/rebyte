//! Zero-dependency deterministic fast hasher and compact 64-byte-line `WriteMap`.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

use serde::ser::SerializeMap;

/// Golden-ratio / FxHash mixing constant.
const MIX_MULT: u64 = 0x517c_c1b7_2722_0a95;
/// MurmurHash3 64-bit finalizer multiplier for full bit avalanche on aligned addresses.
const FINAL_MULT: u64 = 0xff51_afd7_ed55_8ccd;

/// Fast, deterministic non-cryptographic hasher tuned for `u64` addresses and page keys.
///
/// Applies a final right-shift avalanche in [`Hasher::finish`] so page-aligned keys
/// (`addr & 0xfff == 0`) distribute uniformly across both low bucket bits and top tag bits.
#[derive(Debug, Default, Clone, Copy)]
pub struct FastU64Hasher {
    state: u64,
}

impl FastU64Hasher {
    #[inline]
    fn mix(&mut self, word: u64) {
        self.state = (self.state.rotate_left(5) ^ word).wrapping_mul(MIX_MULT);
    }
}

impl Hasher for FastU64Hasher {
    #[inline]
    fn finish(&self) -> u64 {
        let mut h = self.state;
        h ^= h >> 33;
        h = h.wrapping_mul(FINAL_MULT);
        h ^ (h >> 33)
    }

    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let (chunks, rem) = bytes.as_chunks::<8>();
        for &chunk in chunks {
            self.mix(u64::from_le_bytes(chunk));
        }
        if !rem.is_empty() {
            let mut buf = [0u8; 8];
            buf[..rem.len()].copy_from_slice(rem);
            self.mix(u64::from_le_bytes(buf));
        }
    }

    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.mix(u64::from(i));
    }

    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.mix(i);
    }

    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.mix(i as u64);
    }
}

/// [`std::hash::BuildHasher`] producing deterministic [`FastU64Hasher`] instances.
pub type FastU64BuildHasher = BuildHasherDefault<FastU64Hasher>;

/// Hash map keyed with [`FastU64BuildHasher`] for hot address/page tables.
pub type FastMap<K, V> = HashMap<K, V, FastU64BuildHasher>;

/// Hash set keyed with [`FastU64BuildHasher`] for hot address/page tables.
pub type FastSet<K> = HashSet<K, FastU64BuildHasher>;

/// One 64-byte aligned cache line of non-stack bytes written during a run.
///
/// Unwritten byte lanes in `data` are always zero so canonical equality between two sorted
/// slices of [`DirtyLine`] reduces directly to comparing `base`, `mask`, and `data`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirtyLine {
    /// 64-byte aligned virtual address (`address & !63`).
    pub base: u64,
    /// Bit `i` is `1` iff byte `base + i` was written.
    pub mask: u64,
    /// Written byte values; unwritten lanes remain `0`.
    pub data: [u8; 64],
}

impl DirtyLine {
    /// Creates an empty dirty line anchored at 64-byte aligned `base`.
    #[inline]
    pub const fn new(base: u64) -> Self {
        Self {
            base,
            mask: 0,
            data: [0u8; 64],
        }
    }

    /// Writes `bytes` at `offset..offset + bytes.len()` inside this 64-byte line.
    #[inline]
    pub fn write_slice(&mut self, offset: usize, bytes: &[u8]) {
        let len = bytes.len();
        if len == 0 {
            return;
        }
        self.data[offset..offset + len].copy_from_slice(bytes);
        let bits = if len == 64 {
            u64::MAX
        } else {
            ((1u64 << len) - 1) << offset
        };
        self.mask |= bits;
    }
}

/// Compact canonical map of non-stack bytes written during a single emulation run.
///
/// Stored as 64-byte aligned [`DirtyLine`] entries sorted by `base`, eliminating per-byte
/// `HashMap<u64, u8>` hashing and cutting memory and equality-check cost by an order of magnitude.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct WriteMap {
    lines: Vec<DirtyLine>,
}

impl WriteMap {
    /// Creates an empty [`WriteMap`] from an already-canonical sorted `Vec<DirtyLine>`.
    #[inline]
    pub fn from_sorted_lines(lines: Vec<DirtyLine>) -> Self {
        Self { lines }
    }

    /// Creates a canonical [`WriteMap`] from unsorted non-empty [`DirtyLine`] entries.
    pub fn from_unsorted_lines(mut lines: Vec<DirtyLine>) -> Self {
        lines.retain(|line| line.mask != 0);
        lines.sort_unstable_by_key(|line| line.base);
        Self { lines }
    }

    /// Clears all recorded writes while preserving the backing line vector's allocation.
    #[inline]
    pub fn clear(&mut self) {
        self.lines.clear();
    }

    /// Returns `true` when zero non-stack bytes were written.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Total number of distinct written byte addresses.
    #[inline]
    pub fn len(&self) -> usize {
        self.lines
            .iter()
            .map(|line| line.mask.count_ones() as usize)
            .sum()
    }

    /// Estimated heap footprint in bytes (for bounded cache accounting).
    #[inline]
    pub fn estimated_bytes(&self) -> usize {
        self.lines
            .capacity()
            .saturating_mul(std::mem::size_of::<DirtyLine>())
    }

    /// Backing sorted dirty lines slice.
    #[inline]
    pub fn lines(&self) -> &[DirtyLine] {
        &self.lines
    }

    /// Looks up the written byte at `address`, if any.
    #[inline]
    pub fn get(&self, address: &u64) -> Option<&u8> {
        let addr = *address;
        let base = addr & !63;
        let off = (addr & 63) as usize;
        let idx = self
            .lines
            .binary_search_by_key(&base, |line| line.base)
            .ok()?;
        let line = &self.lines[idx];
        if (line.mask & (1u64 << off)) != 0 {
            Some(&line.data[off])
        } else {
            None
        }
    }

    /// Returns `true` if `address` was written.
    #[inline]
    pub fn contains_key(&self, address: &u64) -> bool {
        self.get(address).is_some()
    }

    /// Iterates every written byte address in ascending order.
    pub fn keys(&self) -> impl Iterator<Item = u64> + '_ {
        self.lines.iter().flat_map(|line| {
            let mut mask = line.mask;
            let base = line.base;
            std::iter::from_fn(move || {
                if mask == 0 {
                    return None;
                }
                let bit = mask.trailing_zeros();
                mask &= mask - 1;
                Some(base + u64::from(bit))
            })
        })
    }

    /// Iterates references to every written byte value in ascending address order.
    pub fn values(&self) -> impl Iterator<Item = &u8> + '_ {
        self.lines.iter().flat_map(|line| {
            let mut mask = line.mask;
            std::iter::from_fn(move || {
                if mask == 0 {
                    return None;
                }
                let bit = mask.trailing_zeros() as usize;
                mask &= mask - 1;
                Some(&line.data[bit])
            })
        })
    }

    /// Inserts a single byte at `address` (convenience helper for tests and rare edits).
    pub fn insert(&mut self, address: u64, byte: u8) {
        self.write_bytes(address, &[byte]);
    }

    /// Records `bytes` written starting at `address`, splitting across 64-byte boundaries.
    pub fn write_bytes(&mut self, mut address: u64, mut bytes: &[u8]) {
        while !bytes.is_empty() {
            let base = address & !63;
            let off = (address & 63) as usize;
            let take = (64 - off).min(bytes.len());
            match self.lines.binary_search_by_key(&base, |line| line.base) {
                Ok(idx) => self.lines[idx].write_slice(off, &bytes[..take]),
                Err(idx) => {
                    let mut line = DirtyLine::new(base);
                    line.write_slice(off, &bytes[..take]);
                    self.lines.insert(idx, line);
                }
            }
            address = address.wrapping_add(take as u64);
            bytes = &bytes[take..];
        }
    }

    /// Materializes a [`WriteMap`] from a linear slice of `(address, size, le_value)` raw writes,
    /// using an inline direct-mapped L1 slot cache to avoid repeated binary searches.
    pub(crate) fn from_raw_entries(entries: impl Iterator<Item = (u64, usize, u64)>) -> Self {
        let mut lines: Vec<DirtyLine> = Vec::new();
        let mut index_map: FastMap<u64, usize> = FastMap::default();
        let mut l1_base = [u64::MAX; 32];
        let mut l1_idx = [0usize; 32];

        for (mut address, mut len, value) in entries {
            let raw = value.to_le_bytes();
            let mut src_off = 0usize;
            while len > 0 {
                let base = address & !63;
                let off = (address & 63) as usize;
                let take = (64 - off).min(len);
                let l1_slot = ((base >> 6) as usize) & 31;
                let line_idx = if l1_base[l1_slot] == base {
                    l1_idx[l1_slot]
                } else {
                    let idx = *index_map.entry(base).or_insert_with(|| {
                        let new_idx = lines.len();
                        lines.push(DirtyLine::new(base));
                        new_idx
                    });
                    l1_base[l1_slot] = base;
                    l1_idx[l1_slot] = idx;
                    idx
                };
                let line = &mut lines[line_idx];
                let mut tmp = [0u8; 64];
                if src_off < raw.len() {
                    let copy = take.min(raw.len() - src_off);
                    tmp[..copy].copy_from_slice(&raw[src_off..src_off + copy]);
                }
                line.write_slice(off, &tmp[..take]);
                address = address.wrapping_add(take as u64);
                src_off += take;
                len -= take;
            }
        }
        lines.sort_unstable_by_key(|line| line.base);
        Self { lines }
    }
}

impl FromIterator<(u64, u8)> for WriteMap {
    fn from_iter<T: IntoIterator<Item = (u64, u8)>>(iter: T) -> Self {
        let mut map = Self::default();
        for (addr, byte) in iter {
            map.insert(addr, byte);
        }
        map
    }
}

impl serde::Serialize for WriteMap {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut map = serializer.serialize_map(Some(self.len()))?;
        for line in &self.lines {
            let mut mask = line.mask;
            while mask != 0 {
                let bit = mask.trailing_zeros() as usize;
                mask &= mask - 1;
                map.serialize_entry(&(line.base + bit as u64), &line.data[bit])?;
            }
        }
        map.end()
    }
}
