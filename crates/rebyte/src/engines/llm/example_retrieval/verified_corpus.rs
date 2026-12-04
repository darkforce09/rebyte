//! Local verified function corpus and in-memory instruction n-gram updates.
//!
//! Mandatory background Gemini semantic embedding backfill/sync is retired; prompt example
//! retrieval uses the zero-API local instruction 3-gram index (`insn_ngram_index`) while
//! preserving read-only compatibility with any cached `embeddings` rows.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

use rebyte_storage::{CorpusFeatureRecord, Database};

use super::structural_features::{
    EMBEDDING_DIM, EMBEDDING_MODELS, MAX_CPP_CHARS, StructuralFeatures, features_from_cpp,
    sha256_hex,
};
use crate::engines::ghidra_data::{self, GhidraFn};
use rebyte_core::source_sections::parse_cpp_sections;
use rebyte_core::{db_access as store, workspace as paths};

/// SQLite `meta` key naming the active embedding model stored in `embeddings`.
pub const META_EMBEDDING_MODEL: &str = "embedding_model";
/// SQLite `meta` key naming the active vector dimension stored in `embeddings`.
pub const META_EMBEDDING_DIM: &str = "embedding_dim";

/// One accepted function in the in-memory corpus.
#[derive(Debug, Clone)]
pub struct VerifiedFunction {
    pub address: u64,
    pub area: String,
    pub unit_name: String,
    pub size: u64,
    pub cpp_code: String,
    pub features: StructuralFeatures,
}

/// In-memory corpus of verified functions plus cached embedding vectors loaded from `rebyte.db`.
pub struct VerifiedCorpus {
    pub entries: HashMap<u64, VerifiedFunction>,
    pub active_model: String,
    pub active_dim: usize,
    /// `address -> (text_sha256, normalized vector)` for `(active_model, active_dim)`.
    pub vectors: HashMap<u64, (String, Vec<f32>)>,
    pub disabled_models: BTreeSet<String>,
}

impl Default for VerifiedCorpus {
    fn default() -> Self {
        Self::new()
    }
}

impl VerifiedCorpus {
    /// Creates an empty in-memory verified corpus configured with the default embedding model and dimension.
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
            active_model: EMBEDDING_MODELS[0].to_string(),
            active_dim: EMBEDDING_DIM,
            vectors: HashMap::new(),
            disabled_models: BTreeSet::new(),
        }
    }
}

static CORPUS: OnceLock<RwLock<Option<VerifiedCorpus>>> = OnceLock::new();

pub(super) fn embeddings_disabled() -> bool {
    rebyte_core::config::env().no_embeddings
}

/// Initializes the local zero-API instruction 3-gram similarity index once sequentially before
/// entering parallel worker threads (no `corpus_features` DB sync or external embedding calls).
pub fn warm_corpus() {
    if !embeddings_disabled() {
        super::insn_ngram_index::warm_insn_index();
    }
}

/// Scans all `engine/src/<area>/*.cpp` files sequentially to build the verified corpus
/// (`<= 900` chars per accepted function).
pub fn scan_verified_sources(
    src_root: &Path,
    export_map: Option<&HashMap<u64, GhidraFn>>,
) -> HashMap<u64, VerifiedFunction> {
    let Ok(area_dirs) = std::fs::read_dir(src_root) else {
        return HashMap::new();
    };
    let mut areas: Vec<(String, PathBuf)> = area_dirs
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let is_dir = entry
                .file_type()
                .map(|ft| ft.is_dir() || (ft.is_symlink() && path.is_dir()))
                .unwrap_or_else(|_| path.is_dir());
            if !is_dir {
                return None;
            }
            Some((entry.file_name().to_string_lossy().into_owned(), path))
        })
        .collect();
    areas.sort_by(|a, b| a.0.cmp(&b.0));

    let mut entries = HashMap::new();
    for (area, area_path) in areas {
        let Ok(rd) = std::fs::read_dir(&area_path) else {
            continue;
        };
        let mut files: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("cpp"))
            .collect();
        files.sort();
        for path in files {
            let unit_name = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            for (addr, code) in parse_cpp_sections(&text) {
                if code.len() > MAX_CPP_CHARS || code.is_empty() {
                    continue;
                }
                let size = export_map
                    .and_then(|m| m.get(&addr))
                    .map(|info| info.bytes)
                    .unwrap_or((code.len() as u64 / 3).max(16));
                let features = features_from_cpp(addr, &code);
                entries.insert(
                    addr,
                    VerifiedFunction {
                        address: addr,
                        area: area.clone(),
                        unit_name: unit_name.clone(),
                        size,
                        cpp_code: code,
                        features,
                    },
                );
            }
        }
    }
    entries
}

pub(super) fn to_corpus_feature_record(entry: &VerifiedFunction) -> CorpusFeatureRecord {
    CorpusFeatureRecord {
        address: entry.address,
        area: entry.area.clone(),
        unit_name: entry.unit_name.clone(),
        size: entry.size,
        source_sha256: sha256_hex(&entry.cpp_code),
        cpp_code: entry.cpp_code.clone(),
        is_ctor_vftable: entry.features.is_ctor_vftable,
        is_multi_vftable: entry.features.is_multi_vftable,
        has_virtual_call: entry.features.has_virtual_call,
        has_float_sse: entry.features.has_float_sse,
        has_interlocked: entry.features.has_interlocked,
        has_string_or_alloc: entry.features.has_string_or_alloc,
        has_autoarray: entry.features.has_autoarray,
        has_global_dat: entry.features.has_global_dat,
        has_dllimport: entry.features.has_dllimport,
        returns_this_or_ptr: entry.features.returns_this_or_ptr,
        callees: entry.features.callees.clone(),
        field_offsets: entry.features.field_offsets.clone(),
    }
}

static CORPUS_READ_ONLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Stops this process from writing refreshed corpus features into `rebyte.db`; ranking still
/// reads the current `engine/src/` scan, so retrieved examples are unchanged.
pub fn set_corpus_read_only() {
    CORPUS_READ_ONLY.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Scans `engine/src/` and synchronizes changed entries into `rebyte.db` `corpus_features`.
pub fn sync_corpus_features_in(
    root: &Path,
    db_path: &Path,
    export_map: Option<&HashMap<u64, GhidraFn>>,
) -> HashMap<u64, VerifiedFunction> {
    let entries = scan_verified_sources(&paths::engine_src_dir(root), export_map);
    if entries.is_empty() {
        return entries;
    }
    let existing_sha: HashMap<u64, String> = if db_path.is_file()
        && let Ok(db) = Database::open_ro(db_path)
        && let Ok(hashes) = db.corpus_features().load_hashes()
    {
        hashes
    } else {
        HashMap::new()
    };
    let mut dirty = Vec::new();
    for entry in entries.values() {
        let sha = sha256_hex(&entry.cpp_code);
        if existing_sha.get(&entry.address).map(String::as_str) != Some(sha.as_str()) {
            dirty.push(to_corpus_feature_record(entry));
        }
    }
    if !dirty.is_empty() && !CORPUS_READ_ONLY.load(std::sync::atomic::Ordering::Relaxed) {
        let _ = store::write_db_at(db_path, move |db| {
            db.corpus_features().upsert_batch(&dirty)?;
            Ok(())
        });
    }
    entries
}

pub(super) fn read_embedding_meta(db: &Database) -> (String, usize) {
    let model = db
        .meta()
        .get(META_EMBEDDING_MODEL)
        .ok()
        .flatten()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| EMBEDDING_MODELS[0].to_string());
    let dim = db
        .meta()
        .get(META_EMBEDDING_DIM)
        .ok()
        .flatten()
        .and_then(|s| s.trim().parse::<usize>().ok())
        .filter(|&d| d > 0)
        .unwrap_or(EMBEDDING_DIM);
    (model, dim)
}

pub(super) fn load_or_init_corpus() -> &'static RwLock<Option<VerifiedCorpus>> {
    CORPUS.get_or_init(|| {
        let mut corpus = VerifiedCorpus::new();
        if let Ok(root) = paths::root() {
            let db_path = store::db_path_for(&root);
            let export_map = ghidra_data::ghidra_functions().ok();
            corpus.entries = sync_corpus_features_in(&root, &db_path, export_map.as_deref());
            if db_path.is_file()
                && let Ok(db) = Database::open_ro(&db_path)
            {
                let (model, dim) = read_embedding_meta(&db);
                corpus.active_model = model.clone();
                corpus.active_dim = dim;
                if let Ok(vecs) = db.embeddings().load_for_model_dim(&model, dim) {
                    corpus.vectors = vecs
                        .into_iter()
                        .map(|r| (r.address, (r.text_sha256, r.vector)))
                        .collect();
                }
            }
        }
        RwLock::new(Some(corpus))
    })
}

/// Applies newly embedded vectors for `used_model` into `corpus`, returning `true` when
/// `corpus.active_model` matches (or legitimately switched) and SQLite `meta` should update.
///
/// Returns `false` on transient fallback while `corpus.active_model` is not disabled and
/// `corpus.vectors` is non-empty, preventing vector-cache wipes and mixed-space queries.
#[cfg(test)]
pub(super) fn apply_embedded_vectors(
    corpus: &mut VerifiedCorpus,
    used_model: &str,
    disabled_models: &BTreeSet<String>,
    newly_embedded: &[(u64, String, Vec<f32>)],
) -> bool {
    corpus
        .disabled_models
        .extend(disabled_models.iter().cloned());
    if corpus.active_model != used_model {
        let active_disabled = corpus.disabled_models.contains(&corpus.active_model);
        if !active_disabled && !corpus.vectors.is_empty() {
            return false;
        }
        corpus.active_model = used_model.to_string();
        corpus.vectors.clear();
    }
    for (addr, sha, vec) in newly_embedded {
        corpus.vectors.insert(*addr, (sha.clone(), vec.clone()));
    }
    true
}

/// Records a newly accepted function into the local zero-API instruction 3-gram index immediately.
/// Mandatory background `corpus_features` sync and external Gemini embedding calls are retired.
pub fn record_accepted_function(
    address: u64,
    area: &str,
    unit_name: &str,
    size: u64,
    cpp_code: &str,
) {
    if embeddings_disabled() {
        return;
    }
    let trimmed = cpp_code.trim();
    if trimmed.is_empty() {
        return;
    }
    super::insn_ngram_index::record_accepted_insn_exemplar(address, area, unit_name, size, trimmed);
}
