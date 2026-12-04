//! Call-trace attachment helpers on [`Database`].
//!
//! Call texts (`trace_blobs`, `call_trace`) now live inside the automatically attached
//! `telemetry` schema (`telemetry.db`), so [`Database::has_trace`] returns `true` whenever
//! `telemetry` is attached, and [`Database::attach_trace`] / [`Database::attach_trace_ro`]
//! succeed idempotently.

use std::path::Path;

use super::Database;
use crate::core::schema::table_exists_in;
use crate::error::Result;

impl Database {
    /// Ensures the `telemetry` trace tables are attached (already attached by [`Self::open_rw`]).
    pub fn attach_trace(&self, _trace_db_path: &Path) -> Result<()> {
        if self.has_trace()? {
            return Ok(());
        }
        Err(crate::error::Error::InvalidArgument(
            "telemetry.db is not attached to this connection".into(),
        ))
    }

    /// Returns `Ok(true)` when the `telemetry` trace tables are attached (already attached by
    /// [`Self::open_ro`] and [`Self::open_rw`]).
    pub fn attach_trace_ro(&self, _trace_db_path: &Path) -> Result<bool> {
        self.has_trace()
    }

    /// Whether the `telemetry` schema with `call_trace` is attached.
    pub fn has_trace(&self) -> Result<bool> {
        Ok(
            self.has_schema("telemetry")?
                && table_exists_in(&self.conn, "telemetry", "call_trace")?,
        )
    }
}
