# verify/service

Composable verification service trait (`Verifier`) separating candidate compilation, equivalence checking, settled-sibling checks, and seed diagnosis from transport and caching concerns.

## Modules

- **mod.rs**: `Verifier` trait (`compile_and_check`, `compile_only`, `check_object`, `check_siblings`, `diagnose_seed`), `VerifyRequest`, `VerifyResponse`, `VerifyCacheHit`, and workspace default helper (`default_verifier`).
- **local.rs**: `LocalVerifier` delegating directly to local MSVC compilation (`unit_check`) and 5,000-seed differential emulation (`emulation_check`).
- **peer_cached.rs**: `CachedPeerVerifier<V: Verifier>` decorator checking portable cross-OS `.obj` / verdict caches (`cache.obj_cache_index` + `.rebyte/cache/peer_objs/`) and optional live P2P cache peers (`PeerBlobFetcher`, 1.5 s timeout, zero stall offline) before delegating to `V`, validating SHA-256 and Win64 AMD64 COFF magic on every hit.
- **tests.rs**: Unit tests for `LocalVerifier`, `CachedPeerVerifier` hit/miss and remote peer transfer/tamper rejection, and portable cross-OS `.obj` key determinism (`Z:\a\b` vs `C:\a\b`, `/cgthreads1` stripping, flag ordering).
