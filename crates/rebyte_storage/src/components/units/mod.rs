//! Scoped handle (`Units`) and colocated row/UI projection types for `units` and `functions`.

mod read;
mod record;
mod write;

pub use record::{
    FunctionRow, FunctionState, StateSummaryRow, UiFunctionRow, UiUnitIndex, UiUnitMeta, UnitDoc,
    UnitRecord,
};

use std::borrow::Cow;

use crate::core::Database;
use crate::core::hex::{decode_hex_list_json, encode_hex_list_json};
use crate::error::{Error, Result, from_sql_u64};

/// Scoped handle for branch-scoped `units` and `functions` table operations.
#[derive(Clone, Copy)]
pub struct Units<'a> {
    db: &'a Database,
}

impl<'a> Units<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }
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

pub(super) fn encode_waiver_json(waiver: &[u64]) -> Result<Cow<'static, str>> {
    if waiver.is_empty() {
        Ok(Cow::Borrowed("[]"))
    } else {
        Ok(Cow::Owned(encode_hex_list_json(waiver)))
    }
}

fn decode_waiver_json(raw: &str) -> Result<Vec<u64>> {
    if raw == "[]" || raw.is_empty() {
        Ok(Vec::new())
    } else {
        decode_hex_list_json(raw)
    }
}

pub(super) fn row_to_function(
    r: &rusqlite::Row<'_>,
    address: u64,
    bytes_col: usize,
) -> Result<FunctionRow> {
    Ok(FunctionRow {
        address,
        bytes: from_sql_u64(r.get(bytes_col)?, "functions.bytes")?,
        state: FunctionState::parse(col_str(r, bytes_col + 1)?)?,
        source: r.get(bytes_col + 2)?,
        symbol: r.get(bytes_col + 3)?,
        flags: r.get(bytes_col + 4)?,
        waiver: decode_waiver_json(col_str(r, bytes_col + 5)?)?,
        updated_at: r.get(bytes_col + 6)?,
    })
}

pub(super) fn collect_strings(mut rows: rusqlite::Rows<'_>) -> Result<Vec<String>> {
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        out.push(r.get(0)?);
    }
    Ok(out)
}

pub(super) fn collect_unit_records(mut rows: rusqlite::Rows<'_>) -> Result<Vec<UnitRecord>> {
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        out.push(UnitRecord {
            worktree: r.get(0)?,
            area: r.get(1)?,
            stem: r.get(2)?,
            class_name: r.get(3)?,
            dirty_export: r.get::<_, i64>(4)? != 0,
            updated_at: r.get(5)?,
        });
    }
    Ok(out)
}

pub(super) fn collect_unit_headers(mut rows: rusqlite::Rows<'_>) -> Result<Vec<UnitDoc>> {
    let mut docs = Vec::new();
    while let Some(r) = rows.next()? {
        docs.push(UnitDoc {
            area: r.get(0)?,
            stem: r.get(1)?,
            class_name: r.get(2)?,
            rows: Vec::new(),
        });
    }
    Ok(docs)
}

pub(super) fn merge_function_rows(
    docs: &mut [UnitDoc],
    mut rows: rusqlite::Rows<'_>,
) -> Result<()> {
    let mut cursor = 0usize;
    while let Some(r) = rows.next()? {
        let fn_area = col_str(r, 0)?;
        let fn_stem = col_str(r, 1)?;
        while cursor < docs.len()
            && (docs[cursor].area.as_str(), docs[cursor].stem.as_str()) < (fn_area, fn_stem)
        {
            cursor += 1;
        }
        if cursor < docs.len()
            && docs[cursor].area.as_str() == fn_area
            && docs[cursor].stem.as_str() == fn_stem
        {
            let addr = from_sql_u64(r.get(2)?, "functions.address")?;
            docs[cursor].rows.push(row_to_function(r, addr, 3)?);
        }
    }
    Ok(())
}

pub(super) fn merge_ui_rows(
    units: &[UiUnitMeta],
    mut rows: rusqlite::Rows<'_>,
) -> Result<Vec<UiFunctionRow>> {
    let mut out = Vec::new();
    let mut unit_idx = 0usize;
    while let Some(r) = rows.next()? {
        let fn_area = col_str(r, 0)?;
        let fn_stem = col_str(r, 1)?;
        while unit_idx < units.len()
            && (units[unit_idx].area.as_str(), units[unit_idx].stem.as_str()) < (fn_area, fn_stem)
        {
            unit_idx += 1;
        }
        if unit_idx < units.len()
            && units[unit_idx].area.as_str() == fn_area
            && units[unit_idx].stem.as_str() == fn_stem
        {
            out.push(UiFunctionRow {
                unit_idx,
                address: from_sql_u64(r.get(2)?, "functions.address")?,
                bytes: from_sql_u64(r.get(3)?, "functions.bytes")?,
                state: FunctionState::parse(col_str(r, 4)?)?,
                skipped: r.get::<_, i64>(5)? != 0,
            });
        }
    }
    Ok(out)
}
