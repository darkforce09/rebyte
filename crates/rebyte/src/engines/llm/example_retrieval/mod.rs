//! Semantic and structural retrieval of similar verified engine functions as prompt examples.

mod backfill;
mod embedding_client;
mod insn_ngram_index;
mod insn_ngram_math;
mod inspect_similar;
mod ranked_retrieval;
mod structural_features;
mod verified_corpus;

pub use backfill::{BackfillOptions, BackfillReport, run_backfill};
pub use embedding_client::{
    EMBED_BATCH_SIZE, build_batch_embed_request, call_batch_embed, embed_batch_with_fallback,
    parse_batch_embed_response,
};
pub use insn_ngram_index::{
    InsnNgramIndex, MAX_SIM_BYTES, MAX_SIM_CPP_CHARS, SimExemplar, SimMatch, best_similarity_score,
    nearest_by_instructions, record_accepted_insn_exemplar, warm_insn_index,
};
pub use insn_ngram_math::normalized_similarity;
pub use inspect_similar::inspect_similar_cmd;
pub use ranked_retrieval::{
    format_retrieved_examples, rank_candidates_from_data, retrieve_ranked,
    retrieve_similar_examples, retrieve_similar_examples_for_unit,
    retrieve_similar_examples_limited,
};
pub use structural_features::{
    EMBEDDING_DIM, EMBEDDING_MODELS, MAX_CPP_CHARS, PREFILTER_CANDIDATES, RankedExample,
    RankingMode, StructuralFeatures, TOP_K_EXAMPLES, build_embedding_text, cosine_similarity,
    extract_fun_addrs, extract_offsets, features_from_cpp, features_from_query, normalize_vector,
    sha256_hex, sorted_intersection_count, structural_similarity,
};
pub use verified_corpus::{
    META_EMBEDDING_DIM, META_EMBEDDING_MODEL, VerifiedCorpus, VerifiedFunction,
    record_accepted_function, scan_verified_sources, set_corpus_read_only, sync_corpus_features_in,
    warm_corpus,
};

#[cfg(test)]
mod tests;
