//! Unified error type for `rebyte` (compiler, analysis, checker, harness, sweep, and CLI).

use std::path::PathBuf;

/// Unified error type across the `rebyte` engine and CLI.
#[derive(thiserror::Error, Debug)]
pub enum Error {
    #[error("reading {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{op} {path}: {source}")]
    Io {
        op: &'static str,
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("bad PE image: {0}")]
    BadImage(&'static str),
    #[error("bad COFF object: {0}")]
    BadObject(&'static str),
    #[error("placement error: {0}")]
    Placement(String),
    #[error("emulator {error:?} at {rip:#x}")]
    Emulator {
        error: unicorn_engine::unicorn_const::uc_error,
        rip: u64,
    },
    #[error("disassembly error: {0}")]
    Disassembly(String),
    #[error("{0}")]
    Service(String),
}

impl From<capstone::Error> for Error {
    fn from(value: capstone::Error) -> Self {
        Self::Disassembly(value.to_string())
    }
}

impl From<rebyte_core::Error> for Error {
    fn from(value: rebyte_core::Error) -> Self {
        match value {
            rebyte_core::Error::FileIo { path, source } => Self::Io {
                op: "accessing",
                path,
                source,
            },
            rebyte_core::Error::Message(msg) => Self::Service(msg),
            other => Self::Service(other.to_string()),
        }
    }
}

impl From<rebyte_storage::Error> for Error {
    fn from(value: rebyte_storage::Error) -> Self {
        match value {
            rebyte_storage::Error::Io { path, source } => Self::Io {
                op: "accessing",
                path,
                source,
            },
            other => Self::Service(other.to_string()),
        }
    }
}

impl From<serde_json::Error> for Error {
    fn from(value: serde_json::Error) -> Self {
        Self::Service(format!("invalid JSON payload: {value}"))
    }
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<rebyte_peer::Error> for Error {
    fn from(value: rebyte_peer::Error) -> Self {
        match value {
            rebyte_peer::Error::Storage(e) => e.into(),
            other => Self::Service(other.to_string()),
        }
    }
}
