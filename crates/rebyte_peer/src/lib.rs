#![forbid(unsafe_code)]
//! `rebyte_peer`: sends the signed operation log between contributors over iroh, and runs the
//! iroh relay server inside `rebyte`. The only crate that links `iroh`, `iroh-relay` and their
//! networking stack.

mod cache;
mod core;
mod error;
mod sync;
mod transport;

#[cfg(test)]
mod tests;

pub use cache::{
    CACHE_ALPN, CacheBlobPayload, CacheOffer, CacheRequest, CacheResponse, CacheStore,
    CacheSyncOutcome, CacheSyncReport, FsCacheStore, MAX_CACHE_BLOB_BYTES, MAX_HAVE_KEYS,
    NoopCacheStore, blob_path_in_dir, is_amd64_coff, pull_cache_from_peer_async,
    pull_cache_from_peer_blocking, sha256_hex, verify_blob_payload, write_blob_atomic,
};
pub use core::{DEFAULT_RELAY_PORT, LogAccess, PeerConfig, Ticket};
pub use error::{Error, Result};
pub use sync::{
    Node, NodeOptions, NodeStatus, OneShot, Outcome, PeerCacheClient, PeerLink, SessionReport,
    run_blocking,
};
pub use transport::{RelayServer, run_relay_blocking};
