# Symbols — `rebyte_peer`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte_peer/src/cache/protocol.rs` | 26 | `struct` | `CacheOffer` | `pub` | Metadata advertised by a peer for one cached portable `.obj` entry. |
| `crates/rebyte_peer/src/cache/protocol.rs` | 41 | `struct` | `CacheBlobPayload` | `pub` | Complete `.obj` blob + optional verdict metadata sent in response to `FetchBlob`. |
| `crates/rebyte_peer/src/cache/protocol.rs` | 56 | `enum` | `CacheRequest` | `pub` | Request message sent by a cache client over `CACHE_ALPN`. |
| `crates/rebyte_peer/src/cache/protocol.rs` | 67 | `enum` | `CacheResponse` | `pub` | Response message returned by a cache responder over `CACHE_ALPN`. |
| `crates/rebyte_peer/src/cache/protocol.rs` | 77 | `fn` | `is_amd64_coff` | `pub` | Returns `true` when `bytes` begins with a valid 20-byte Win64 AMD64 COFF header (`0x8664`). |
| `crates/rebyte_peer/src/cache/protocol.rs` | 83 | `fn` | `verify_blob_payload` | `pub` | Validates key identity, maximum size cap ([`MAX_CACHE_BLOB_BYTES`]), non-emptiness, and |
| `crates/rebyte_peer/src/cache/protocol.rs` | 109 | `fn` | `send_frame` | `private` |  |
| `crates/rebyte_peer/src/cache/protocol.rs` | 122 | `fn` | `recv_frame` | `private` |  |
| `crates/rebyte_peer/src/cache/protocol.rs` | 140 | `fn` | `send_request` | `pub(crate)` |  |
| `crates/rebyte_peer/src/cache/protocol.rs` | 144 | `fn` | `recv_request` | `pub(crate)` |  |
| `crates/rebyte_peer/src/cache/protocol.rs` | 148 | `fn` | `send_response` | `pub(crate)` |  |
| `crates/rebyte_peer/src/cache/protocol.rs` | 152 | `fn` | `recv_response` | `pub(crate)` |  |
| `crates/rebyte_peer/src/cache/store.rs` | 28 | `trait` | `CacheStore` | `pub` | Storage boundary for serving and receiving portable `.obj` / verdict cache entries. |
| `crates/rebyte_peer/src/cache/store.rs` | 46 | `struct` | `NoopCacheStore` | `pub` | No-op [`CacheStore`] used when a node is started without portable cache storage. |
| `crates/rebyte_peer/src/cache/store.rs` | 49 | `fn` | `available_keys` | `private` |  |
| `crates/rebyte_peer/src/cache/store.rs` | 53 | `fn` | `list_recent` | `private` |  |
| `crates/rebyte_peer/src/cache/store.rs` | 57 | `fn` | `read_blob` | `private` |  |
| `crates/rebyte_peer/src/cache/store.rs` | 61 | `fn` | `put_blob` | `private` |  |
| `crates/rebyte_peer/src/cache/store.rs` | 68 | `fn` | `blob_path_in_dir` | `pub` | Returns the sharded on-disk path `<blob_dir>/<key[..2]>/<key>.obj` for a portable cache key. |
| `crates/rebyte_peer/src/cache/store.rs` | 84 | `fn` | `write_blob_atomic` | `pub` | Atomically writes `bytes` to `dest` via a sibling temporary file + rename. |
| `crates/rebyte_peer/src/cache/store.rs` | 101 | `struct` | `FsCacheStore` | `pub` | Filesystem + `cache.obj_cache_index`-backed [`CacheStore`] implementation. |
| `crates/rebyte_peer/src/cache/store.rs` | 109 | `fn` | `new` | `pub` | Creates a cache store backed by `log` (`cache.obj_cache_index`) and `blob_dir` |
| `crates/rebyte_peer/src/cache/store.rs` | 114 | `fn` | `blob_dir` | `pub` | Returns the root directory where `.obj` blobs are stored. |
| `crates/rebyte_peer/src/cache/store.rs` | 118 | `fn` | `to_offers` | `private` |  |
| `crates/rebyte_peer/src/cache/store.rs` | 137 | `fn` | `available_keys` | `private` |  |
| `crates/rebyte_peer/src/cache/store.rs` | 145 | `fn` | `list_recent` | `private` |  |
| `crates/rebyte_peer/src/cache/store.rs` | 151 | `fn` | `read_blob` | `private` |  |
| `crates/rebyte_peer/src/cache/store.rs` | 177 | `fn` | `put_blob` | `private` |  |
| `crates/rebyte_peer/src/cache/store.rs` | 201 | `struct` | `CacheSyncReport` | `pub` | Summary of one peer cache pull exchange. |
| `crates/rebyte_peer/src/cache/store.rs` | 216 | `struct` | `CacheSyncOutcome` | `pub` | Result of pulling cache entries from one target peer. |
| `crates/rebyte_peer/src/cache/store.rs` | 224 | `fn` | `serve_cache_connection` | `pub(crate)` | Serves incoming requests on one authenticated `CACHE_ALPN` connection until the remote closes. |
| `crates/rebyte_peer/src/cache/store.rs` | 240 | `fn` | `handle_request` | `private` |  |
| `crates/rebyte_peer/src/cache/store.rs` | 269 | `fn` | `query_peer_keys` | `pub(crate)` | Queries `peer` over `CACHE_ALPN` for whichever keys in `keys` it holds. |
| `crates/rebyte_peer/src/cache/store.rs` | 302 | `fn` | `fetch_peer_blob` | `pub(crate)` | Fetches and SHA-256-verifies one `.obj` blob from `peer` over `CACHE_ALPN`. |
| `crates/rebyte_peer/src/cache/store.rs` | 339 | `fn` | `pull_cache_from_peer_async` | `pub` | Connects to `peer` over `CACHE_ALPN`, discovers missing portable keys (either from |
| `crates/rebyte_peer/src/cache/store.rs` | 445 | `fn` | `pull_cache_from_peer_blocking` | `pub` | Dials `targets` (or every active member other than `me`) over `CACHE_ALPN` and pulls missing |
| `crates/rebyte_peer/src/core/access.rs` | 9 | `trait` | `LogAccess` | `pub` | Runs a closure against the local `rebyte.db`. The daemon routes it through its writer thread; |
| `crates/rebyte_peer/src/core/access.rs` | 17 | `fn` | `call` | `pub(crate)` | Runs `f` on a blocking thread. |
| `crates/rebyte_peer/src/core/access.rs` | 31 | `struct` | `Rights` | `pub(crate)` | What a remote key may do on this machine, decided from the local log. |
| `crates/rebyte_peer/src/core/access.rs` | 40 | `fn` | `rights` | `pub(crate)` | Active members may read and write. While the log has no members at all, the inviter named in |
| `crates/rebyte_peer/src/core/access.rs` | 55 | `fn` | `other_members` | `pub(crate)` | Active members other than `me`. |
| `crates/rebyte_peer/src/core/access.rs` | 64 | `fn` | `vector` | `pub(crate)` |  |
| `crates/rebyte_peer/src/core/config.rs` | 19 | `struct` | `PeerConfig` | `pub` | How this machine reaches the other peers. |
| `crates/rebyte_peer/src/core/config.rs` | 40 | `fn` | `load` | `pub` | Reads `path`; a missing file is the empty configuration. |
| `crates/rebyte_peer/src/core/config.rs` | 49 | `fn` | `save` | `pub` | Writes `path`, creating its folder. |
| `crates/rebyte_peer/src/core/config.rs` | 59 | `fn` | `is_networked` | `pub` | True when this machine knows any way to reach another peer. |
| `crates/rebyte_peer/src/core/config.rs` | 64 | `fn` | `relay` | `pub` | The parsed relay URL. |
| `crates/rebyte_peer/src/core/config.rs` | 75 | `fn` | `inviter_id` | `pub` | The inviter key, if this machine joined through a ticket. |
| `crates/rebyte_peer/src/core/config.rs` | 84 | `fn` | `addresses_of` | `pub` | Direct addresses known for `peer`. |
| `crates/rebyte_peer/src/core/config.rs` | 91 | `fn` | `config_err` | `private` |  |
| `crates/rebyte_peer/src/core/ticket.rs` | 17 | `struct` | `Ticket` | `pub` | Printed by `rebyte peer invite`, consumed by `rebyte peer join`. |
| `crates/rebyte_peer/src/core/ticket.rs` | 26 | `fn` | `encode` | `pub` | `rebyte-ticket-` followed by the hex of the postcard encoding. |
| `crates/rebyte_peer/src/core/ticket.rs` | 33 | `fn` | `decode` | `pub` | Parses the text `encode` produced. |
| `crates/rebyte_peer/src/error.rs` | 5 | `enum` | `Error` | `pub` | Errors from peer configuration, tickets, networking and log access. |
| `crates/rebyte_peer/src/error.rs` | 21 | `fn` | `net` | `pub(crate)` |  |
| `crates/rebyte_peer/src/sync/node.rs` | 36 | `struct` | `NodeOptions` | `pub` | What `Node::start` needs from the caller. |
| `crates/rebyte_peer/src/sync/node.rs` | 46 | `struct` | `NodeStatus` | `pub` | Snapshot the daemon writes for `rebyte peer status`. |
| `crates/rebyte_peer/src/sync/node.rs` | 56 | `struct` | `PeerLink` | `pub` | One connected peer. |
| `crates/rebyte_peer/src/sync/node.rs` | 64 | `struct` | `Shared` | `private` |  |
| `crates/rebyte_peer/src/sync/node.rs` | 80 | `struct` | `PeerCacheClient` | `pub` | Clonable handle exposing live P2P cache fetches over the running daemon's `iroh::Endpoint` |
| `crates/rebyte_peer/src/sync/node.rs` | 89 | `fn` | `connected_peers` | `pub` | Returns the peers currently connected on the operation-log sync transport. |
| `crates/rebyte_peer/src/sync/node.rs` | 94 | `fn` | `query_keys_blocking` | `pub` | Queries currently connected peers over `CACHE_ALPN` for which keys in `keys` they hold. |
| `crates/rebyte_peer/src/sync/node.rs` | 121 | `fn` | `fetch_blob_blocking` | `pub` | Queries currently connected peers over `CACHE_ALPN` for `portable_key`, returning the |
| `crates/rebyte_peer/src/sync/node.rs` | 146 | `fn` | `pull_cache_from_peer` | `pub` | Pulls missing portable cache entries from `peer` into `store` over `CACHE_ALPN`. |
| `crates/rebyte_peer/src/sync/node.rs` | 168 | `struct` | `Node` | `pub` | The running node; `shutdown` stops it. |
| `crates/rebyte_peer/src/sync/node.rs` | 180 | `fn` | `start` | `pub` | Binds the endpoint (and the relay when `serve_relay` is set) and starts the node's tasks |
| `crates/rebyte_peer/src/sync/node.rs` | 186 | `fn` | `start_with_cache` | `pub` | Binds the endpoint (and the relay when `serve_relay` is set) and starts both the |
| `crates/rebyte_peer/src/sync/node.rs` | 238 | `fn` | `cache_client` | `pub` | Returns a clonable cache client bound to this node's live `iroh::Endpoint`. |
| `crates/rebyte_peer/src/sync/node.rs` | 243 | `fn` | `pull_cache_from_peer` | `pub` | Pulls missing portable `.obj` / verdict cache entries from `peer` into `store`. |
| `crates/rebyte_peer/src/sync/node.rs` | 257 | `fn` | `shutdown` | `pub` | Ends every session (each finishes its current batch first) and closes the endpoint. |
| `crates/rebyte_peer/src/sync/node.rs` | 272 | `fn` | `poll_changes` | `private` |  |
| `crates/rebyte_peer/src/sync/node.rs` | 291 | `fn` | `accept_loop` | `private` |  |
| `crates/rebyte_peer/src/sync/node.rs` | 304 | `fn` | `serve_incoming` | `private` |  |
| `crates/rebyte_peer/src/sync/node.rs` | 345 | `fn` | `dial_loop` | `private` |  |
| `crates/rebyte_peer/src/sync/node.rs` | 368 | `fn` | `targets` | `private` | Members to dial; a machine that joined but holds no members yet dials its inviter. |
| `crates/rebyte_peer/src/sync/node.rs` | 378 | `fn` | `dial` | `private` |  |
| `crates/rebyte_peer/src/sync/node.rs` | 400 | `fn` | `live_session` | `private` |  |
| `crates/rebyte_peer/src/sync/node.rs` | 446 | `fn` | `status_loop` | `private` |  |
| `crates/rebyte_peer/src/sync/node.rs` | 484 | `fn` | `lock` | `private` |  |
| `crates/rebyte_peer/src/sync/oneshot.rs` | 18 | `enum` | `OneShot` | `pub` | What a one-shot run does with each reachable member. |
| `crates/rebyte_peer/src/sync/oneshot.rs` | 27 | `struct` | `Outcome` | `pub` | Result for one target peer. |
| `crates/rebyte_peer/src/sync/oneshot.rs` | 34 | `fn` | `run_blocking` | `pub` | Dials `targets` (default: every other active member, or the inviter while the log has no |
| `crates/rebyte_peer/src/sync/oneshot.rs` | 46 | `fn` | `run` | `private` |  |
| `crates/rebyte_peer/src/sync/session.rs` | 25 | `enum` | `Mode` | `pub(crate)` |  |
| `crates/rebyte_peer/src/sync/session.rs` | 37 | `struct` | `SessionReport` | `pub` | What one session did. |
| `crates/rebyte_peer/src/sync/session.rs` | 51 | `struct` | `Stream` | `pub(crate)` |  |
| `crates/rebyte_peer/src/sync/session.rs` | 56 | `fn` | `run` | `pub(crate)` |  |
| `crates/rebyte_peer/src/sync/session.rs` | 138 | `fn` | `push` | `private` | Sends what the remote lacks, then `Idle`; in live mode repeats on every local change until |
| `crates/rebyte_peer/src/sync/session.rs` | 174 | `fn` | `pull` | `private` | Applies the remote's batches until it finishes its stream. |
| `crates/rebyte_peer/src/sync/session.rs` | 204 | `fn` | `note_ops` | `private` | Records that the remote holds `ops`. |
| `crates/rebyte_peer/src/sync/session.rs` | 218 | `fn` | `linger` | `private` | Lets the remote read the last frames before the connection goes away. |
| `crates/rebyte_peer/src/sync/session.rs` | 222 | `fn` | `report` | `private` |  |
| `crates/rebyte_peer/src/sync/session.rs` | 231 | `fn` | `lock` | `pub(crate)` |  |
| `crates/rebyte_peer/src/transport/endpoint.rs` | 16 | `fn` | `bind` | `pub(crate)` | Binds an endpoint signed by `seed`. The `Minimal` preset adds no address lookup (no n0 DNS or |
| `crates/rebyte_peer/src/transport/endpoint.rs` | 35 | `fn` | `peer_addr` | `pub(crate)` | How to dial `peer`: the configured relay plus any direct addresses learned from a ticket. |
| `crates/rebyte_peer/src/transport/endpoint.rs` | 48 | `fn` | `peer_id` | `pub(crate)` |  |
| `crates/rebyte_peer/src/transport/relay.rs` | 13 | `struct` | `RelayServer` | `pub` | A running relay server. |
| `crates/rebyte_peer/src/transport/relay.rs` | 19 | `fn` | `start` | `pub` | Starts the relay on `bind` (inside a Tokio runtime). |
| `crates/rebyte_peer/src/transport/relay.rs` | 27 | `fn` | `addr` | `pub` | The address the relay listens on. |
| `crates/rebyte_peer/src/transport/relay.rs` | 32 | `fn` | `shutdown` | `pub` | Stops the relay and waits for its tasks. |
| `crates/rebyte_peer/src/transport/relay.rs` | 38 | `fn` | `run_relay_blocking` | `pub` | Runs the relay on `bind` until Ctrl-C (or SIGTERM on Unix); `ready` gets the bound address. |
| `crates/rebyte_peer/src/transport/relay.rs` | 52 | `fn` | `runtime` | `pub(crate)` |  |
| `crates/rebyte_peer/src/transport/relay.rs` | 60 | `fn` | `shutdown_signal` | `private` |  |
| `crates/rebyte_peer/src/transport/wire.rs` | 16 | `enum` | `Msg` | `pub(crate)` |  |
| `crates/rebyte_peer/src/transport/wire.rs` | 28 | `fn` | `send` | `pub(crate)` |  |
| `crates/rebyte_peer/src/transport/wire.rs` | 36 | `fn` | `recv` | `pub(crate)` | The next message, or `None` when the other side finished its stream. |
