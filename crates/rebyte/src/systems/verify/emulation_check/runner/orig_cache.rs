//! Process-wide bounded cache of deterministic `orig` emulation runs keyed by full execution context.

use std::collections::HashMap;
use std::hash::Hasher;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use sha2::{Digest, Sha256};

static CACHE_POPULATED: AtomicBool = AtomicBool::new(false);

/// Lock-free check indicating whether any entry has been inserted into the global `orig_cache`.
#[inline]
pub(in crate::systems::verify::emulation_check) fn is_populated() -> bool {
    CACHE_POPULATED.load(Ordering::Relaxed)
}

use super::cache_key::digest_signature;
use crate::engines::binary::signature::Signature;
use crate::engines::emulator::{
    Call, FastMap, FastU64BuildHasher, FastU64Hasher, IndirectHint, Run,
};

const SHARDS: usize = 32;
const MAX_SHARD_ENTRIES: usize = 512;
/// Hard per-shard byte budget (32 * 2 MiB = 64 MiB process-wide cap).
const MAX_SHARD_BYTES: usize = 2 * 1024 * 1024;
/// Maximum estimated byte footprint for a single cached `Run` (skips giant loop/memset runs).
const MAX_ENTRY_BYTES: usize = 64 * 1024;

/// Estimates the heap footprint of a `Run` for bounded cache admission and eviction.
fn estimate_run_bytes(run: &Run) -> usize {
    let writes_bytes = run.writes.estimated_bytes();
    let calls_bytes = run
        .calls
        .capacity()
        .saturating_mul(std::mem::size_of::<Call>() + 64);
    let covered_bytes = run.covered.capacity().saturating_mul(24);
    std::mem::size_of::<Run>()
        .saturating_add(writes_bytes)
        .saturating_add(calls_bytes)
        .saturating_add(covered_bytes)
        .saturating_add(run.fault.capacity())
}

/// Lookup key for a cached deterministic `orig` run (never used with `Overrides` or tracing).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::systems::verify::emulation_check) struct OrigRunKey {
    pub(in crate::systems::verify::emulation_check) context: u128,
    pub(in crate::systems::verify::emulation_check) seed: u64,
    pub(in crate::systems::verify::emulation_check) hints_hash: u64,
    pub(in crate::systems::verify::emulation_check) block_limit: u64,
}

/// Cached `orig` run plus whether its `covered` block set was recorded during execution.
#[derive(Debug, Clone)]
struct CachedOrigRun {
    run: Arc<Run>,
    has_coverage: bool,
    tick: u64,
    bytes: usize,
}

struct CacheShard {
    entries: FastMap<OrigRunKey, CachedOrigRun>,
    tick: u64,
    bytes: usize,
}

impl CacheShard {
    fn new() -> Self {
        Self {
            entries: FastMap::with_hasher(FastU64BuildHasher::default()),
            tick: 0,
            bytes: 0,
        }
    }

    fn next_tick(&mut self) -> u64 {
        self.tick = self.tick.wrapping_add(1);
        self.tick
    }

    fn evict_for(&mut self, incoming_bytes: usize) {
        let mut evicted_rounds = 0u8;
        while (self.entries.len() >= MAX_SHARD_ENTRIES
            || self.bytes.saturating_add(incoming_bytes) > MAX_SHARD_BYTES)
            && !self.entries.is_empty()
        {
            if evicted_rounds >= 4 || self.entries.len() <= 1 {
                self.entries.clear();
                self.bytes = 0;
                return;
            }
            let target_len = (self.entries.len() / 2).max(1);
            let mut ticks: Vec<u64> = self.entries.values().map(|e| e.tick).collect();
            let split = self.entries.len().saturating_sub(target_len);
            let (_, pivot, _) = ticks.select_nth_unstable(split);
            let cutoff = *pivot;
            let mut kept_bytes = 0usize;
            self.entries.retain(|_, entry| {
                if entry.tick >= cutoff {
                    kept_bytes = kept_bytes.saturating_add(entry.bytes);
                    true
                } else {
                    false
                }
            });
            self.bytes = kept_bytes;
            evicted_rounds += 1;
        }
    }
}

fn shards() -> &'static [Mutex<CacheShard>; SHARDS] {
    static CACHE: OnceLock<[Mutex<CacheShard>; SHARDS]> = OnceLock::new();
    CACHE.get_or_init(|| std::array::from_fn(|_| Mutex::new(CacheShard::new())))
}

fn shard_index(key: &OrigRunKey) -> usize {
    let mixed = (key.context as u64)
        ^ ((key.context >> 64) as u64)
        ^ key.seed.wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ key.hints_hash
        ^ key.block_limit;
    (mixed as usize) & (SHARDS - 1)
}

/// Computes a 128-bit context hash over every input that affects deterministic `orig` execution.
#[allow(clippy::too_many_arguments)]
pub(in crate::systems::verify::emulation_check) fn compute_orig_context_hash(
    orig_id: u64,
    address: u64,
    size: usize,
    own: Option<&Signature>,
    signatures: &HashMap<u64, Signature>,
    indirect_stack_slots: usize,
    extra_ints: &[i64],
    extra_floats: &[f64],
    extra_ptrs: &[u64],
    extra_pointers: &[u64],
    signed_results: bool,
    counted_objects: bool,
    preserved_volatiles: &HashMap<u64, u16>,
    probes: &[u64],
    strict_float: bool,
) -> u128 {
    let mut digest = Sha256::new();
    digest.update(orig_id.to_le_bytes());
    digest.update(address.to_le_bytes());
    digest.update((size as u64).to_le_bytes());
    match own {
        Some(sig) => {
            digest.update([1u8]);
            digest_signature(&mut digest, sig);
        }
        None => digest.update([0u8]),
    }
    let mut sorted_sigs: Vec<(u64, &Signature)> =
        signatures.iter().map(|(&va, sig)| (va, sig)).collect();
    sorted_sigs.sort_unstable_by_key(|(va, _)| *va);
    digest.update((sorted_sigs.len() as u64).to_le_bytes());
    for (va, sig) in sorted_sigs {
        digest.update(va.to_le_bytes());
        digest_signature(&mut digest, sig);
    }
    digest.update((indirect_stack_slots as u64).to_le_bytes());
    digest.update((extra_ints.len() as u64).to_le_bytes());
    for &v in extra_ints {
        digest.update(v.to_le_bytes());
    }
    digest.update((extra_floats.len() as u64).to_le_bytes());
    for &f in extra_floats {
        digest.update(f.to_bits().to_le_bytes());
    }
    digest.update((extra_ptrs.len() as u64).to_le_bytes());
    for &p in extra_ptrs {
        digest.update(p.to_le_bytes());
    }
    digest.update((extra_pointers.len() as u64).to_le_bytes());
    for &p in extra_pointers {
        digest.update(p.to_le_bytes());
    }
    digest.update([u8::from(signed_results)]);
    digest.update([u8::from(counted_objects)]);
    let mut sorted_vol: Vec<(u64, u16)> = preserved_volatiles
        .iter()
        .map(|(&va, &mask)| (va, mask))
        .collect();
    sorted_vol.sort_unstable_by_key(|(va, _)| *va);
    digest.update((sorted_vol.len() as u64).to_le_bytes());
    for (va, mask) in sorted_vol {
        digest.update(va.to_le_bytes());
        digest.update(mask.to_le_bytes());
    }
    digest.update((probes.len() as u64).to_le_bytes());
    for &p in probes {
        digest.update(p.to_le_bytes());
    }
    digest.update([u8::from(strict_float)]);
    let out = digest.finalize();
    let mut lo_bytes = [0u8; 16];
    lo_bytes.copy_from_slice(&out[..16]);
    u128::from_le_bytes(lo_bytes)
}

/// Deterministic 64-bit hash of indirect call-site hints (`0` when empty or all `None`).
pub(in crate::systems::verify::emulation_check) fn hash_indirect_hints(
    hints: &[Option<IndirectHint>],
) -> u64 {
    if hints.iter().all(Option::is_none) {
        return 0;
    }
    let mut hasher = FastU64Hasher::default();
    hasher.write_usize(hints.len());
    for hint in hints {
        match hint {
            None => hasher.write_u8(0),
            Some(h) => {
                hasher.write_u8(1);
                hasher.write_u64(h.target);
                hasher.write_usize(h.slots.len());
                for &slot in &h.slots {
                    hasher.write_u8(slot.kind as u8);
                    hasher.write_u32(slot.bits);
                }
                hasher.write_usize(h.stack_write_caps.len());
                hasher.write(&h.stack_write_caps);
            }
        }
    }
    let hash = hasher.finish();
    if hash == 0 { 1 } else { hash }
}

/// Looks up a cached `orig` run; returns `Some` iff the entry satisfies `need_coverage`.
pub(in crate::systems::verify::emulation_check) fn get(
    key: OrigRunKey,
    need_coverage: bool,
) -> Option<Arc<Run>> {
    let shard = &shards()[shard_index(&key)];
    let mut guard = shard.lock().unwrap_or_else(|p| p.into_inner());
    let ok = guard
        .entries
        .get(&key)
        .is_some_and(|e| e.has_coverage || !need_coverage);
    if !ok {
        return None;
    }
    let tick = guard.next_tick();
    let entry = guard.entries.get_mut(&key)?;
    entry.tick = tick;
    Some(Arc::clone(&entry.run))
}

/// Inserts a cached `orig` run, upgrading an existing coverage-less entry when `has_coverage` is `true`.
/// Skips caching individual runs larger than [`MAX_ENTRY_BYTES`] to keep process RSS strictly bounded.
pub(in crate::systems::verify::emulation_check) fn insert(
    key: OrigRunKey,
    run: Arc<Run>,
    has_coverage: bool,
) {
    let bytes = estimate_run_bytes(&run);
    if bytes > MAX_ENTRY_BYTES {
        return;
    }
    let shard = &shards()[shard_index(&key)];
    let mut guard = shard.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((existing_has_cov, old_bytes)) =
        guard.entries.get(&key).map(|e| (e.has_coverage, e.bytes))
    {
        if has_coverage && !existing_has_cov {
            let tick = guard.next_tick();
            if let Some(entry) = guard.entries.get_mut(&key) {
                entry.run = run;
                entry.has_coverage = true;
                entry.tick = tick;
                entry.bytes = bytes;
            }
            guard.bytes = guard.bytes.saturating_sub(old_bytes).saturating_add(bytes);
        }
        return;
    }
    if guard.entries.len() >= MAX_SHARD_ENTRIES
        || guard.bytes.saturating_add(bytes) > MAX_SHARD_BYTES
    {
        guard.evict_for(bytes);
    }
    let tick = guard.next_tick();
    guard.entries.insert(
        key,
        CachedOrigRun {
            run,
            has_coverage,
            tick,
            bytes,
        },
    );
    guard.bytes = guard.bytes.saturating_add(bytes);
    CACHE_POPULATED.store(true, Ordering::Relaxed);
}
