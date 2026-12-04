//! Scoped handle (`CorpusFeatures`) for verified C++ structural features in `corpus_features`.

use std::borrow::Cow;
use std::collections::HashMap;

use rusqlite::params;

use crate::core::Database;
use crate::error::{Error, Result, from_sql_u64, to_sql_i64};

/// Verified C++ structural feature entry (`corpus_features`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorpusFeatureRecord {
    pub address: u64,
    pub area: String,
    pub unit_name: String,
    pub size: u64,
    pub source_sha256: String,
    pub cpp_code: String,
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
    pub callees: Vec<u64>,
    pub field_offsets: Vec<u64>,
}

const UPSERT_CORPUS_SQL: &str = "\
INSERT INTO cache.corpus_features (
    address, area, unit_name, size, source_sha256, cpp_code,
    is_ctor_vftable, is_multi_vftable, has_virtual_call, has_float_sse,
    has_interlocked, has_string_or_alloc, has_autoarray, has_global_dat,
    has_dllimport, returns_this_or_ptr, callees_json, field_offsets_json
) VALUES (
    ?1, ?2, ?3, ?4, ?5, ?6,
    ?7, ?8, ?9, ?10,
    ?11, ?12, ?13, ?14,
    ?15, ?16, ?17, ?18
)
ON CONFLICT(address) DO UPDATE SET
    area                = excluded.area,
    unit_name           = excluded.unit_name,
    size                = excluded.size,
    source_sha256       = excluded.source_sha256,
    cpp_code            = excluded.cpp_code,
    is_ctor_vftable     = excluded.is_ctor_vftable,
    is_multi_vftable    = excluded.is_multi_vftable,
    has_virtual_call    = excluded.has_virtual_call,
    has_float_sse       = excluded.has_float_sse,
    has_interlocked     = excluded.has_interlocked,
    has_string_or_alloc = excluded.has_string_or_alloc,
    has_autoarray       = excluded.has_autoarray,
    has_global_dat      = excluded.has_global_dat,
    has_dllimport       = excluded.has_dllimport,
    returns_this_or_ptr = excluded.returns_this_or_ptr,
    callees_json        = excluded.callees_json,
    field_offsets_json  = excluded.field_offsets_json";

const SELECT_CORPUS_BY_ADDR_SQL: &str = "\
SELECT address, area, unit_name, size, source_sha256, cpp_code,
       is_ctor_vftable, is_multi_vftable, has_virtual_call, has_float_sse,
       has_interlocked, has_string_or_alloc, has_autoarray, has_global_dat,
       has_dllimport, returns_this_or_ptr, callees_json, field_offsets_json
FROM cache.corpus_features WHERE address = ?1";

const SELECT_CORPUS_ALL_SQL: &str = "\
SELECT address, area, unit_name, size, source_sha256, cpp_code,
       is_ctor_vftable, is_multi_vftable, has_virtual_call, has_float_sse,
       has_interlocked, has_string_or_alloc, has_autoarray, has_global_dat,
       has_dllimport, returns_this_or_ptr, callees_json, field_offsets_json
FROM cache.corpus_features ORDER BY address ASC";

/// Scoped handle for verified C++ structural feature entries in `corpus_features`.
#[derive(Clone, Copy)]
pub struct CorpusFeatures<'a> {
    db: &'a Database,
}

impl<'a> CorpusFeatures<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Inserts or updates one verified C++ structural feature row in `corpus_features`.
    pub fn upsert(&self, c: &CorpusFeatureRecord) -> Result<()> {
        let mut stmt = self.db.conn.prepare_cached(UPSERT_CORPUS_SQL)?;
        exec_upsert(&mut stmt, c)
    }

    /// Upserts a batch of `corpus_features` rows in one transaction using a single cached statement.
    pub fn upsert_batch(&self, records: &[CorpusFeatureRecord]) -> Result<usize> {
        if records.is_empty() {
            return Ok(0);
        }
        self.db.with_transaction(|db| {
            let mut stmt = db.conn.prepare_cached(UPSERT_CORPUS_SQL)?;
            for record in records {
                exec_upsert(&mut stmt, record)?;
            }
            Ok(records.len())
        })
    }

    /// Fetches one `corpus_features` row by `address`.
    pub fn get(&self, address: u64) -> Result<Option<CorpusFeatureRecord>> {
        let addr_i64 = to_sql_i64(address, "corpus_features.address")?;
        let mut stmt = self.db.conn.prepare_cached(SELECT_CORPUS_BY_ADDR_SQL)?;
        let mut rows = stmt.query(params![addr_i64])?;
        rows.next()?.map(row_to_corpus).transpose()
    }

    /// Loads every verified function feature row from `corpus_features`, ordered by `address ASC`.
    pub fn load_all(&self) -> Result<Vec<CorpusFeatureRecord>> {
        let mut stmt = self.db.conn.prepare_cached(SELECT_CORPUS_ALL_SQL)?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(row_to_corpus(r)?);
        }
        Ok(out)
    }

    /// Loads `address -> source_sha256` hashes without reading `cpp_code` or JSON columns.
    pub fn load_hashes(&self) -> Result<HashMap<u64, String>> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("SELECT address, source_sha256 FROM cache.corpus_features")?;
        let mut rows = stmt.query([])?;
        let mut out = HashMap::new();
        while let Some(r) = rows.next()? {
            out.insert(
                from_sql_u64(r.get(0)?, "corpus_features.address")?,
                r.get(1)?,
            );
        }
        Ok(out)
    }

    /// Deletes one entry from `cache.corpus_features` by `address`.
    pub fn delete(&self, address: u64) -> Result<bool> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("DELETE FROM cache.corpus_features WHERE address = ?1")?;
        let changed = stmt.execute(params![to_sql_i64(address, "corpus_features.address")?])?;
        Ok(changed > 0)
    }
}

fn encode_u64_json(values: &[u64], context: &str) -> Result<Cow<'static, str>> {
    if values.is_empty() {
        Ok(Cow::Borrowed("[]"))
    } else {
        Ok(Cow::Owned(serde_json::to_string(values).map_err(
            |source| Error::Json {
                context: context.to_string(),
                source,
            },
        )?))
    }
}

fn decode_u64_json(raw: &str, context: &str) -> Result<Vec<u64>> {
    if raw == "[]" || raw.is_empty() {
        Ok(Vec::new())
    } else {
        serde_json::from_str(raw).map_err(|source| Error::Json {
            context: context.to_string(),
            source,
        })
    }
}

fn exec_upsert(stmt: &mut rusqlite::CachedStatement<'_>, c: &CorpusFeatureRecord) -> Result<()> {
    let callees_json = encode_u64_json(&c.callees, "corpus_features.callees_json")?;
    let offsets_json = encode_u64_json(&c.field_offsets, "corpus_features.field_offsets_json")?;
    stmt.execute(params![
        to_sql_i64(c.address, "corpus_features.address")?,
        c.area,
        c.unit_name,
        to_sql_i64(c.size, "corpus_features.size")?,
        c.source_sha256,
        c.cpp_code,
        i64::from(c.is_ctor_vftable),
        i64::from(c.is_multi_vftable),
        i64::from(c.has_virtual_call),
        i64::from(c.has_float_sse),
        i64::from(c.has_interlocked),
        i64::from(c.has_string_or_alloc),
        i64::from(c.has_autoarray),
        i64::from(c.has_global_dat),
        i64::from(c.has_dllimport),
        i64::from(c.returns_this_or_ptr),
        callees_json.as_ref(),
        offsets_json.as_ref(),
    ])?;
    Ok(())
}

fn col_str<'a>(r: &'a rusqlite::Row<'_>, idx: usize) -> Result<&'a str> {
    r.get_ref(idx)?.as_str().map_err(|e| {
        Error::from(rusqlite::Error::FromSqlConversionFailure(
            idx,
            rusqlite::types::Type::Text,
            Box::new(e),
        ))
    })
}

fn row_to_corpus(r: &rusqlite::Row<'_>) -> Result<CorpusFeatureRecord> {
    let callees = decode_u64_json(col_str(r, 16)?, "corpus_features.callees_json")?;
    let field_offsets = decode_u64_json(col_str(r, 17)?, "corpus_features.field_offsets_json")?;
    Ok(CorpusFeatureRecord {
        address: from_sql_u64(r.get(0)?, "corpus_features.address")?,
        area: r.get(1)?,
        unit_name: r.get(2)?,
        size: from_sql_u64(r.get(3)?, "corpus_features.size")?,
        source_sha256: r.get(4)?,
        cpp_code: r.get(5)?,
        is_ctor_vftable: r.get::<_, i64>(6)? != 0,
        is_multi_vftable: r.get::<_, i64>(7)? != 0,
        has_virtual_call: r.get::<_, i64>(8)? != 0,
        has_float_sse: r.get::<_, i64>(9)? != 0,
        has_interlocked: r.get::<_, i64>(10)? != 0,
        has_string_or_alloc: r.get::<_, i64>(11)? != 0,
        has_autoarray: r.get::<_, i64>(12)? != 0,
        has_global_dat: r.get::<_, i64>(13)? != 0,
        has_dllimport: r.get::<_, i64>(14)? != 0,
        returns_this_or_ptr: r.get::<_, i64>(15)? != 0,
        callees,
        field_offsets,
    })
}
