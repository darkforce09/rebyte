//! Core peer abstractions: operation-log access trait, machine-local `peer.json`, and join tickets.

pub(crate) mod access;
pub(crate) mod config;
pub(crate) mod ticket;

pub use access::LogAccess;
pub use config::{DEFAULT_RELAY_PORT, PeerConfig};
pub use ticket::Ticket;
