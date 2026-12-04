# cache

Native `iroh` multi-ALPN peer-to-peer `.obj` and verdict cache sharing (`b"rebyte/cache-blobs/1"`), served alongside the untouched operation-log sync protocol (`b"rebyte/oplog-sync/1"`) on the same authenticated `iroh::Endpoint`.

## Modules

- **protocol.rs**: ALPN constant (`CACHE_ALPN`), postcard-framed request/response wire messages (`HaveKeys`, `ListRecent`, `FetchBlob`), strict 16 MiB blob size cap, SHA-256 verification (`verify_blob_payload`), and Win64 AMD64 COFF magic validation (`is_amd64_coff`).
- **store.rs**: `CacheStore` storage boundary trait, `NoopCacheStore`, filesystem + `cache.obj_cache_index`-backed `FsCacheStore`, incoming cache responder (`serve_cache_connection`), and one-shot / live peer pull helpers (`pull_cache_from_peer_async`, `pull_cache_from_peer_blocking`).
- **tests.rs**: Framing/tamper validation tests and two-node loopback E2E verification covering both untouched `rebyte/oplog-sync/1` and `rebyte/cache-blobs/1`.

## Invariants

- Authenticated active members only (`rights.read`); non-members and unauthenticated joiners are refused before any stream opens.
- Every received `.obj` blob is bounded to `MAX_CACHE_BLOB_BYTES` (16 MiB) and SHA-256 verified before touching disk or `cache.obj_cache_index`.
- Zero writes to permanent signed `state.db::ops`.
