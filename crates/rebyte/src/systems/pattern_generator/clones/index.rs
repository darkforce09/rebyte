//! In-memory index of accepted exemplar functions keyed by exact and constant-varying skeleton hashes.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use super::super::MAX_CLONE_BYTES;
use super::skeleton::{FunctionSkeleton, MIN_CLONE_BYTES, compute_skeleton};
use super::skeleton_match::{skeletons_match_t3, skeletons_match_t23};
use crate::engines::binary::orig_image::OrigImage;
use rebyte_core::source_sections;
use rebyte_core::units as recipe;
use rebyte_core::workspace as paths;

/// Maximum accepted C++ character length indexed in the clone propagation store.
const MAX_CLONE_CPP_CHARS: usize = 32_000;

/// One indexed accepted exemplar function.
#[derive(Debug, Clone)]
pub(super) struct CloneExemplar {
    pub(super) address: u64,
    pub(super) area: String,
    pub(super) unit_name: String,
    pub(super) class_ident: Option<String>,
    pub(super) cpp_code: String,
    pub(super) skeleton: FunctionSkeleton,
}

/// In-memory index of accepted functions grouped by exact, constant-varying (T2),
/// offset-shifted (T3), and combined constant+offset (T2+T3) skeleton hashes.
#[derive(Default)]
pub(super) struct CloneIndex {
    exemplars: Vec<CloneExemplar>,
    buckets: HashMap<u64, Vec<usize>>,
    t2_buckets: HashMap<u64, Vec<usize>>,
    t3_buckets: HashMap<u64, Vec<usize>>,
    t23_buckets: HashMap<u64, Vec<usize>>,
    seen_addrs: HashSet<u64>,
}

impl CloneIndex {
    pub(super) fn insert(&mut self, exemplar: CloneExemplar) {
        if !self.seen_addrs.insert(exemplar.address) {
            return;
        }
        let idx = self.exemplars.len();
        let t1_hash = exemplar.skeleton.key_hash;
        let t2_hash = exemplar.skeleton.t2_key_hash;
        let t3_hash = exemplar.skeleton.t3_key_hash;
        let t23_hash = exemplar.skeleton.t23_key_hash;
        let has_t2_slots =
            !exemplar.skeleton.imm_slots.is_empty() || !exemplar.skeleton.const_slots.is_empty();
        let has_t3_slots = !exemplar.skeleton.disp_slots.is_empty();
        self.exemplars.push(exemplar);
        self.buckets.entry(t1_hash).or_default().push(idx);
        if has_t2_slots {
            self.t2_buckets.entry(t2_hash).or_default().push(idx);
        }
        if has_t3_slots {
            self.t3_buckets.entry(t3_hash).or_default().push(idx);
        }
        if has_t2_slots && has_t3_slots {
            self.t23_buckets.entry(t23_hash).or_default().push(idx);
        }
    }

    pub(super) fn lookup<'a>(&'a self, target: &FunctionSkeleton) -> Vec<&'a CloneExemplar> {
        let Some(bucket) = self.buckets.get(&target.key_hash) else {
            return Vec::new();
        };
        bucket
            .iter()
            .map(|&idx| &self.exemplars[idx])
            .filter(|ex| {
                ex.skeleton.insns == target.insns
                    && ex.skeleton.imm_slots == target.imm_slots
                    && ex.skeleton.const_slots == target.const_slots
            })
            .collect()
    }

    pub(super) fn lookup_t2<'a>(&'a self, target: &FunctionSkeleton) -> Vec<&'a CloneExemplar> {
        if target.imm_slots.is_empty() && target.const_slots.is_empty() {
            return Vec::new();
        }
        let Some(bucket) = self.t2_buckets.get(&target.t2_key_hash) else {
            return Vec::new();
        };
        bucket
            .iter()
            .map(|&idx| &self.exemplars[idx])
            .filter(|ex| {
                ex.skeleton.insns == target.insns
                    && (ex.skeleton.imm_slots != target.imm_slots
                        || ex.skeleton.const_slots != target.const_slots)
            })
            .collect()
    }

    pub(super) fn lookup_t3<'a>(&'a self, target: &FunctionSkeleton) -> Vec<&'a CloneExemplar> {
        if target.disp_slots.is_empty() {
            return Vec::new();
        }
        let Some(bucket) = self.t3_buckets.get(&target.t3_key_hash) else {
            return Vec::new();
        };
        bucket
            .iter()
            .map(|&idx| &self.exemplars[idx])
            .filter(|ex| skeletons_match_t3(&ex.skeleton, target))
            .collect()
    }

    pub(super) fn lookup_t23<'a>(&'a self, target: &FunctionSkeleton) -> Vec<&'a CloneExemplar> {
        if target.disp_slots.is_empty()
            || (target.imm_slots.is_empty() && target.const_slots.is_empty())
        {
            return Vec::new();
        }
        let Some(bucket) = self.t23_buckets.get(&target.t23_key_hash) else {
            return Vec::new();
        };
        bucket
            .iter()
            .map(|&idx| &self.exemplars[idx])
            .filter(|ex| skeletons_match_t23(&ex.skeleton, target))
            .collect()
    }

    /// Scans `units/` + `src/` sequentially (never nested Rayon) to build the initial index.
    pub(super) fn build_from_repo(root: &Path, image: &OrigImage) -> Self {
        let mut index = Self::default();
        let Ok(units) = recipe::units(None) else {
            return index;
        };
        let mut file_cache: HashMap<String, HashMap<u64, String>> = HashMap::new();
        for unit in units {
            if unit.area == "battleye" || unit.area == "cpp-runtime" {
                continue;
            }
            for row in &unit.rows {
                if !matches!(
                    row.state,
                    recipe::FunctionState::Identical
                        | recipe::FunctionState::Equivalent
                        | recipe::FunctionState::Generated
                ) || row.source.is_empty()
                    || (row.bytes as usize) < MIN_CLONE_BYTES
                    || row.bytes > MAX_CLONE_BYTES
                {
                    continue;
                }
                let sections = file_cache.entry(row.source.clone()).or_insert_with(|| {
                    let path = paths::resolve_engine_path(root, &row.source);
                    let Ok(text) = std::fs::read_to_string(&path) else {
                        return HashMap::new();
                    };
                    source_sections::parse_cpp_sections(&text)
                        .into_iter()
                        .collect()
                });
                let Some(cpp_code) = sections.get(&row.address) else {
                    continue;
                };
                if cpp_code.trim().is_empty() || cpp_code.len() > MAX_CLONE_CPP_CHARS {
                    continue;
                }
                let Some(skeleton) = compute_skeleton(image, row.address, row.bytes as usize)
                else {
                    continue;
                };
                let class_ident = detect_member_class(cpp_code, row.address);
                index.insert(CloneExemplar {
                    address: row.address,
                    area: unit.area.clone(),
                    unit_name: unit.name.clone(),
                    class_ident,
                    cpp_code: cpp_code.clone(),
                    skeleton,
                });
            }
        }
        index
    }
}

const MAX_CACHED_CHECKOUTS: usize = 3;
type CloneCacheMap = HashMap<PathBuf, (u64, Arc<RwLock<CloneIndex>>)>;

static CLONE_INDEX: OnceLock<Mutex<CloneCacheMap>> = OnceLock::new();
static CLONE_INDEX_TICK: AtomicU64 = AtomicU64::new(0);

fn checkout_key() -> Option<PathBuf> {
    paths::root().ok().map(|r| paths::resolve_path(&r))
}

pub(super) fn global_index(image: &OrigImage) -> Arc<RwLock<CloneIndex>> {
    let Some(key) = checkout_key() else {
        return Arc::new(RwLock::new(CloneIndex::default()));
    };
    let map = CLONE_INDEX.get_or_init(|| Mutex::new(HashMap::new()));
    let tick = CLONE_INDEX_TICK.fetch_add(1, Ordering::Relaxed);
    {
        let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((last, idx)) = guard.get_mut(&key) {
            *last = tick;
            return Arc::clone(idx);
        }
    }
    let built = Arc::new(RwLock::new(CloneIndex::build_from_repo(&key, image)));
    let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((last, idx)) = guard.get_mut(&key) {
        *last = tick;
        return Arc::clone(idx);
    }
    while guard.len() >= MAX_CACHED_CHECKOUTS {
        let Some(oldest) = guard
            .iter()
            .min_by_key(|(_, (t, _))| *t)
            .map(|(k, _)| k.clone())
        else {
            break;
        };
        guard.remove(&oldest);
    }
    guard.insert(key, (tick, Arc::clone(&built)));
    built
}

/// Ensures the active checkout's clone index is built sequentially before entering a
/// parallel worker pool (avoiding lock contention on worker threads).
pub fn warm_index(image: &OrigImage) {
    let _ = global_index(image);
}

/// Warms the global clone index from the cached original executable unless clone propagation
/// is off in the running ladder.
pub fn warm_clone_index() {
    if !super::super::clones_on() {
        return;
    }
    if let Ok(exe) = paths::executable()
        && let Ok(image) = OrigImage::load_cached(&exe)
    {
        warm_index(&image);
    }
}

/// Live-updates the active checkout's in-memory clone index when a function is accepted,
/// stripping any leading `// ---- 0x...` section banner so instantiated clones stay clean.
pub fn record_accepted_clone(
    image: &OrigImage,
    address: u64,
    area: &str,
    unit_name: &str,
    size: u64,
    cpp_code: &str,
) {
    let clean_code = source_sections::strip_leading_section_headers(cpp_code);
    if (size as usize) < MIN_CLONE_BYTES
        || size > MAX_CLONE_BYTES
        || clean_code.trim().is_empty()
        || clean_code.len() > MAX_CLONE_CPP_CHARS
    {
        return;
    }
    let Some(key) = checkout_key() else {
        return;
    };
    let Some(map) = CLONE_INDEX.get() else {
        return;
    };
    let lock = {
        let guard = map.lock().unwrap_or_else(|e| e.into_inner());
        guard.get(&key).map(|(_, idx)| Arc::clone(idx))
    };
    let Some(lock) = lock else {
        return;
    };
    let Some(skeleton) = compute_skeleton(image, address, size as usize) else {
        return;
    };
    let class_ident = detect_member_class(clean_code, address);
    if let Ok(mut guard) = lock.write() {
        guard.insert(CloneExemplar {
            address,
            area: area.to_string(),
            unit_name: unit_name.to_string(),
            class_ident,
            cpp_code: clean_code.to_string(),
            skeleton,
        });
    }
}

/// Computes open-only T2 clone cluster sizes across `units` (`address -> open twins sharing its
/// T2 skeleton`). Used by the yield-ranked queue so solving 1 representative unlocks N twins at 0 tokens.
pub fn compute_open_cluster_sizes(
    units: &[recipe::UnitFile],
    image: &OrigImage,
) -> HashMap<u64, usize> {
    let mut by_hash: HashMap<u64, Vec<u64>> = HashMap::new();
    for unit in units {
        for row in &unit.rows {
            if row.state != recipe::FunctionState::Open
                || (row.bytes as usize) < MIN_CLONE_BYTES
                || row.bytes > MAX_CLONE_BYTES
            {
                continue;
            }
            if let Some(skel) = compute_skeleton(image, row.address, row.bytes as usize) {
                by_hash
                    .entry(skel.t2_key_hash)
                    .or_default()
                    .push(row.address);
            }
        }
    }
    let mut sizes = HashMap::new();
    for addrs in by_hash.into_values() {
        let count = addrs.len();
        if count > 1 {
            for addr in addrs {
                sizes.insert(addr, count);
            }
        }
    }
    sizes
}

/// Detects `ClassName::FUN_<addr>` in `cpp_code`, returning `Some("ClassName")` for
/// member function definitions and `None` for free functions.
pub(super) fn detect_member_class(cpp_code: &str, address: u64) -> Option<String> {
    let target = format!("::FUN_{address:x}");
    let pos = cpp_code.find(&target)?;
    let before = &cpp_code[..pos];
    let bytes = before.as_bytes();
    let mut start = bytes.len();
    while start > 0 && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_') {
        start -= 1;
    }
    if start == bytes.len() {
        return None;
    }
    let ident = &before[start..];
    if ident.starts_with("l0_") {
        return None;
    }
    Some(ident.to_string())
}
