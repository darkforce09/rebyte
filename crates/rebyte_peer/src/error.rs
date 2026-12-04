//! Error type of the peer crate.

/// Errors from peer configuration, tickets, networking and log access.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Storage(#[from] rebyte_storage::Error),
    /// The caller's log access failed (for example the daemon's writer is gone).
    #[error("log access: {0}")]
    Access(String),
    #[error("network: {0}")]
    Net(String),
    #[error("peer config {path}: {message}")]
    Config { path: String, message: String },
    #[error("ticket: {0}")]
    Ticket(String),
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn net(e: impl std::fmt::Display) -> Error {
    Error::Net(e.to_string())
}
