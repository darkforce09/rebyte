//! Native `iroh` multi-ALPN P2P cache protocol (`b"rebyte/cache-blobs/1"`):
//! postcard-framed key negotiation, SHA-256-verified `.obj` blob transfer, and
//! `CacheStore` abstraction over `rebyte_storage::Database`.

mod protocol;
mod store;

#[cfg(test)]
mod tests;

pub use protocol::{
    CACHE_ALPN, CacheBlobPayload, CacheOffer, CacheRequest, CacheResponse, MAX_CACHE_BLOB_BYTES,
    MAX_HAVE_KEYS, is_amd64_coff, sha256_hex, verify_blob_payload,
};
pub use store::{
    CacheStore, CacheSyncOutcome, CacheSyncReport, FsCacheStore, NoopCacheStore, blob_path_in_dir,
    pull_cache_from_peer_async, pull_cache_from_peer_blocking, write_blob_atomic,
};
pub(crate) use store::{fetch_peer_blob, query_peer_keys, serve_cache_connection};
