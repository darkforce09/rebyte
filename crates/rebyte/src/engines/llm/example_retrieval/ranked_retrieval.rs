//! Full-corpus local structural + cached-cosine retrieval and prompt example formatting.

use std::collections::HashMap;

use super::structural_features::{
    PREFILTER_CANDIDATES, RankedExample, RankingMode, StructuralFeatures, TOP_K_EXAMPLES,
    build_embedding_text, cosine_similarity, features_from_query, sha256_hex,
    structural_similarity,
};
use super::verified_corpus::{VerifiedFunction, embeddings_disabled, load_or_init_corpus};
use crate::engines::ghidra_data;

/// Ranks verified corpus examples against one query function under `mode`.
pub fn rank_candidates_from_data(
    target_address: u64,
    target_size: u64,
    query_features: &StructuralFeatures,
    query_vec: Option<&[f32]>,
    entries: &HashMap<u64, VerifiedFunction>,
    vectors: &HashMap<u64, (String, Vec<f32>)>,
    mode: RankingMode,
) -> Vec<(RankedExample, VerifiedFunction)> {
    rank_top_k_from_data(
        target_address,
        target_size,
        query_features,
        query_vec,
        entries,
        vectors,
        mode,
        None,
    )
}

/// Scores candidates into a compact tuple buffer, selects top `top_n` via `select_nth_unstable_by`
/// when bounded, sorts only the winners, and clones [`VerifiedFunction`] only for those winners.
#[allow(clippy::too_many_arguments)]
pub(super) fn rank_top_k_from_data(
    target_address: u64,
    target_size: u64,
    query_features: &StructuralFeatures,
    query_vec: Option<&[f32]>,
    entries: &HashMap<u64, VerifiedFunction>,
    vectors: &HashMap<u64, (String, Vec<f32>)>,
    mode: RankingMode,
    top_n: Option<usize>,
) -> Vec<(RankedExample, VerifiedFunction)> {
    if top_n == Some(0) {
        return Vec::new();
    }
    let (w_cos, w_struct) = mode.weights();
    let only_embedded =
        mode != RankingMode::Prefilter75_25 && query_vec.is_some() && vectors.len() >= 100;

    let mut scored: Vec<(f32, Option<f32>, f32, u64)> = if mode == RankingMode::Prefilter75_25 {
        let mut struct_scores: Vec<(f32, u64)> = entries
            .values()
            .filter(|e| e.address != target_address)
            .map(|e| {
                (
                    structural_similarity(query_features, target_size, &e.features, e.size),
                    e.address,
                )
            })
            .collect();
        let cmp = |a: &(f32, u64), b: &(f32, u64)| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.1.cmp(&b.1))
        };
        if struct_scores.len() > PREFILTER_CANDIDATES {
            struct_scores.select_nth_unstable_by(PREFILTER_CANDIDATES, cmp);
            struct_scores.truncate(PREFILTER_CANDIDATES);
        }
        struct_scores.sort_unstable_by(cmp);
        struct_scores
            .into_iter()
            .map(|(struct_sim, addr)| {
                let (score, cosine) =
                    if let (Some(qv), Some((_, cv))) = (query_vec, vectors.get(&addr)) {
                        let cos = cosine_similarity(qv, cv).max(0.0);
                        (w_cos * cos + w_struct * struct_sim, Some(cos))
                    } else {
                        (struct_sim, None)
                    };
                (score, cosine, struct_sim, addr)
            })
            .collect()
    } else {
        entries
            .values()
            .filter(|e| {
                e.address != target_address && (!only_embedded || vectors.contains_key(&e.address))
            })
            .map(|e| {
                let struct_sim =
                    structural_similarity(query_features, target_size, &e.features, e.size);
                let (score, cosine) =
                    if let (Some(qv), Some((_, cv))) = (query_vec, vectors.get(&e.address)) {
                        let cos = cosine_similarity(qv, cv).max(0.0);
                        (w_cos * cos + w_struct * struct_sim, Some(cos))
                    } else {
                        (struct_sim, None)
                    };
                (score, cosine, struct_sim, e.address)
            })
            .collect()
    };

    let cmp_final = |a: &(f32, Option<f32>, f32, u64), b: &(f32, Option<f32>, f32, u64)| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.3.cmp(&b.3))
    };
    if let Some(k) = top_n
        && scored.len() > k
    {
        scored.select_nth_unstable_by(k, cmp_final);
        scored.truncate(k);
    }
    scored.sort_unstable_by(cmp_final);

    scored
        .into_iter()
        .filter_map(|(score, cosine, structural, addr)| {
            let entry = entries.get(&addr)?;
            Some((
                RankedExample {
                    address: entry.address,
                    area: entry.area.clone(),
                    unit_name: entry.unit_name.clone(),
                    size: entry.size,
                    score,
                    cosine,
                    structural,
                },
                entry.clone(),
            ))
        })
        .collect()
}

/// Retrieves the top verified `(Ghidra pseudo-C -> Accepted C++)` examples for a target function
/// using the local zero-API `coddog` instruction 3-gram index (`< 1 ms`, 100% corpus coverage).
/// Toggleable via `profile.examples` and `REBYTE_NO_EMBEDDINGS`; placed strictly below `# Task`.
#[allow(clippy::too_many_arguments)]
pub fn retrieve_similar_examples_for_unit(
    image: &crate::engines::binary::orig_image::OrigImage,
    target_address: u64,
    target_size: u64,
    target_unit: &str,
    _target_pseudo: &str,
    _target_listing: &str,
    limit: usize,
    min_score: f32,
) -> String {
    if embeddings_disabled() || limit == 0 {
        return String::new();
    }
    let matches = super::insn_ngram_index::nearest_by_instructions(
        image,
        target_address,
        target_size,
        target_unit,
        limit,
        min_score.max(0.50),
    );
    if matches.is_empty() {
        return String::new();
    }
    super::insn_ngram_index::format_sim_matches(&matches, target_size)
}

/// Retrieves the top `TOP_K_EXAMPLES` verified `(Ghidra pseudo-C -> Accepted C++)`
/// examples from the repository for `target_address` using zero-network local ranking.
pub fn retrieve_similar_examples(
    target_address: u64,
    target_size: u64,
    target_pseudo: &str,
    target_listing: &str,
) -> String {
    retrieve_similar_examples_limited(
        target_address,
        target_size,
        target_pseudo,
        target_listing,
        TOP_K_EXAMPLES,
        0.45,
    )
}

/// Like [`retrieve_similar_examples`], with explicit `(limit, min_score)` controls.
/// Runs strictly locally in memory (never stalling generation on external embedding HTTP).
pub fn retrieve_similar_examples_limited(
    target_address: u64,
    target_size: u64,
    target_pseudo: &str,
    target_listing: &str,
    limit: usize,
    min_score: f32,
) -> String {
    if embeddings_disabled() || limit == 0 {
        return String::new();
    }
    let query_features = features_from_query(target_address, target_pseudo, target_listing);
    let query_text = build_embedding_text(target_size, &query_features, target_pseudo);
    let query_sha = sha256_hex(&query_text);
    let lock = load_or_init_corpus();
    let ranked = {
        let Ok(guard) = lock.read() else {
            return String::new();
        };
        let Some(corpus) = guard.as_ref() else {
            return String::new();
        };
        if corpus.entries.is_empty() {
            return String::new();
        }
        let qv = corpus
            .vectors
            .get(&target_address)
            .filter(|(sha, v)| sha == &query_sha && v.len() == corpus.active_dim)
            .map(|(_, v)| v.as_slice());
        rank_top_k_from_data(
            target_address,
            target_size,
            &query_features,
            qv,
            &corpus.entries,
            &corpus.vectors,
            RankingMode::FullCorpus75_25,
            Some(limit),
        )
    };
    if ranked.is_empty() {
        return String::new();
    }
    let addrs: Vec<u64> = ranked
        .iter()
        .take(limit)
        .map(|(item, _)| item.address)
        .collect();
    let pseudos: HashMap<u64, String> = ghidra_data::pseudo_c_batch(&addrs)
        .unwrap_or_default()
        .into_iter()
        .filter(|(_, p)| p != "(no pseudo-C)")
        .collect();
    let pairs: Vec<(f32, VerifiedFunction)> = ranked
        .into_iter()
        .take(limit)
        .map(|(item, entry)| (item.score, entry))
        .collect();
    format_retrieved_examples_with_min(&pairs, &pseudos, limit, min_score)
}

/// Retrieves top-`top_n` ranked verified examples under `mode` strictly locally (using any
/// cached vectors already in `rebyte.db` plus structural similarity, with zero external HTTP calls).
pub fn retrieve_ranked(
    target_address: u64,
    target_size: u64,
    target_pseudo: &str,
    target_listing: &str,
    mode: RankingMode,
    top_n: usize,
) -> Vec<(RankedExample, VerifiedFunction)> {
    let query_features = features_from_query(target_address, target_pseudo, target_listing);
    let query_text = build_embedding_text(target_size, &query_features, target_pseudo);
    let query_sha = sha256_hex(&query_text);

    let lock = load_or_init_corpus();
    let Ok(guard) = lock.read() else {
        return Vec::new();
    };
    let Some(corpus) = guard.as_ref() else {
        return Vec::new();
    };
    if corpus.entries.is_empty() {
        return Vec::new();
    }
    let query_vec = corpus
        .vectors
        .get(&target_address)
        .filter(|(sha, v)| sha == &query_sha && v.len() == corpus.active_dim)
        .map(|(_, v)| v.as_slice());
    rank_top_k_from_data(
        target_address,
        target_size,
        &query_features,
        query_vec,
        &corpus.entries,
        &corpus.vectors,
        mode,
        Some(top_n),
    )
}

/// Formats the top `limit` retrieved functions into a compact prompt section.
pub fn format_retrieved_examples(
    ranked: &[(f32, VerifiedFunction)],
    pseudos: &HashMap<u64, String>,
    limit: usize,
) -> String {
    format_retrieved_examples_with_min(ranked, pseudos, limit, 0.45)
}

fn format_retrieved_examples_with_min(
    ranked: &[(f32, VerifiedFunction)],
    pseudos: &HashMap<u64, String>,
    limit: usize,
    min_score: f32,
) -> String {
    let mut blocks = Vec::new();
    for (score, entry) in ranked.iter().take(limit) {
        if *score < min_score {
            continue;
        }
        let pseudo_snippet = pseudos
            .get(&entry.address)
            .map(|p| {
                p.lines()
                    .filter(|l| !l.trim_start().starts_with("// ----"))
                    .collect::<Vec<_>>()
                    .join("\n")
                    .trim()
                    .chars()
                    .take(260)
                    .collect::<String>()
            })
            .unwrap_or_default();
        let cpp_snippet: String = entry.cpp_code.trim().chars().take(650).collect();
        let mut block = format!(
            "### Example: `{}` (`{:#x}`, {} B, similarity {:.2})",
            entry.unit_name, entry.address, entry.size, score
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
