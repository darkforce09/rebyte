//! Scoped handle for `cache.canonical_signatures`: single authoritative C++ declarations
//! extracted from verified `/engine/src/` units, eliminating cross-file declaration drift.

use rusqlite::{OptionalExtension, params};

use crate::core::database::Database;
use crate::error::{Result, from_sql_u64, to_sql_i64};

/// One verified canonical C++ function signature stored in `cache.canonical_signatures`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalSignatureRecord {
    pub address: u64,
    pub area: String,
    pub unit_name: String,
    pub size: u64,
    pub cpp_signature: String,
    pub extern_decl: Option<String>,
    pub is_member: bool,
    pub owner_class: String,
    pub source_file: String,
    pub one_line_summary: String,
    pub updated_at: i64,
}

/// Scoped handle for `cache.canonical_signatures` operations.
#[derive(Clone, Copy)]
pub struct CanonicalSignatures<'a> {
    db: &'a Database,
}

impl<'a> CanonicalSignatures<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Replaces the entire canonical signature table atomically inside a transaction.
    pub fn replace_all(&self, rows: &[CanonicalSignatureRecord]) -> Result<usize> {
        self.db.with_transaction(|db| {
            db.conn
                .execute("DELETE FROM cache.canonical_signatures", [])?;
            let mut stmt = db.conn.prepare_cached(
                "INSERT INTO cache.canonical_signatures (
                    address, area, unit_name, size, cpp_signature, extern_decl,
                    is_member, owner_class, source_file, one_line_summary, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            )?;
            for r in rows {
                stmt.execute(params![
                    to_sql_i64(r.address, "canonical_signatures.address")?,
                    r.area,
                    r.unit_name,
                    to_sql_i64(r.size, "canonical_signatures.size")?,
                    r.cpp_signature,
                    r.extern_decl,
                    i64::from(r.is_member),
                    r.owner_class,
                    r.source_file,
                    r.one_line_summary,
                    r.updated_at,
                ])?;
            }
            Ok(rows.len())
        })
    }

    /// Inserts or updates one verified canonical signature row.
    pub fn upsert(&self, row: &CanonicalSignatureRecord) -> Result<()> {
        let mut stmt = self.db.conn.prepare_cached(
            "INSERT INTO cache.canonical_signatures (
                address, area, unit_name, size, cpp_signature, extern_decl,
                is_member, owner_class, source_file, one_line_summary, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(address) DO UPDATE SET
                area = excluded.area,
                unit_name = excluded.unit_name,
                size = excluded.size,
                cpp_signature = excluded.cpp_signature,
                extern_decl = excluded.extern_decl,
                is_member = excluded.is_member,
                owner_class = excluded.owner_class,
                source_file = excluded.source_file,
                one_line_summary = excluded.one_line_summary,
                updated_at = excluded.updated_at",
        )?;
        stmt.execute(params![
            to_sql_i64(row.address, "canonical_signatures.address")?,
            row.area,
            row.unit_name,
            to_sql_i64(row.size, "canonical_signatures.size")?,
            row.cpp_signature,
            row.extern_decl,
            i64::from(row.is_member),
            row.owner_class,
            row.source_file,
            row.one_line_summary,
            row.updated_at,
        ])?;
        Ok(())
    }

    /// Looks up the canonical verified signature for one function address.
    pub fn get(&self, address: u64) -> Result<Option<CanonicalSignatureRecord>> {
        let addr_sql = to_sql_i64(address, "canonical_signatures.address")?;
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT address, area, unit_name, size, cpp_signature, extern_decl,
                    is_member, owner_class, source_file, one_line_summary, updated_at
             FROM cache.canonical_signatures
             WHERE address = ?1",
        )?;
        let Some(row) = stmt
            .query_row(params![addr_sql], row_to_record)
            .optional()?
        else {
            return Ok(None);
        };
        Ok(Some(row?))
    }

    /// Batch-loads canonical verified signatures for `addresses`.
    pub fn get_batch(&self, addresses: &[u64]) -> Result<Vec<CanonicalSignatureRecord>> {
        let mut out = Vec::new();
        for &addr in addresses {
            if let Some(rec) = self.get(addr)? {
                out.push(rec);
            }
        }
        Ok(out)
    }

    /// Loads every canonical verified signature ordered by `address ASC`.
    pub fn all(&self) -> Result<Vec<CanonicalSignatureRecord>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT address, area, unit_name, size, cpp_signature, extern_decl,
                    is_member, owner_class, source_file, one_line_summary, updated_at
             FROM cache.canonical_signatures
             ORDER BY address ASC",
        )?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(row_to_record(r)??);
        }
        Ok(out)
    }

    /// Counts stored canonical verified signatures.
    pub fn count(&self) -> Result<usize> {
        let n: i64 =
            self.db
                .conn
                .query_row("SELECT COUNT(*) FROM cache.canonical_signatures", [], |r| {
                    r.get(0)
                })?;
        Ok(n.max(0) as usize)
    }
}

fn row_to_record(r: &rusqlite::Row<'_>) -> rusqlite::Result<Result<CanonicalSignatureRecord>> {
    let address = r.get::<_, i64>(0)?;
    let area: String = r.get(1)?;
    let unit_name: String = r.get(2)?;
    let size = r.get::<_, i64>(3)?;
    let cpp_signature: String = r.get(4)?;
    let extern_decl: Option<String> = r.get(5)?;
    let is_member = r.get::<_, i64>(6)? != 0;
    let owner_class: String = r.get(7)?;
    let source_file: String = r.get(8)?;
    let one_line_summary: String = r.get(9)?;
    let updated_at: i64 = r.get(10)?;
    Ok((|| {
        Ok(CanonicalSignatureRecord {
            address: from_sql_u64(address, "canonical_signatures.address")?,
            area,
            unit_name,
            size: from_sql_u64(size, "canonical_signatures.size")?,
            cpp_signature,
            extern_decl,
            is_member,
            owner_class,
            source_file,
            one_line_summary,
            updated_at,
        })
    })())
}
