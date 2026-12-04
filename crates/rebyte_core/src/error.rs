//! Shared error type for `rebyte_core` and `rebyte_ui` operations.

use std::path::PathBuf;

/// Unified error type for shared workspace, unit-file, daemon-IPC, and UI-data operations.
#[derive(thiserror::Error, Debug)]
pub enum Error {
    /// Filesystem read, write, open, or directory creation failure.
    #[error("reading {path}: {source}")]
    FileIo {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    /// Standard I/O error without an attached path.
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
    /// Background task join or watcher error.
    #[error("watcher: {0}")]
    TaskJoin(String),
    /// JSON serialization or deserialization failure.
    #[error("JSON serialize: {0}")]
    Serialize(#[from] serde_json::Error),
    /// Underlying SQLite storage or operation-log error.
    #[error("storage: {0}")]
    Storage(#[from] rebyte_storage::Error),
    /// General operational error message.
    #[error("{0}")]
    Message(String),
}

/// Convenience result alias using [`Error`].
pub type Result<T> = std::result::Result<T, Error>;
