//! Local zero-API instruction 3-gram + banded Levenshtein similarity index (`coddog`-style).
//!
//! Indexes 100% of verified engine functions (up to 16 KiB machine code / 12,000 C++ chars)
//! directly from `OrigImage` using `iced-x86`, returning the nearest verified exemplars in
//! `< 1 ms` with zero network calls.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{OnceLock, RwLock};

use super::insn_ngram_math::{
    decode_instruction_keys, length_compatible, normalized_similarity, pack_gram, seq_digest,
};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::ghidra_data;
use rebyte_core::source_sections::parse_cpp_sections;
use rebyte_core::{units as recipe, workspace as paths};

/// Maximum machine-code byte length indexed by the local instruction-ngram index.
pub const MAX_SIM_BYTES: usize = 16_384;
/// Maximum accepted C++ character length indexed in the local similarity index.
pub const MAX_SIM_CPP_CHARS: usize = 12_000;
/// 3-gram posting lists larger than this threshold carry little discriminative signal.
const COMMON_GRAM_CAP: usize = 3_500;
/// Number of inverted-index candidates scored exactly with banded Levenshtein.
const MAX_EXACT_CANDIDATES: usize = 48;

/// One indexed verified function in the local instruction-similarity store.
#[derive(Debug, Clone)]
pub struct SimExemplar {
    pub address: u64,
    pub area: String,
    pub unit_name: String,
    pub size: u64,
    pub cpp_code: String,
    pub seq: Vec<u16>,
    pub digest: u64,
}

/// One scored nearest-neighbor match returned by [`nearest_by_instructions`].
#[derive(Debug, Clone)]
pub struct SimMatch {
    pub score: f32,
    pub same_unit: bool,
    pub exemplar: SimExemplar,
}

/// Pure-Rust instruction 3-gram inverted index over verified functions.
#[derive(Default)]
pub struct InsnNgramIndex {
    vocab: HashMap<u64, u16>,
    items: Vec<SimExemplar>,
    by_addr: HashMap<u64, usize>,
    by_unit: HashMap<String, Vec<usize>>,
    grams: HashMap<u64, Vec<usize>>,
}

impl InsnNgramIndex {
    /// Tokenizes raw x86-64 machine code into normalized `(mnemonic, operand-kinds)` token IDs.
    pub fn tokenize(&mut self, bytes: &[u8], base_ip: u64, grow_vocab: bool) -> Vec<u16> {
        decode_instruction_keys(bytes, base_ip)
            .into_iter()
            .map(|key| {
                if let Some(&existing) = self.vocab.get(&key) {
                    existing
                } else if grow_vocab && self.vocab.len() < (u16::MAX as usize - 1) {
                    let next = self.vocab.len() as u16;
                    self.vocab.insert(key, next);
                    next
                } else {
                    0xF000 | ((key as u16) & 0x0FFF)
                }
            })
            .collect()
    }

    /// Inserts one verified function into the inverted index.
    pub fn insert_bytes(
        &mut self,
        address: u64,
        area: String,
        unit_name: String,
        size: u64,
        cpp_code: String,
        code_bytes: &[u8],
    ) {
        if code_bytes.is_empty()
            || code_bytes.len() > MAX_SIM_BYTES
            || cpp_code.trim().is_empty()
            || cpp_code.len() > MAX_SIM_CPP_CHARS
            || self.by_addr.contains_key(&address)
        {
            return;
        }
        let seq = self.tokenize(code_bytes, address, true);
        if seq.is_empty() {
            return;
        }
        let digest = seq_digest(&seq);
        let idx = self.items.len();
        self.by_addr.insert(address, idx);
        self.by_unit.entry(unit_name.clone()).or_default().push(idx);
        let mut seen_grams = HashSet::new();
        for win in seq.windows(3) {
            let g = pack_gram(win[0], win[1], win[2]);
            if seen_grams.insert(g) {
                let post = self.grams.entry(g).or_default();
                if post.len() <= COMMON_GRAM_CAP {
                    post.push(idx);
                }
            }
        }
        self.items.push(SimExemplar {
            address,
            area,
            unit_name,
            size,
            cpp_code,
            seq,
            digest,
        });
    }

    /// Queries top-`k` nearest verified exemplars for raw machine code `code_bytes`.
    pub fn query_nearest(
        &self,
        target_address: u64,
        target_unit: &str,
        code_bytes: &[u8],
        k: usize,
        floor: f32,
    ) -> Vec<SimMatch> {
        if k == 0 || code_bytes.is_empty() || self.items.is_empty() {
            return Vec::new();
        }
        let seq = self.tokenize_readonly(code_bytes, target_address);
        if seq.is_empty() {
            return Vec::new();
        }
        let n = seq.len();
        let mut counts: HashMap<usize, u32> = HashMap::new();
        let mut unique_grams = HashSet::new();
        for win in seq.windows(3) {
            let g = pack_gram(win[0], win[1], win[2]);
            if !unique_grams.insert(g) {
                continue;
            }
            if let Some(post) = self.grams.get(&g)
                && post.len() <= COMMON_GRAM_CAP
            {
                for &idx in post {
                    *counts.entry(idx).or_insert(0) += 1;
                }
            }
        }
        if !target_unit.is_empty()
            && let Some(same_unit_idxs) = self.by_unit.get(target_unit)
        {
            for &idx in same_unit_idxs.iter().take(24) {
                counts.entry(idx).or_insert(1);
            }
        }

        let mut cands: Vec<(f32, usize)> = if unique_grams.len() < 2 {
            self.items
                .iter()
                .enumerate()
                .filter(|(_, it)| {
                    it.address != target_address
                        && length_compatible(n, it.seq.len(), floor)
                        && it.seq.len().abs_diff(n) <= 3
                })
                .take(MAX_EXACT_CANDIDATES * 3)
                .map(|(i, _)| (1.0f32, i))
                .collect()
        } else {
            let my_grams = unique_grams.len().max(1) as f32;
            counts
                .into_iter()
                .filter_map(|(idx, overlap)| {
                    let it = &self.items[idx];
                    if it.address == target_address || !length_compatible(n, it.seq.len(), floor) {
                        return None;
                    }
                    let bonus = if !target_unit.is_empty() && it.unit_name == target_unit {
                        0.15
                    } else {
                        0.0
                    };
                    let denom = (my_grams + it.seq.len().saturating_sub(2) as f32).max(1.0);
                    Some((overlap as f32 / denom + bonus, idx))
                })
                .collect()
        };

        let cmp_prefilter = |a: &(f32, usize), b: &(f32, usize)| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.1.cmp(&b.1))
        };
        let cap = MAX_EXACT_CANDIDATES * 3;
        if cands.len() > cap {
            cands.select_nth_unstable_by(cap, cmp_prefilter);
            cands.truncate(cap);
        }
        cands.sort_unstable_by(cmp_prefilter);

        let mut scored: Vec<SimMatch> = Vec::with_capacity(k * 2);
        let mut seen_digests = HashSet::new();
        for (_, idx) in cands {
            let it = &self.items[idx];
            if !seen_digests.insert(it.digest) {
                continue;
            }
            let sim = normalized_similarity(&seq, &it.seq, floor);
            if sim >= floor {
                scored.push(SimMatch {
                    score: sim,
                    same_unit: !target_unit.is_empty() && it.unit_name == target_unit,
                    exemplar: it.clone(),
                });
                if scored.len() >= MAX_EXACT_CANDIDATES {
                    break;
                }
            }
        }
        scored.sort_by(|a, b| {
            let sa = a.score + if a.same_unit { 0.04 } else { 0.0 };
            let sb = b.score + if b.same_unit { 0.04 } else { 0.0 };
            sb.partial_cmp(&sa)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.exemplar.address.cmp(&b.exemplar.address))
        });
        scored.truncate(k);
        scored
    }

    fn tokenize_readonly(&self, bytes: &[u8], base_ip: u64) -> Vec<u16> {
        decode_instruction_keys(bytes, base_ip)
            .into_iter()
            .map(|key| {
                self.vocab
                    .get(&key)
                    .copied()
                    .unwrap_or(0xF000 | ((key as u16) & 0x0FFF))
            })
            .collect()
    }

    /// Number of verified functions currently indexed.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` when no verified functions are indexed.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    fn build_from_repo(root: &Path, image: &OrigImage) -> Self {
        let mut idx = Self::default();
        let Ok(units) = recipe::units(None) else {
            return idx;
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
                    || row.bytes == 0
                    || (row.bytes as usize) > MAX_SIM_BYTES
                {
                    continue;
                }
                let sections = file_cache.entry(row.source.clone()).or_insert_with(|| {
                    let path = paths::resolve_engine_path(root, &row.source);
                    let Ok(text) = std::fs::read_to_string(&path) else {
                        return HashMap::new();
                    };
                    parse_cpp_sections(&text).into_iter().collect()
                });
                let Some(cpp_code) = sections.get(&row.address) else {
                    continue;
                };
                if cpp_code.trim().is_empty() || cpp_code.len() > MAX_SIM_CPP_CHARS {
                    continue;
                }
                let Some(slice) = image.slice_at(row.address, row.bytes as usize) else {
                    continue;
                };
                idx.insert_bytes(
                    row.address,
                    unit.area.clone(),
                    unit.name.clone(),
                    row.bytes,
                    cpp_code.clone(),
                    slice,
                );
            }
        }
        idx
    }
}

const MAX_CACHED_CHECKOUTS: usize = 3;
type InsnCacheMap = HashMap<std::path::PathBuf, (u64, std::sync::Arc<RwLock<InsnNgramIndex>>)>;

static INSN_INDEX: OnceLock<std::sync::Mutex<InsnCacheMap>> = OnceLock::new();
static INSN_INDEX_TICK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn checkout_key() -> Option<std::path::PathBuf> {
    paths::root().ok().map(|r| paths::resolve_path(&r))
}

fn global_insn_index(image: &OrigImage) -> std::sync::Arc<RwLock<InsnNgramIndex>> {
    let Some(key) = checkout_key() else {
        return std::sync::Arc::new(RwLock::new(InsnNgramIndex::default()));
    };
    let map = INSN_INDEX.get_or_init(|| std::sync::Mutex::new(HashMap::new()));
    let tick = INSN_INDEX_TICK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    {
        let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((last, idx)) = guard.get_mut(&key) {
            *last = tick;
            return std::sync::Arc::clone(idx);
        }
    }
    let built = std::sync::Arc::new(RwLock::new(InsnNgramIndex::build_from_repo(&key, image)));
    let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((last, idx)) = guard.get_mut(&key) {
        *last = tick;
        return std::sync::Arc::clone(idx);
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
    guard.insert(key, (tick, std::sync::Arc::clone(&built)));
    built
}

/// Warms the active checkout's instruction 3-gram similarity index sequentially before worker fan-out.
pub fn warm_insn_index() {
    if let Ok(exe) = paths::executable()
        && let Ok(image) = OrigImage::load_cached(&exe)
    {
        let _ = global_insn_index(&image);
    }
}

/// Live-updates the active checkout's instruction 3-gram index when a function is accepted.
pub fn record_accepted_insn_exemplar(
    address: u64,
    area: &str,
    unit_name: &str,
    size: u64,
    cpp_code: &str,
) {
    let Some(key) = checkout_key() else {
        return;
    };
    let Some(map) = INSN_INDEX.get() else {
        return;
    };
    let lock = {
        let guard = map.lock().unwrap_or_else(|e| e.into_inner());
        guard.get(&key).map(|(_, idx)| std::sync::Arc::clone(idx))
    };
    let Some(lock) = lock else {
        return;
    };
    if size == 0 || (size as usize) > MAX_SIM_BYTES {
        return;
    }
    let Ok(exe) = paths::executable() else {
        return;
    };
    let Ok(image) = OrigImage::load_cached(&exe) else {
        return;
    };
    let Some(slice) = image.slice_at(address, size as usize) else {
        return;
    };
    if let Ok(mut guard) = lock.write() {
        guard.insert_bytes(
            address,
            area.to_string(),
            unit_name.to_string(),
            size,
            cpp_code.trim().to_string(),
            slice,
        );
    }
}

/// Queries the local instruction 3-gram index for top-`k` nearest verified exemplars (`< 1 ms`).
pub fn nearest_by_instructions(
    image: &OrigImage,
    target_address: u64,
    target_size: u64,
    target_unit: &str,
    k: usize,
    floor: f32,
) -> Vec<SimMatch> {
    if target_size == 0 || (target_size as usize) > MAX_SIM_BYTES || k == 0 {
        return Vec::new();
    }
    let Some(slice) = image.slice_at(target_address, target_size as usize) else {
        return Vec::new();
    };
    let index = global_insn_index(image);
    let Ok(guard) = index.read() else {
        return Vec::new();
    };
    guard.query_nearest(target_address, target_unit, slice, k, floor)
}

/// Returns the best similarity score (`0.0..=1.0`) against any verified function for yield ranking.
pub fn best_similarity_score(image: &OrigImage, address: u64, size: u64, unit_name: &str) -> f32 {
    nearest_by_instructions(image, address, size, unit_name, 1, 0.55)
        .first()
        .map(|m| m.score)
        .unwrap_or(0.0)
}

/// Formats local instruction-similarity matches into a concise prompt example section.
pub(super) fn format_sim_matches(matches: &[SimMatch], target_size: u64) -> String {
    if matches.is_empty() {
        return String::new();
    }
    let addrs: Vec<u64> = matches.iter().map(|m| m.exemplar.address).collect();
    let pseudos: HashMap<u64, String> = ghidra_data::pseudo_c_batch(&addrs)
        .unwrap_or_default()
        .into_iter()
        .filter(|(_, p)| p != "(no pseudo-C)")
        .collect();
    let max_cpp_clip = if target_size >= 500 { 1100 } else { 700 };
    let mut blocks = Vec::new();
    for m in matches {
        let ex = &m.exemplar;
        let pseudo_snippet = pseudos
            .get(&ex.address)
            .map(|p| {
                p.lines()
                    .filter(|l| !l.trim_start().starts_with("// ----"))
                    .collect::<Vec<_>>()
                    .join("\n")
                    .trim()
                    .chars()
                    .take(300)
                    .collect::<String>()
            })
            .unwrap_or_default();
        let cpp_snippet: String = ex.cpp_code.trim().chars().take(max_cpp_clip).collect();
        let tag = if m.same_unit { " [same class]" } else { "" };
        let mut block = format!(
            "### Example: `{}` (`{:#x}`, {} B, insn-similarity {:.2}{tag})",
            ex.unit_name, ex.address, ex.size, m.score
        );
        if !pseudo_snippet.is_empty() {
            block.push_str(&format!("\nGhidra pseudo-C:\n```c\n{pseudo_snippet}\n```"));
        }
        block.push_str(&format!("\nAccepted MSVC C++:\n```cpp\n{cpp_snippet}\n```"));
        blocks.push(block);
    }
    if blocks.is_empty() {
        String::new()
    } else {
        format!(
            "# Similar Verified Functions in This Engine (Use Their C++ Idioms)\n\n{}",
            blocks.join("\n\n")
        )
    }
}
