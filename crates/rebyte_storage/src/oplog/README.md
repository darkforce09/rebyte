# `rebyte_storage::oplog`

The shared project data (members, claims, waivers, class and function records, verdicts, project configuration, pins, planted self-test bugs) stored as a log of signed operations instead of files.

## How it works

- **Operations.** Every change is one `Op`: the author's Ed25519 public key, a per-author sequence number, a hybrid logical clock value (wall-clock milliseconds plus a counter) and a typed body (`OpBody`). The author signs all of it. Bodies are encoded with `postcard`, never JSON.
- **One order for everyone.** Operations are applied in `(hlc, author, seq)` order. Every peer holding the same operations computes the same state, whatever order they arrived in.
- **Rules at apply time.** `apply.rs` has one rule per kind. A rule can reject an operation, for example a claim whose byte band overlaps another owner's claim on the same area (a wildcard such as `all-engine` is its own area; `rebyte claim add` checks engine-wide overlap before appending), a claim or drop for someone else by a non-owner, a config change by a non-owner. A rejected operation stays in `ops` with its reason, so every peer reports the same rejection. A local operation that would be rejected is not stored: `OpLog::append` returns the reason instead.
- **State is derived.** The `log_*` tables are rebuilt from `ops`. A late operation (one that sorts before something already applied) triggers a full replay. When `OPLOG_STATE_VERSION` changes, the state tables are dropped and replayed on open.
- **Verdicts follow the source.** A `unit.state` operation records the SHA-256 of the function's source. Readers pass the hash of their checked-out source, and a function with no verdict for that hash is stale.
- **Source hash.** `rebyte_core::domain::source_hash` defines it: SHA-256 over the function's `.cpp` and every project header it includes, directly or through other headers. A quoted `#include "x"` resolves against the including file's folder, then `engine/include/`; `#include <x>` resolves against `engine/include/` only; includes that resolve to no file under `engine/` (system and MSVC headers) are left out. Files are hashed in order of their `engine/`-relative path, each as the path, a zero byte, the content length (little-endian `u64`) and the content. A function with no source hashes zero files. A library source (`msvc:lib#N`, compiled from the pinned compiler's objects) hashes the source string itself.
- **Per-checkout cache.** `rebyte_core::db_access::log_cache` keeps each checkout's `units`, `functions`, `claims` and `waivers` rows (keyed by `worktree`) as a cache of the log: the freshness guard rewrites rows that differ from the log at the checkout's current source hashes, and `cache_stamps` records the log and source-tree stamps it last matched. Source hashes are remembered in `source_hashes`, keyed by each file's path, size and mtime. A stale function keeps its last verdict's source; a last state that counted as done reads as `review`, and `rebyte status` lists the stale count. Writes (`verify --update`, `run`, `split`, `waive sign`/`revoke`, `claim add`/`drop`) edit the cached rows and are then recorded as `unit.*`, `waiver.*` and `claim.*` operations.
- **Data states.** A version vector (highest `seq` per author) identifies a data state. The data vector leaves out each author's trailing `state.mark` operations, since a mark changes no data; its SHA-256 is the id written into commit trailers (`Rebyte-Data:`). `state.mark` records the vector so other peers can resolve the id, and is appended only when no peer has marked that state yet. `OpLog::snapshot_at` rebuilds a state in memory, `OpLog::snapshot_to` into a new database file.

## Files

- `keys.rs`: `PeerKey` (secret seed in `peer.key`) and `PeerId`.
- `op.rs`: `Op`, `OpBody`, `Hlc`, `Role`, signing bytes.
- `apply.rs`: the rules and the full replay.
- `store.rs`: the `OpLog` handle (`db.oplog()`): append, accept remote operations, version vectors, data states.
- `state.rs`: reads of the derived state (members, claims, waivers, classes, verdicts, configuration, pins, planted bugs).
- `schema.rs`: the `ops` table and the `log_*` state tables.

## Boundaries

This module neither networks nor reads files beyond `peer.key`. Sending operations between peers is the job of the peer crate, and deciding what a config value means is the job of `rebyte_core`.
