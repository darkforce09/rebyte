//! Structural fingerprints, bitmask encoding, cosine similarity, and canonical embedding text.

use sha2::{Digest as _, Sha256};

/// Ordered list of Gemini embedding models tried during batch embedding.
pub const EMBEDDING_MODELS: [&str; 2] = ["gemini-embedding-2", "gemini-embedding-001"];

/// Default output embedding dimension supported by Gemini Embedding models.
pub const EMBEDDING_DIM: usize = 256;

/// Maximum number of structural candidates used by the legacy prefilter baseline.
pub const PREFILTER_CANDIDATES: usize = 16;

/// Number of verified `(Ghidra pseudo-C -> Accepted C++)` examples injected into a prompt.
pub const TOP_K_EXAMPLES: usize = 2;

/// Maximum accepted-C++ snippet length included in the retrieval corpus.
pub const MAX_CPP_CHARS: usize = 900;

/// Retrieval ranking strategy (`rebyte inspect similar --compare-ranking`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RankingMode {
    /// Legacy baseline: top-16 structural prefilter, then `0.75 * cos + 0.25 * struct`.
    Prefilter75_25,
    /// Full-corpus exact cosine in Rust: `0.75 * cos + 0.25 * struct`.
    FullCorpus75_25,
    /// Full-corpus exact cosine in Rust: `0.65 * cos + 0.35 * struct`.
    FullCorpus65_35,
}

impl RankingMode {
    /// Returns the human-readable display label for this ranking strategy.
    pub fn label(self) -> &'static str {
        match self {
            Self::Prefilter75_25 => "baseline-prefilter16 (0.75*cos + 0.25*struct)",
            Self::FullCorpus75_25 => "full-corpus (0.75*cos + 0.25*struct)",
            Self::FullCorpus65_35 => "full-corpus (0.65*cos + 0.35*struct)",
        }
    }

    /// Returns the `(cosine_weight, structural_weight)` blending factors for this strategy.
    pub fn weights(self) -> (f32, f32) {
        match self {
            Self::Prefilter75_25 | Self::FullCorpus75_25 => (0.75, 0.25),
            Self::FullCorpus65_35 => (0.65, 0.35),
        }
    }
}

/// One ranked similarity candidate for `rebyte inspect similar` and prompt formatting.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RankedExample {
    pub address: u64,
    pub area: String,
    pub unit_name: String,
    pub size: u64,
    pub score: f32,
    pub cosine: Option<f32>,
    pub structural: f32,
}

/// Canonical lowercase hex SHA-256 digest of UTF-8 text (for `text_sha256` / `source_sha256`).
pub fn sha256_hex(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    rebyte_core::workspace::hex_bytes(&hasher.finalize())
}

/// Structural fingerprint of a function (extracted from either Ghidra pseudo-C +
/// assembly for a query function, or accepted C++ source for a corpus entry).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StructuralFeatures {
    pub is_ctor_vftable: bool,
    pub is_multi_vftable: bool,
    pub has_virtual_call: bool,
    pub has_float_sse: bool,
    pub has_interlocked: bool,
    pub has_string_or_alloc: bool,
    pub has_autoarray: bool,
    pub has_global_dat: bool,
    pub has_dllimport: bool,
    pub returns_this_or_ptr: bool,
    /// Sorted, deduplicated callee virtual addresses referenced by the function.
    pub callees: Vec<u64>,
    /// Sorted, deduplicated field offsets referenced by the function.
    pub field_offsets: Vec<u64>,
}

impl StructuralFeatures {
    /// Packs the boolean structural flags into a 64-bit bitmask.
    pub fn to_flags_mask(&self) -> u64 {
        let mut mask = 0u64;
        if self.is_ctor_vftable {
            mask |= 1 << 0;
        }
        if self.is_multi_vftable {
            mask |= 1 << 1;
        }
        if self.has_virtual_call {
            mask |= 1 << 2;
        }
        if self.has_float_sse {
            mask |= 1 << 3;
        }
        if self.has_interlocked {
            mask |= 1 << 4;
        }
        if self.has_string_or_alloc {
            mask |= 1 << 5;
        }
        if self.has_autoarray {
            mask |= 1 << 6;
        }
        if self.has_global_dat {
            mask |= 1 << 7;
        }
        if self.has_dllimport {
            mask |= 1 << 8;
        }
        if self.returns_this_or_ptr {
            mask |= 1 << 9;
        }
        mask
    }

    /// Restores [`StructuralFeatures`] from a packed flag bitmask plus callee and offset lists.
    pub fn from_flags_mask(mask: u64, mut callees: Vec<u64>, mut field_offsets: Vec<u64>) -> Self {
        callees.sort_unstable();
        callees.dedup();
        field_offsets.sort_unstable();
        field_offsets.dedup();
        Self {
            is_ctor_vftable: mask & (1 << 0) != 0,
            is_multi_vftable: mask & (1 << 1) != 0,
            has_virtual_call: mask & (1 << 2) != 0,
            has_float_sse: mask & (1 << 3) != 0,
            has_interlocked: mask & (1 << 4) != 0,
            has_string_or_alloc: mask & (1 << 5) != 0,
            has_autoarray: mask & (1 << 6) != 0,
            has_global_dat: mask & (1 << 7) != 0,
            has_dllimport: mask & (1 << 8) != 0,
            returns_this_or_ptr: mask & (1 << 9) != 0,
            callees,
            field_offsets,
        }
    }
}

/// Counts shared elements between two sorted, deduplicated slices in O(m + n) with zero allocations.
pub fn sorted_intersection_count(a: &[u64], b: &[u64]) -> usize {
    let (mut i, mut j, mut shared) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                shared += 1;
                i += 1;
                j += 1;
            }
        }
    }
    shared
}

/// Extracts all sorted, deduplicated `FUN_14<7 hex>` virtual addresses referenced in `text`.
pub fn extract_fun_addrs(text: &str) -> Vec<u64> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while at + 13 <= bytes.len() {
        if let Some(pos) = text[at..].find("FUN_14") {
            let start = at + pos + 4;
            if start + 9 <= bytes.len()
                && bytes[start..start + 9].iter().all(u8::is_ascii_hexdigit)
                && let Ok(hex) = std::str::from_utf8(&bytes[start..start + 9])
                && let Ok(addr) = u64::from_str_radix(hex, 16)
            {
                out.push(addr);
            }
            at = start + 2;
        } else {
            break;
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Extracts sorted, deduplicated `m_<hex>` field offsets in C++ or `+ 0x<hex>` offsets in pseudo-C.
pub fn extract_offsets(text: &str) -> Vec<u64> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut at = 0;
    while at + 2 < bytes.len() {
        let boundary_before =
            at == 0 || !(bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'_');
        if boundary_before && bytes[at] == b'm' && bytes[at + 1] == b'_' {
            let start = at + 2;
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
                end += 1;
            }
            if end > start
                && (end == bytes.len()
                    || !(bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_'))
                && let Ok(hex) = std::str::from_utf8(&bytes[start..end])
                && let Ok(off) = u64::from_str_radix(hex, 16)
            {
                out.push(off);
            }
            at = end.max(at + 2);
        } else if bytes[at..].starts_with(b"+ 0x") {
            let start = at + 4;
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
                end += 1;
            }
            if end > start
                && let Ok(hex) = std::str::from_utf8(&bytes[start..end])
                && let Ok(off) = u64::from_str_radix(hex, 16)
            {
                out.push(off);
            }
            at = end.max(at + 4);
        } else {
            at += 1;
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Extracts structural features from an open function's Ghidra pseudo-C and disassembly.
pub fn features_from_query(address: u64, pseudo: &str, listing: &str) -> StructuralFeatures {
    let vftable_count = pseudo.matches("vftable").count();
    let is_ctor_vftable = vftable_count > 0 || pseudo.contains("| ctor");
    let is_multi_vftable =
        pseudo.matches("= vftable").count() >= 2 || (is_ctor_vftable && vftable_count >= 3);
    let has_virtual_call = pseudo.contains("(**(code **)") || listing.contains("call qword ptr [");
    let has_float_sse = listing.contains("xmm")
        || listing.contains("maxss")
        || listing.contains("minss")
        || listing.contains("cvtss2si")
        || listing.contains("sqrtss")
        || pseudo.contains("float");
    let has_interlocked = listing.contains("lock ") || pseudo.contains("LOCK");
    let alloc_hex = rebyte_core::project::active().mem_alloc_hex_suffix();
    let has_string_or_alloc = alloc_hex.as_deref().is_some_and(|hex| pseudo.contains(hex))
        || pseudo.contains("strlen")
        || pseudo.contains("strcpy");
    let has_autoarray = pseudo.contains("1401ab880") || pseudo.contains("1403d4990");
    let has_global_dat = pseudo.contains("DAT_14");
    let has_dllimport = pseudo.contains("PTR_14") || pseudo.contains("__imp_");
    let returns_this_or_ptr = pseudo.contains("return param_1;") || is_ctor_vftable;
    let mut callees = extract_fun_addrs(pseudo);
    if let Ok(pos) = callees.binary_search(&address) {
        callees.remove(pos);
    }
    let field_offsets = extract_offsets(pseudo);
    StructuralFeatures {
        is_ctor_vftable,
        is_multi_vftable,
        has_virtual_call,
        has_float_sse,
        has_interlocked,
        has_string_or_alloc,
        has_autoarray,
        has_global_dat,
        has_dllimport,
        returns_this_or_ptr,
        callees,
        field_offsets,
    }
}

/// Extracts structural features from an accepted C++ function body in `src/`.
pub fn features_from_cpp(address: u64, cpp: &str) -> StructuralFeatures {
    let dat_vtable_stores = cpp.matches("= &DAT_14").count();
    let has_this_vtable = cpp.contains("*(void**)this")
        || cpp.contains("*(const void**)this")
        || (cpp.contains("static_cast<") && dat_vtable_stores > 0);
    let is_multi_vftable = cpp.contains("static_cast<") && dat_vtable_stores >= 2;
    let is_ctor_vftable = has_this_vtable || is_multi_vftable;
    let has_virtual_call = cpp.contains("->FUN_14") || cpp.contains("->v");
    let has_float_sse = cpp.contains("fmaxSS")
        || cpp.contains("fminSS")
        || cpp.contains("toInt")
        || cpp.contains("sqrtf")
        || cpp.contains("_mm_")
        || cpp.contains("float");
    let has_interlocked =
        cpp.contains("_Interlocked") || cpp.contains("AddRef") || cpp.contains("Release");
    let has_string_or_alloc =
        cpp.contains("RString") || cpp.contains("MemAlloc") || cpp.contains("MemFree");
    let has_autoarray = cpp.contains("AutoArray")
        || cpp.contains("1401ab880")
        || cpp.contains("Resize")
        || cpp.contains("Realloc");
    let has_global_dat = cpp.contains("DAT_14");
    let has_dllimport = cpp.contains("PTR_14") || cpp.contains("dllimport");
    let returns_this_or_ptr = cpp.contains("return this;");
    let mut callees = extract_fun_addrs(cpp);
    if let Ok(pos) = callees.binary_search(&address) {
        callees.remove(pos);
    }
    let field_offsets = extract_offsets(cpp);
    StructuralFeatures {
        is_ctor_vftable,
        is_multi_vftable,
        has_virtual_call,
        has_float_sse,
        has_interlocked,
        has_string_or_alloc,
        has_autoarray,
        has_global_dat,
        has_dllimport,
        returns_this_or_ptr,
        callees,
        field_offsets,
    }
}

/// Structural similarity in `[0.0, 1.0]` between a query function and an accepted
/// candidate function.
pub fn structural_similarity(
    query: &StructuralFeatures,
    query_size: u64,
    cand: &StructuralFeatures,
    cand_size: u64,
) -> f32 {
    let mut score = 0.0f32;
    let mut max_score = 4.0f32;

    // 1. High-weight structural pattern matches (constructors, multiple-inheritance vftables)
    if query.is_multi_vftable || cand.is_multi_vftable {
        max_score += 5.0;
        if query.is_multi_vftable && cand.is_multi_vftable {
            score += 5.0;
        }
    }
    if query.is_ctor_vftable || cand.is_ctor_vftable {
        max_score += 3.5;
        if query.is_ctor_vftable && cand.is_ctor_vftable {
            score += 3.5;
        }
    }

    // 2. Engine idiom flags
    for (q_flag, c_flag, weight) in [
        (query.has_autoarray, cand.has_autoarray, 2.5f32),
        (query.has_string_or_alloc, cand.has_string_or_alloc, 2.5),
        (query.has_interlocked, cand.has_interlocked, 2.0),
        (query.has_float_sse, cand.has_float_sse, 1.5),
        (query.has_virtual_call, cand.has_virtual_call, 1.2),
        (query.has_global_dat, cand.has_global_dat, 1.0),
        (query.has_dllimport, cand.has_dllimport, 1.5),
        (query.returns_this_or_ptr, cand.returns_this_or_ptr, 1.0),
    ] {
        if q_flag || c_flag {
            max_score += weight;
            if q_flag && c_flag {
                score += weight;
            }
        }
    }

    // 3. Direct callee overlap (functions calling the same engine helper)
    if !query.callees.is_empty() || !cand.callees.is_empty() {
        let shared = sorted_intersection_count(&query.callees, &cand.callees) as f32;
        if shared > 0.0 {
            max_score += 3.0;
            score += 3.0 * (shared / (query.callees.len().max(1) as f32)).min(1.0);
        }
    }

    // 4. Field offset overlap (functions touching the same struct/entity offsets)
    if !query.field_offsets.is_empty() || !cand.field_offsets.is_empty() {
        let shared = sorted_intersection_count(&query.field_offsets, &cand.field_offsets) as f32;
        if shared > 0.0 {
            max_score += 2.0;
            score += 2.0 * (shared / (query.field_offsets.len().max(1) as f32)).min(1.0);
        }
    }

    // 5. Byte-size proximity (up to 4.0 points)
    let lo = query_size.min(cand_size).max(1) as f32;
    let hi = query_size.max(cand_size).max(1) as f32;
    score += 4.0 * (lo / hi);

    (score / max_score).clamp(0.0, 1.0)
}

/// Normalizes a Ghidra pseudo-C snippet into a compact, canonical text for embedding
/// (replacing concrete hex addresses with `FUN_ADDR`/`DAT_ADDR` so structural semantics
/// dominate over random virtual addresses).
pub fn build_embedding_text(size: u64, features: &StructuralFeatures, pseudo: &str) -> String {
    let mut tags = Vec::new();
    if features.is_multi_vftable {
        tags.push("multi_vftable_ctor");
    } else if features.is_ctor_vftable {
        tags.push("vftable_ctor");
    }
    if features.has_autoarray {
        tags.push("autoarray");
    }
    if features.has_string_or_alloc {
        tags.push("rstring_alloc");
    }
    if features.has_interlocked {
        tags.push("interlocked_refcount");
    }
    if features.has_float_sse {
        tags.push("float_sse");
    }
    if features.has_virtual_call {
        tags.push("virtual_call");
    }
    if features.has_global_dat {
        tags.push("global_dat");
    }
    if features.has_dllimport {
        tags.push("dllimport");
    }
    if features.returns_this_or_ptr {
        tags.push("returns_this");
    }
    let body: Vec<&str> = pseudo
        .lines()
        .filter(|line| !line.trim_start().starts_with("// ----"))
        .collect();
    let trimmed_body: String = body.join("\n").chars().take(700).collect();
    format!(
        "size: {size} B | tags: {} | pseudo-c:\n{trimmed_body}",
        if tags.is_empty() {
            "plain".to_string()
        } else {
            tags.join(", ")
        }
    )
}

/// L2-normalizes an embedding vector in place so cosine similarity is a dot product.
pub fn normalize_vector(mut vec: Vec<f32>) -> Vec<f32> {
    let norm_sq: f32 = vec.iter().map(|v| v * v).sum();
    if norm_sq > 1e-12 {
        let inv = 1.0 / norm_sq.sqrt();
        for v in &mut vec {
            *v *= inv;
        }
    }
    vec
}

/// Cosine similarity between two L2-normalized vectors.
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}
