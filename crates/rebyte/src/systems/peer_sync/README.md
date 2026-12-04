# peer_sync

Connects a checkout to [rebyte_peer](/crates/rebyte_peer/README.md), which sends the signed operation log between contributors.

## How it works

- **Log access.** `CheckoutLog` hands `rebyte_peer` the checkout's `rebyte.db`: inside the daemon every call goes through the writer thread; in a CLI process it opens the database directly.
- **Key and settings.** The peer key is `.rebyte/config/peer.key` (the same key that signs operations). The relay URL, the endpoint port, the optional served relay and the addresses learned from a ticket live in `.rebyte/config/peer.json`, machine-local and never tracked.
- **Daemon.** `start_node` starts the peer node beside the IPC listener when `peer.json` names a relay or addresses (or asks the daemon to serve the relay). The node serves both `rebyte/oplog-sync/1` and `rebyte/cache-blobs/1` (backed by `.rebyte/cache/peer_objs/` and `cache.obj_cache_index`), installs a live `PeerBlobFetcher` for `CachedPeerVerifier`, and writes `.rebyte/run/peer_status.json` for `rebyte peer status`.
- **Without a daemon.** `ExitSync` records the log's stamp before a command; when the command added operations and no daemon is running, it syncs once with every reachable member (5 seconds per peer) and reports offline peers instead of failing.

- **Without a network.** `data_file.rs` carries the log in JSON files (`rebyte data export` and `rebyte data import`): each operation is the base64 of the bytes the sync protocol sends, with the exporter's version vector (`holds`) and the vector the importer must already hold (`assumes`) around them. An import goes through `insert_remote` like a network batch, a whole file or nothing. While the machine has no member list, the file's genesis must be signed by the inviter saved in `peer.json`, which is the rule a network join applies to the connection.

## Boundaries

No networking code lives here: endpoints, the sync and cache-blob protocols, and the relay live in `rebyte_peer`. Workflow handlers (`peer_commands.rs`, `cache_commands.rs`, `data_commands.rs`) and the export file format (`data_file.rs`) live here while `cli/peer.rs` and `cli/data.rs` remain thin clap dispatch shells.
