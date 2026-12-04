//! Tests for packed `f32` embeddings storage, metadata settings, hash loading, and cosine similarity.

use crate::components::caches::embeddings::{
    DEFAULT_EMBEDDING_DIM, DEFAULT_EMBEDDING_MODEL, decode_f32_le, encode_f32_le,
};
use crate::*;

#[test]
fn packed_f32_embeddings_blob_text_sha256_and_dim_setting() {
    let db = Database::open_in_memory().unwrap();
    assert_eq!(db.embeddings().dim().unwrap(), DEFAULT_EMBEDDING_DIM);
    assert_eq!(db.embeddings().model().unwrap(), DEFAULT_EMBEDDING_MODEL);
    db.embeddings().set_dim(768).unwrap();
    assert_eq!(db.embeddings().dim().unwrap(), 768);
    db.embeddings().set_model("gemini-embedding-001").unwrap();
    assert_eq!(db.embeddings().model().unwrap(), "gemini-embedding-001");
    assert!(db.embeddings().set_dim(0).is_err());
    assert!(db.embeddings().set_model("   ").is_err());

    let vec_a = vec![0.6f32, 0.8, 0.0, -0.5];
    let blob = encode_f32_le(&vec_a);
    assert_eq!(blob.len(), 16);
    assert_eq!(decode_f32_le(&blob, 4).unwrap(), vec_a);
    assert!(decode_f32_le(&blob, 5).is_err());

    db.embeddings()
        .upsert(&EmbeddingRecord {
            model: "gemini-embedding-2".to_string(),
            address: 0x14022e9e0,
            dim: 4,
            text_sha256: "hash_v1".to_string(),
            vector: vec_a.clone(),
            updated_at: 10,
        })
        .unwrap();
    let loaded = db
        .embeddings()
        .get("gemini-embedding-2", 0x14022e9e0)
        .unwrap()
        .unwrap();
    assert_eq!(loaded.text_sha256, "hash_v1");
    assert_eq!(loaded.vector, vec_a);

    // Re-embed on text_sha256 change.
    let vec_b = vec![0.0f32, 1.0, 0.0, 0.0];
    db.embeddings()
        .upsert(&EmbeddingRecord {
            model: "gemini-embedding-2".to_string(),
            address: 0x14022e9e0,
            dim: 4,
            text_sha256: "hash_v2".to_string(),
            vector: vec_b.clone(),
            updated_at: 20,
        })
        .unwrap();
    let all = db.embeddings().load_all("gemini-embedding-2").unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].text_sha256, "hash_v2");
    assert_eq!(all[0].vector, vec_b);

    // Batch upsert, load_hashes_for_model_dim, and all 4 count filter combinations.
    db.embeddings()
        .upsert_batch(&[
            EmbeddingRecord {
                model: "gemini-embedding-2".to_string(),
                address: 0x14022e9f0,
                dim: 4,
                text_sha256: "hash_v3".to_string(),
                vector: vec![1.0, 0.0, 0.0, 0.0],
                updated_at: 30,
            },
            EmbeddingRecord {
                model: "other-model".to_string(),
                address: 0x14022e9f0,
                dim: 2,
                text_sha256: "hash_other".to_string(),
                vector: vec![1.0, 0.0],
                updated_at: 30,
            },
        ])
        .unwrap();

    let hashes = db
        .embeddings()
        .load_hashes_for_model_dim("gemini-embedding-2", 4)
        .unwrap();
    assert_eq!(hashes.len(), 2);
    assert_eq!(
        hashes.get(&0x14022e9e0).map(String::as_str),
        Some("hash_v2")
    );
    assert_eq!(
        hashes.get(&0x14022e9f0).map(String::as_str),
        Some("hash_v3")
    );

    assert_eq!(db.embeddings().count(None, None).unwrap(), 3);
    assert_eq!(
        db.embeddings()
            .count(Some("gemini-embedding-2"), None)
            .unwrap(),
        2
    );
    assert_eq!(db.embeddings().count(None, Some(2)).unwrap(), 1);
    assert_eq!(
        db.embeddings()
            .count(Some("gemini-embedding-2"), Some(4))
            .unwrap(),
        2
    );

    let sim = cosine_similarity(&[1.0, 0.0], &[1.0, 0.0]);
    assert!((sim - 1.0).abs() < 1e-6);
    assert!((cosine_similarity(&[1.0, 0.0], &[0.0, 1.0])).abs() < 1e-6);
}
