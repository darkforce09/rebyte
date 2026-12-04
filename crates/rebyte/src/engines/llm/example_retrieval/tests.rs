//! Unit tests for embedding clients, structural features, corpus scanning, and example ranking.

use std::collections::HashMap;

use serde_json::{Value, json};

use super::*;

#[test]
fn batch_embed_request_and_response_normalize_vectors() {
    let req = build_batch_embed_request("gemini-embedding-2", 768, &["hello".to_string()]);
    assert_eq!(
        req["requests"][0]["model"],
        Value::String("models/gemini-embedding-2".to_string())
    );
    assert_eq!(req["requests"][0]["outputDimensionality"], Value::from(768));

    let raw = json!({
        "embeddings": [
            {"values": [3.0, 4.0]},
            {"values": [0.0, 5.0]}
        ]
    })
    .to_string();
    let vecs = parse_batch_embed_response(&raw).unwrap();
    assert_eq!(vecs.len(), 2);
    assert!((vecs[0][0] - 0.6).abs() < 1e-5);
    assert!((vecs[0][1] - 0.8).abs() < 1e-5);
    assert!((cosine_similarity(&vecs[0], &vecs[1]) - 0.8).abs() < 1e-5);
}

#[test]
fn structural_features_bitmask_round_trips_losslessly() {
    let f = StructuralFeatures {
        is_ctor_vftable: true,
        is_multi_vftable: true,
        has_virtual_call: false,
        has_float_sse: true,
        has_interlocked: true,
        has_string_or_alloc: false,
        has_autoarray: true,
        has_global_dat: true,
        has_dllimport: false,
        returns_this_or_ptr: true,
        callees: [0x140001000, 0x140002000].into_iter().collect(),
        field_offsets: [0x10, 0x28].into_iter().collect(),
    };
    let mask = f.to_flags_mask();
    let back =
        StructuralFeatures::from_flags_mask(mask, f.callees.clone(), f.field_offsets.clone());
    assert_eq!(back, f);
}

#[test]
fn structural_similarity_matches_multiple_inheritance_constructors() {
    let query_pseudo = r#"
// ---- ObjectLineDiag::FUN_1410cc190 | VA 0x1410cc190 | 86 bytes | ctor: writes vftable
undefined8 * ObjectLineDiag::FUN_1410cc190(undefined8 *param_1, undefined8 param_2) {
  ObjectColored::FUN_14124b6e0(param_1, param_2);
  *param_1 = vftable;
  param_1[3] = vftable;
  param_1[6] = vftable;
  return param_1;
}
"#;
    let query_feat = features_from_query(0x1410cc190, query_pseudo, "");
    assert!(query_feat.is_ctor_vftable);
    assert!(query_feat.is_multi_vftable);

    let ctor_cpp = r#"
extern void* DAT_141c1e940;
extern void* DAT_141c1ec00;
extern void* DAT_141c1ec38;
HovercraftEPEType* HovercraftEPEType::FUN_140df3630() {
  FUN_140e6cd60();
  *(void**)this = &DAT_141c1e940;
  *(void**)&static_cast<Base24&>(*this) = &DAT_141c1ec00;
  *(void**)&static_cast<Base32&>(*this) = &DAT_141c1ec38;
  return this;
}
"#;
    let ctor_feat = features_from_cpp(0x140df3630, ctor_cpp);
    assert!(ctor_feat.is_ctor_vftable);
    assert!(ctor_feat.is_multi_vftable);

    let getter_cpp = "float ObjectLineDiag::FUN_1410cc680() { return m_188; }";
    let getter_feat = features_from_cpp(0x1410cc680, getter_cpp);
    assert!(!getter_feat.is_ctor_vftable);

    let ctor_sim = structural_similarity(&query_feat, 86, &ctor_feat, 92);
    let getter_sim = structural_similarity(&query_feat, 86, &getter_feat, 9);
    assert!(
        ctor_sim > 0.70 && ctor_sim > getter_sim + 0.45,
        "ctor_sim={ctor_sim}, getter_sim={getter_sim}"
    );
}

#[test]
fn full_corpus_ranking_beats_prefilter_when_semantic_neighbor_misses_top16() {
    let mut entries = HashMap::new();
    let mut vectors = HashMap::new();
    let q_feat = StructuralFeatures {
        has_float_sse: true,
        ..StructuralFeatures::default()
    };
    let q_vec = normalize_vector(vec![1.0, 0.0, 0.0, 0.0]);

    // 20 structurally similar distractors with orthogonal embeddings.
    for i in 0..20u64 {
        let addr = 0x140010000 + i * 0x10;
        entries.insert(
            addr,
            VerifiedFunction {
                address: addr,
                area: "a".to_string(),
                unit_name: format!("Distractor{i}"),
                size: 40,
                cpp_code: "float f() { return 0.0f; }".to_string(),
                features: q_feat.clone(),
            },
        );
        vectors.insert(
            addr,
            ("s".to_string(), normalize_vector(vec![0.0, 1.0, 0.0, 0.0])),
        );
    }
    // One semantically identical match whose structural features differ so it ranks #21 structurally.
    let best_addr = 0x140099990;
    entries.insert(
        best_addr,
        VerifiedFunction {
            address: best_addr,
            area: "b".to_string(),
            unit_name: "SemanticTwin".to_string(),
            size: 200,
            cpp_code: "int g() { return 1; }".to_string(),
            features: StructuralFeatures::default(),
        },
    );
    vectors.insert(best_addr, ("s".to_string(), q_vec.clone()));

    let prefilter = rank_candidates_from_data(
        0x140000010,
        40,
        &q_feat,
        Some(&q_vec),
        &entries,
        &vectors,
        RankingMode::Prefilter75_25,
    );
    assert!(prefilter.iter().all(|(r, _)| r.address != best_addr));

    let full = rank_candidates_from_data(
        0x140000010,
        40,
        &q_feat,
        Some(&q_vec),
        &entries,
        &vectors,
        RankingMode::FullCorpus75_25,
    );
    assert_eq!(full[0].0.address, best_addr);
    assert!(full[0].0.score > 0.75);
}

#[test]
fn parse_cpp_sections_and_format_retrieved_examples() {
    let src = "#include \"a.h\"\n\n// ---- 0x140001000\nint FUN_140001000() { return 1; }\n\n// ---- 0x140002000\nint FUN_140002000() { return 2; }\n";
    let sections = rebyte_core::source_sections::parse_cpp_sections(src);
    assert_eq!(sections.len(), 2);
    assert_eq!(sections[0].0, 0x140001000);
    assert_eq!(sections[1].0, 0x140002000);

    let vf = VerifiedFunction {
        address: 0x140df3630,
        area: "hovercraftx".to_string(),
        unit_name: "HovercraftEPEType".to_string(),
        size: 88,
        cpp_code: "int FUN_140df3630() { return 42; }".to_string(),
        features: StructuralFeatures::default(),
    };
    let mut pseudos = HashMap::new();
    pseudos.insert(
        0x140df3630,
        "// ---- hdr\nint FUN_140df3630(void) { return 42; }".to_string(),
    );
    let formatted = format_retrieved_examples(&[(0.85, vf)], &pseudos, 3);
    assert!(formatted.contains("# Similar Verified Functions in This Engine"));
    assert!(formatted.contains("HovercraftEPEType"));
    assert!(formatted.contains("int FUN_140df3630() { return 42; }"));
}

#[test]
fn scan_verified_sources_in_resilient_map_never_deadlocks() {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..16u64 {
        let area = dir.path().join(format!("area_{i}"));
        std::fs::create_dir_all(&area).unwrap();
        let addr = 0x140001000 + i * 0x10;
        std::fs::write(
            area.join(format!("Class{i}.cpp")),
            format!("// ---- {addr:#x}\nint FUN_{addr:x}() {{ return {i}; }}\n"),
        )
        .unwrap();
    }
    let cell = std::sync::Arc::new(std::sync::OnceLock::<HashMap<u64, VerifiedFunction>>::new());
    let dir_path = std::sync::Arc::new(dir.path().to_path_buf());
    let items: std::sync::Arc<[usize]> = (0..12).collect::<Vec<_>>().into();
    let results = crate::runtime::worker_pool::resilient_map(items, 12, move |_| {
        cell.get_or_init(|| scan_verified_sources(&dir_path, None))
            .len()
    });
    assert_eq!(results.len(), 12);
    assert!(
        results
            .iter()
            .all(|r| matches!(r, crate::runtime::worker_pool::WorkerOutcome::Ok(16)))
    );
}

#[test]
fn extract_offsets_and_addrs_handle_utf8_and_sorted_vec_intersection() {
    let text = "/* café — naïve */ *(int*)(param_1 + 0x18) + m_a4 + m_18 + m_8";
    assert_eq!(extract_offsets(text), vec![0x8, 0x18, 0xa4]);
    assert_eq!(extract_offsets("m_8"), vec![0x8]);

    let addrs_text = "/* café */ FUN_14éinvalid FUN_140002000() FUN_140001000() FUN_140002000()";
    assert_eq!(
        extract_fun_addrs(addrs_text),
        vec![0x140001000, 0x140002000]
    );

    assert_eq!(sorted_intersection_count(&[], &[1, 2]), 0);
    assert_eq!(sorted_intersection_count(&[1, 3, 5], &[2, 4, 6]), 0);
    assert_eq!(
        sorted_intersection_count(&[1, 2, 5, 9], &[2, 4, 5, 8, 9]),
        3
    );

    let restored = StructuralFeatures::from_flags_mask(0, vec![3, 1, 3, 2], vec![0x20, 0x8, 0x8]);
    assert_eq!(restored.callees, vec![1, 2, 3]);
    assert_eq!(restored.field_offsets, vec![0x8, 0x20]);
}

#[test]
fn transient_embedding_fallback_preserves_cached_vectors() {
    let mut corpus = VerifiedCorpus::new();
    corpus.active_model = "gemini-embedding-2".to_string();
    corpus
        .vectors
        .insert(0x140001000, ("sha1".to_string(), vec![1.0, 0.0]));

    // Transient fallback (active_model NOT in disabled_models) must NOT wipe vectors or switch model.
    let applied = verified_corpus::apply_embedded_vectors(
        &mut corpus,
        "gemini-embedding-001",
        &std::collections::BTreeSet::new(),
        &[(0x140002000, "sha2".to_string(), vec![0.0, 1.0])],
    );
    assert!(!applied);
    assert_eq!(corpus.active_model, "gemini-embedding-2");
    assert!(corpus.vectors.contains_key(&0x140001000));
    assert!(!corpus.vectors.contains_key(&0x140002000));

    // Permanent fallback (active_model IS disabled) switches model and replaces cached vectors.
    let disabled: std::collections::BTreeSet<String> =
        ["gemini-embedding-2".to_string()].into_iter().collect();
    let switched = verified_corpus::apply_embedded_vectors(
        &mut corpus,
        "gemini-embedding-001",
        &disabled,
        &[(0x140002000, "sha2".to_string(), vec![0.0, 1.0])],
    );
    assert!(switched);
    assert_eq!(corpus.active_model, "gemini-embedding-001");
    assert!(!corpus.vectors.contains_key(&0x140001000));
    assert!(corpus.vectors.contains_key(&0x140002000));
}

#[test]
fn insn_ngram_index_finds_structural_twin_with_different_offsets() {
    // sub rsp, 0x28; mov eax, [rcx+0x10]; add eax, edx; add rsp, 0x28; ret
    let fn_a: &[u8] = &[
        0x48, 0x83, 0xEC, 0x28, 0x8B, 0x41, 0x10, 0x03, 0xC2, 0x48, 0x83, 0xC4, 0x28, 0xC3,
    ];
    // Same instruction skeleton, different displacement (0x44 instead of 0x10)
    let fn_b: &[u8] = &[
        0x48, 0x83, 0xEC, 0x28, 0x8B, 0x41, 0x44, 0x03, 0xC2, 0x48, 0x83, 0xC4, 0x28, 0xC3,
    ];
    // Unrelated floating-point return: xorps xmm0, xmm0; ret
    let fn_c: &[u8] = &[0x0F, 0x57, 0xC0, 0xC3];

    let mut idx = InsnNgramIndex::default();
    idx.insert_bytes(
        0x140010000,
        "core".to_string(),
        "UnitA".to_string(),
        fn_a.len() as u64,
        "int FUN_140010000(int* p, int d) { return p[4] + d; }".to_string(),
        fn_a,
    );
    idx.insert_bytes(
        0x140020000,
        "core".to_string(),
        "UnitC".to_string(),
        fn_c.len() as u64,
        "float FUN_140020000() { return 0.0f; }".to_string(),
        fn_c,
    );
    assert_eq!(idx.len(), 2);

    let hits = idx.query_nearest(0x140030000, "UnitB", fn_b, 3, 0.50);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].exemplar.address, 0x140010000);
    assert!(
        (hits[0].score - 1.0).abs() < 1e-5,
        "score={}",
        hits[0].score
    );

    assert!((normalized_similarity(&[1, 2, 3, 4], &[1, 2, 3, 4], 0.5) - 1.0).abs() < 1e-5);
    assert!((normalized_similarity(&[1, 2, 3, 4], &[1, 2, 9, 4], 0.5) - 0.75).abs() < 1e-5);
    assert_eq!(
        normalized_similarity(&[1, 2, 3, 4], &[9, 8, 7, 6], 0.75),
        0.0
    );
}
