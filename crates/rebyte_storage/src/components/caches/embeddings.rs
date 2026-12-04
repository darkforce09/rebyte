//! Scoped handle (`Embeddings`) for packed little-endian `f32` embedding storage,
//! metadata settings (`embedding_dim`, `embedding_model`), and exact cosine similarity.

use std::collections::HashMap;

use rusqlite::params;

use crate::core::Database;
use crate::core::schema::{META_KEY_EMBEDDING_DIM, META_KEY_EMBEDDING_MODEL};
use crate::error::{Error, Result, from_sql_u64, to_sql_i64};

/// Semantic embedding cache row (`embeddings`, single allowed BLOB column).
#[derive(Debug, Clone, PartialEq)]
pub struct EmbeddingRecord {
    pub model: String,
    pub address: u64,
    pub dim: usize,
    pub text_sha256: String,
    pub vector: Vec<f32>,
    pub updated_at: i64,
}

/// Default Gemini embedding vector dimension stored in `rebyte.db` `meta`.
pub(crate) const DEFAULT_EMBEDDING_DIM: usize = 256;
/// Default Gemini embedding model name stored in `rebyte.db` `meta`.
pub(crate) const DEFAULT_EMBEDDING_MODEL: &str = "gemini-embedding-2";

const UPSERT_EMBEDDING_SQL: &str = "\
INSERT INTO cache.embeddings (model, address, dim, text_sha256, vector_blob, updated_at)
VALUES (?1, ?2, ?3, ?4, ?5, ?6)
ON CONFLICT(model, address) DO UPDATE SET
    dim         = excluded.dim,
    text_sha256 = excluded.text_sha256,
    vector_blob = excluded.vector_blob,
    updated_at  = excluded.updated_at";

/// Packs an `f32` embedding slice into `out` as little-endian IEEE-754 bytes (`dim * 4` bytes).
fn encode_f32_le_into(values: &[f32], out: &mut Vec<u8>) {
    out.clear();
    out.reserve(values.len() * 4);
    for &v in values {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

/// Packs an `f32` embedding slice into little-endian IEEE-754 bytes (`dim * 4` bytes).
pub(crate) fn encode_f32_le(values: &[f32]) -> Vec<u8> {
    let mut out = Vec::new();
    encode_f32_le_into(values, &mut out);
    out
}

/// Unpacks little-endian IEEE-754 `f32` bytes and validates exact `expected_dim * 4` byte length.
pub(crate) fn decode_f32_le(blob: &[u8], expected_dim: usize) -> Result<Vec<f32>> {
    let expected_bytes = expected_dim.checked_mul(4).ok_or_else(|| {
        Error::InvalidArgument(format!("embedding dimension overflow: {expected_dim}"))
    })?;
    if blob.len() != expected_bytes {
        return Err(Error::InvalidFormat {
            path: None,
            message: format!(
                "embedding vector_blob length {} does not match dim {expected_dim} ({expected_bytes} bytes)",
                blob.len()
            ),
        });
    }
    let (chunks, _) = blob.as_chunks::<4>();
    let mut out = Vec::with_capacity(expected_dim);
    for &chunk in chunks {
        out.push(f32::from_le_bytes(chunk));
    }
    Ok(out)
}

/// Computes exact cosine similarity between two equal-length vectors (returns `0.0` if
/// lengths differ, vectors are empty, or either norm is zero).
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.is_empty() || a.len() != b.len() {
        return 0.0;
    }
    let mut dot = 0.0f64;
    let mut norm_a = 0.0f64;
    let mut norm_b = 0.0f64;
    for (&x, &y) in a.iter().zip(b.iter()) {
        let xf = f64::from(x);
        let yf = f64::from(y);
        dot += xf * yf;
        norm_a += xf * xf;
        norm_b += yf * yf;
    }
    let denom = norm_a.sqrt() * norm_b.sqrt();
    if denom == 0.0 {
        0.0
    } else {
        (dot / denom) as f32
    }
}

fn validate_embedding(record: &EmbeddingRecord) -> Result<()> {
    if record.dim == 0 || record.vector.len() != record.dim {
        return Err(Error::InvalidArgument(format!(
            "embedding vector length {} does not match dim {}",
            record.vector.len(),
            record.dim
        )));
    }
    Ok(())
}

fn col_blob<'a>(r: &'a rusqlite::Row<'_>, idx: usize) -> Result<&'a [u8]> {
    r.get_ref(idx)?.as_blob().map_err(|e| {
        Error::from(rusqlite::Error::FromSqlConversionFailure(
            idx,
            rusqlite::types::Type::Blob,
            Box::new(e),
        ))
    })
}

/// Scoped handle for the shared `embeddings` vector cache and its `meta` settings.
#[derive(Clone, Copy)]
pub struct Embeddings<'a> {
    db: &'a Database,
}

impl<'a> Embeddings<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Inserts or updates one packed `f32` embedding row in `embeddings`.
    pub fn upsert(&self, record: &EmbeddingRecord) -> Result<()> {
        validate_embedding(record)?;
        let blob = encode_f32_le(&record.vector);
        let mut stmt = self.db.conn.prepare_cached(UPSERT_EMBEDDING_SQL)?;
        stmt.execute(params![
            record.model,
            to_sql_i64(record.address, "embeddings.address")?,
            to_sql_i64(record.dim as u64, "embeddings.dim")?,
            record.text_sha256,
            blob.as_slice(),
            record.updated_at,
        ])?;
        Ok(())
    }

    /// Upserts a batch of embedding records inside a single transaction using one cached
    /// statement and a single reused BLOB scratch buffer.
    pub fn upsert_batch(&self, records: &[EmbeddingRecord]) -> Result<usize> {
        if records.is_empty() {
            return Ok(0);
        }
        self.db.with_transaction(|db| {
            let mut stmt = db.conn.prepare_cached(UPSERT_EMBEDDING_SQL)?;
            let mut scratch = Vec::new();
            for record in records {
                validate_embedding(record)?;
                encode_f32_le_into(&record.vector, &mut scratch);
                stmt.execute(params![
                    record.model,
                    to_sql_i64(record.address, "embeddings.address")?,
                    to_sql_i64(record.dim as u64, "embeddings.dim")?,
                    record.text_sha256,
                    scratch.as_slice(),
                    record.updated_at,
                ])?;
            }
            Ok(records.len())
        })
    }

    /// Fetches one stored embedding row by `(model, address)`.
    pub fn get(&self, model: &str, address: u64) -> Result<Option<EmbeddingRecord>> {
        let addr_i64 = to_sql_i64(address, "embeddings.address")?;
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT dim, text_sha256, vector_blob, updated_at
             FROM cache.embeddings WHERE model = ?1 AND address = ?2",
        )?;
        let mut rows = stmt.query(params![model, addr_i64])?;
        let Some(r) = rows.next()? else {
            return Ok(None);
        };
        let dim = from_sql_u64(r.get(0)?, "embeddings.dim")? as usize;
        let vector = decode_f32_le(col_blob(r, 2)?, dim)?;
        Ok(Some(EmbeddingRecord {
            model: model.to_string(),
            address,
            dim,
            text_sha256: r.get(1)?,
            vector,
            updated_at: r.get(3)?,
        }))
    }

    /// Loads every stored embedding vector for `model`, ordered by `address ASC`.
    pub fn load_all(&self, model: &str) -> Result<Vec<EmbeddingRecord>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT address, dim, text_sha256, vector_blob, updated_at
             FROM cache.embeddings WHERE model = ?1 ORDER BY address ASC",
        )?;
        let mut rows = stmt.query(params![model])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            let dim = from_sql_u64(r.get(1)?, "embeddings.dim")? as usize;
            let vector = decode_f32_le(col_blob(r, 3)?, dim)?;
            out.push(EmbeddingRecord {
                model: model.to_string(),
                address: from_sql_u64(r.get(0)?, "embeddings.address")?,
                dim,
                text_sha256: r.get(2)?,
                vector,
                updated_at: r.get(4)?,
            });
        }
        Ok(out)
    }

    /// Loads stored embedding vectors matching both `model` and `dim`, ordered by `address ASC`,
    /// decoding BLOB slices zero-copy via `get_ref`.
    pub fn load_for_model_dim(&self, model: &str, dim: usize) -> Result<Vec<EmbeddingRecord>> {
        let dim_i64 = to_sql_i64(dim as u64, "embeddings.dim")?;
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT address, text_sha256, vector_blob, updated_at
             FROM cache.embeddings WHERE model = ?1 AND dim = ?2 ORDER BY address ASC",
        )?;
        let mut rows = stmt.query(params![model, dim_i64])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            let vector = decode_f32_le(col_blob(r, 2)?, dim)?;
            out.push(EmbeddingRecord {
                model: model.to_string(),
                address: from_sql_u64(r.get(0)?, "embeddings.address")?,
                dim,
                text_sha256: r.get(1)?,
                vector,
                updated_at: r.get(3)?,
            });
        }
        Ok(out)
    }

    /// Loads `address -> text_sha256` hashes for `(model, dim)` without reading `vector_blob`.
    pub fn load_hashes_for_model_dim(
        &self,
        model: &str,
        dim: usize,
    ) -> Result<HashMap<u64, String>> {
        let dim_i64 = to_sql_i64(dim as u64, "embeddings.dim")?;
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT address, text_sha256 FROM cache.embeddings WHERE model = ?1 AND dim = ?2",
        )?;
        let mut rows = stmt.query(params![model, dim_i64])?;
        let mut out = HashMap::new();
        while let Some(r) = rows.next()? {
            out.insert(from_sql_u64(r.get(0)?, "embeddings.address")?, r.get(1)?);
        }
        Ok(out)
    }

    /// Counts stored embeddings, optionally filtered by `model` and/or `dim`.
    pub fn count(&self, model: Option<&str>, dim: Option<usize>) -> Result<u64> {
        let dim_i64 = dim
            .map(|d| to_sql_i64(d as u64, "embeddings.dim"))
            .transpose()?;
        let count: i64 = match (model, dim_i64) {
            (Some(m), Some(d)) => {
                let mut stmt = self.db.conn.prepare_cached(
                    "SELECT COUNT(*) FROM cache.embeddings WHERE model = ?1 AND dim = ?2",
                )?;
                stmt.query_row(params![m, d], |r| r.get(0))?
            }
            (Some(m), None) => {
                let mut stmt = self
                    .db
                    .conn
                    .prepare_cached("SELECT COUNT(*) FROM cache.embeddings WHERE model = ?1")?;
                stmt.query_row(params![m], |r| r.get(0))?
            }
            (None, Some(d)) => {
                let mut stmt = self
                    .db
                    .conn
                    .prepare_cached("SELECT COUNT(*) FROM cache.embeddings WHERE dim = ?1")?;
                stmt.query_row(params![d], |r| r.get(0))?
            }
            (None, None) => {
                let mut stmt = self
                    .db
                    .conn
                    .prepare_cached("SELECT COUNT(*) FROM cache.embeddings")?;
                stmt.query_row([], |r| r.get(0))?
            }
        };
        from_sql_u64(count, "COUNT(embeddings)")
    }

    /// Returns the active embedding vector dimension from `meta` (or the default).
    pub fn dim(&self) -> Result<usize> {
        match self.db.meta().get(META_KEY_EMBEDDING_DIM)? {
            None => Ok(DEFAULT_EMBEDDING_DIM),
            Some(raw) => raw
                .trim()
                .parse::<usize>()
                .ok()
                .filter(|&d| d > 0)
                .ok_or_else(|| Error::InvalidFormat {
                    path: self.db.path.clone(),
                    message: format!("invalid meta embedding_dim `{raw}`"),
                }),
        }
    }

    /// Stores a positive embedding vector dimension in `meta`.
    pub fn set_dim(&self, dim: usize) -> Result<()> {
        if dim == 0 {
            return Err(Error::InvalidArgument(
                "embedding_dim must be positive".to_string(),
            ));
        }
        self.db.meta().set(META_KEY_EMBEDDING_DIM, &dim.to_string())
    }

    /// Returns the active embedding model name from `meta` (or the default).
    pub fn model(&self) -> Result<String> {
        Ok(self
            .db
            .meta()
            .get(META_KEY_EMBEDDING_MODEL)?
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_EMBEDDING_MODEL.to_string()))
    }

    /// Stores a non-empty embedding model name in `meta`.
    pub fn set_model(&self, model: &str) -> Result<()> {
        if model.trim().is_empty() {
            return Err(Error::InvalidArgument(
                "embedding_model must not be empty".to_string(),
            ));
        }
        self.db.meta().set(META_KEY_EMBEDDING_MODEL, model.trim())
    }
}
