//! Error types for `rebyte_storage` (keeps `rusqlite::Error` internal to this crate).

use std::path::PathBuf;

/// Errors produced by `rebyte_storage` operations.
#[derive(thiserror::Error, Debug)]
pub enum Error {
    #[error("sqlite error{}: {message}", code.map(|c| format!(" (code {c})")).unwrap_or_default())]
    Sql { message: String, code: Option<i32> },

    #[error("I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("JSON error ({context}): {source}")]
    Json {
        context: String,
        #[source]
        source: serde_json::Error,
    },

    #[error("invalid format{}: {message}", path.as_ref().map(|p| format!(" in {}", p.display())).unwrap_or_default())]
    InvalidFormat {
        path: Option<PathBuf>,
        message: String,
    },

    #[error("schema version mismatch: {message}")]
    SchemaMismatch { message: String },

    #[error("storage writer thread is shut down")]
    WriterClosed,

    #[error("invalid argument: {0}")]
    InvalidArgument(String),

    #[error("operation log: {0}")]
    OpLog(String),
}

impl From<rusqlite::Error> for Error {
    fn from(err: rusqlite::Error) -> Self {
        let code = err.sqlite_error().map(|e| e.extended_code);
        Self::Sql {
            message: err.to_string(),
            code,
        }
    }
}

/// Result alias using [`Error`].
pub type Result<T> = std::result::Result<T, Error>;

/// Wraps an `std::io::Error` with the associated path.
pub(crate) fn io_err(path: impl Into<PathBuf>, source: std::io::Error) -> Error {
    Error::Io {
        path: path.into(),
        source,
    }
}

/// Converts a `u64` into SQLite's signed `i64`, rejecting values above `i64::MAX`.
pub(crate) fn to_sql_i64(value: u64, field: &str) -> Result<i64> {
    i64::try_from(value)
        .map_err(|_| Error::InvalidArgument(format!("{field} value {value} exceeds i64::MAX")))
}

/// Converts a non-negative SQLite `i64` into `u64`, rejecting negative values.
pub(crate) fn from_sql_u64(value: i64, field: &str) -> Result<u64> {
    u64::try_from(value).map_err(|_| Error::InvalidFormat {
        path: None,
        message: format!("negative SQLite integer {value} for unsigned field `{field}`"),
    })
}
