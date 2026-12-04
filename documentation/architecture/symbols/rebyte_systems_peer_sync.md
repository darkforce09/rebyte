# Symbols — `rebyte_systems_peer_sync`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/peer_sync/cache_commands.rs` | 21 | `struct` | `NodePeerBlobFetcher` | `pub(super)` | Bridges a live daemon [`PeerCacheClient`] into [`PeerBlobFetcher`] for `CachedPeerVerifier`. |
| `crates/rebyte/src/systems/peer_sync/cache_commands.rs` | 26 | `fn` | `new` | `pub(super)` |  |
| `crates/rebyte/src/systems/peer_sync/cache_commands.rs` | 32 | `fn` | `fetch_blob` | `private` |  |
| `crates/rebyte/src/systems/peer_sync/cache_commands.rs` | 46 | `fn` | `scan_blob_dir` | `private` | Counts `.obj` files and total bytes currently stored under `blob_dir` (2-level `<xx>/<key>.obj`). |
| `crates/rebyte/src/systems/peer_sync/cache_commands.rs` | 74 | `fn` | `peer_cache_status` | `pub` | `rebyte peer cache status [--json]`: prints local portable `.obj` / verdict cache statistics. |
| `crates/rebyte/src/systems/peer_sync/cache_commands.rs` | 106 | `fn` | `peer_cache_sync` | `pub` | `rebyte peer cache sync [peer] [--limit N]`: pulls missing portable `.obj` and verdict entries |
| `crates/rebyte/src/systems/peer_sync/data_commands.rs` | 26 | `fn` | `data_export` | `pub` | `rebyte data export`: writes the operations a machine at `have` lacks (all of them without |
| `crates/rebyte/src/systems/peer_sync/data_commands.rs` | 66 | `fn` | `data_import` | `pub` | `rebyte data import`: applies export files written on another machine, in part order. |
| `crates/rebyte/src/systems/peer_sync/data_commands.rs` | 135 | `fn` | `display_name` | `private` | The member's name for a hex peer id, or the id's first 16 characters. |
| `crates/rebyte/src/systems/peer_sync/data_commands.rs` | 143 | `fn` | `part_path` | `private` | `path` for a one-file export; `name.N.ext` beside it for part `N` of several. |
| `crates/rebyte/src/systems/peer_sync/data_commands.rs` | 158 | `fn` | `read_log_file` | `private` |  |
| `crates/rebyte/src/systems/peer_sync/data_commands.rs` | 172 | `fn` | `write_log_file` | `private` | One operation per line, so two exports differ only where their operations do. |
| `crates/rebyte/src/systems/peer_sync/data_commands.rs` | 184 | `fn` | `data_id` | `pub` | `rebyte data id`: prints the id of the current data state. |
| `crates/rebyte/src/systems/peer_sync/data_commands.rs` | 192 | `fn` | `data_mark` | `pub` | `rebyte data mark`: records the current data state in the operation log and prints its id. |
| `crates/rebyte/src/systems/peer_sync/data_commands.rs` | 205 | `fn` | `data_at` | `pub` | `rebyte data at`: inspects a historical data state or exports it as a standalone `rebyte.db`. |
| `crates/rebyte/src/systems/peer_sync/data_commands.rs` | 252 | `fn` | `resolve` | `private` | The state's version vector, syncing with members until it arrives or `wait` runs out. |
| `crates/rebyte/src/systems/peer_sync/data_file.rs` | 20 | `struct` | `LogFile` | `pub(super)` | One export file. |
| `crates/rebyte/src/systems/peer_sync/data_file.rs` | 40 | `struct` | `ImportSummary` | `pub(super)` | What [`import_file`] did. |
| `crates/rebyte/src/systems/peer_sync/data_file.rs` | 50 | `fn` | `export_files` | `pub(super)` | The operations of `db` that a machine at `known` lacks, in files of at most `max_ops` |
| `crates/rebyte/src/systems/peer_sync/data_file.rs` | 100 | `fn` | `import_file` | `pub(super)` | Applies `file` to `db`, all of it or nothing. It fails on a forged or damaged operation, on a |
| `crates/rebyte/src/systems/peer_sync/data_file.rs` | 148 | `fn` | `check_genesis` | `private` | A machine without a member list takes a project only from the owner whose ticket it joined |
| `crates/rebyte/src/systems/peer_sync/data_file.rs` | 171 | `fn` | `text_vector` | `pub(super)` | `vector` with hex author ids, as the file stores it. |
| `crates/rebyte/src/systems/peer_sync/data_file.rs` | 179 | `fn` | `parse_vector` | `pub(super)` | A version vector read from a file's `holds` or `assumes`. |
| `crates/rebyte/src/systems/peer_sync/data_file.rs` | 186 | `fn` | `short` | `pub(super)` | The first 16 characters of a hex peer id, as `rebyte peer status` prints it. |
| `crates/rebyte/src/systems/peer_sync/data_file.rs` | 190 | `fn` | `refused` | `private` |  |
| `crates/rebyte/src/systems/peer_sync/data_file.rs` | 197 | `fn` | `base64_encode` | `pub(super)` | Standard base64 with padding (RFC 4648). |
| `crates/rebyte/src/systems/peer_sync/data_file.rs` | 216 | `fn` | `base64_decode` | `pub(super)` | Decodes [`base64_encode`] output; anything else is an error. |
| `crates/rebyte/src/systems/peer_sync/data_file.rs` | 239 | `fn` | `sextet` | `private` |  |
| `crates/rebyte/src/systems/peer_sync/node.rs` | 24 | `struct` | `CheckoutLog` | `pub` | The checkout's `rebyte.db`, reached through the daemon's writer thread when one is installed, |
| `crates/rebyte/src/systems/peer_sync/node.rs` | 30 | `fn` | `for_root` | `pub` | The log of the checkout at `root` (honours `--db`). |
| `crates/rebyte/src/systems/peer_sync/node.rs` | 38 | `fn` | `run` | `private` |  |
| `crates/rebyte/src/systems/peer_sync/node.rs` | 49 | `struct` | `PeerSetup` | `pub` | This machine's peer key and `peer.json`. |
| `crates/rebyte/src/systems/peer_sync/node.rs` | 57 | `fn` | `load` | `pub` | Loads the key (creating it when missing) and `peer.json` for the checkout at `root`. |
| `crates/rebyte/src/systems/peer_sync/node.rs` | 67 | `fn` | `save` | `pub` | Writes `peer.json` back. |
| `crates/rebyte/src/systems/peer_sync/node.rs` | 73 | `fn` | `daemon_running` | `pub` | True while a daemon holds this checkout's lock (it then owns the peer endpoint). |
| `crates/rebyte/src/systems/peer_sync/node.rs` | 79 | `fn` | `start_node` | `pub` | Starts the daemon's peer node when `peer.json` names a relay or addresses, or asks for the relay. |
| `crates/rebyte/src/systems/peer_sync/node.rs` | 115 | `fn` | `sync_now` | `pub` | Runs one sync with `targets` (default: every other member) from this process. |
| `crates/rebyte/src/systems/peer_sync/node.rs` | 133 | `struct` | `ExitSync` | `pub` | Remembers the log's stamp before a command so the command's writes can be synced on exit. |
| `crates/rebyte/src/systems/peer_sync/node.rs` | 140 | `fn` | `arm` | `pub` | `None` unless this machine is networked; no network or database work happens otherwise. |
| `crates/rebyte/src/systems/peer_sync/node.rs` | 151 | `fn` | `finish` | `pub` | Syncs once when the command wrote operations and no daemon will push them. |
| `crates/rebyte/src/systems/peer_sync/node.rs` | 175 | `fn` | `stamp` | `private` |  |
| `crates/rebyte/src/systems/peer_sync/peer_commands.rs` | 22 | `fn` | `peer_init` | `pub` | `rebyte peer init`: starts the member list with this machine's key as the first owner. |
| `crates/rebyte/src/systems/peer_sync/peer_commands.rs` | 40 | `fn` | `peer_id` | `pub` | `rebyte peer id`: prints this machine's peer id. |
| `crates/rebyte/src/systems/peer_sync/peer_commands.rs` | 48 | `fn` | `peer_invite` | `pub` | `rebyte peer invite`: adds a member (owner only) and prints the join ticket. |
| `crates/rebyte/src/systems/peer_sync/peer_commands.rs` | 94 | `fn` | `peer_join` | `pub` | `rebyte peer join`: saves the relay from an owner's ticket and pulls the full operation log. |
| `crates/rebyte/src/systems/peer_sync/peer_commands.rs` | 157 | `fn` | `peer_list` | `pub` | `rebyte peer list`: prints every member ever added with role and active status. |
| `crates/rebyte/src/systems/peer_sync/peer_commands.rs` | 175 | `fn` | `peer_remove` | `pub` | `rebyte peer remove`: removes a member (owner only) by name or peer id. |
| `crates/rebyte/src/systems/peer_sync/peer_commands.rs` | 183 | `fn` | `peer_set_role` | `pub` | `rebyte peer role`: changes a member's role (owner only). |
| `crates/rebyte/src/systems/peer_sync/peer_commands.rs` | 192 | `fn` | `peer_status` | `pub` | `rebyte peer status`: prints local identity, relay, data state, peer distances, and rejected ops. |
| `crates/rebyte/src/systems/peer_sync/peer_commands.rs` | 283 | `fn` | `peer_sync` | `pub` | `rebyte peer sync`: exchanges missing operations once with every reachable member. |
| `crates/rebyte/src/systems/peer_sync/peer_commands.rs` | 312 | `fn` | `peer_set` | `pub` | `rebyte peer set`: sets a machine-local setting in `.rebyte/config/peer.json`. |
| `crates/rebyte/src/systems/peer_sync/peer_commands.rs` | 351 | `fn` | `run_relay` | `pub` | `rebyte relay`: runs the relay server in the foreground. |
| `crates/rebyte/src/systems/peer_sync/peer_commands.rs` | 363 | `fn` | `distance` | `private` | Operations we hold that `theirs` lacks, and the reverse. |
| `crates/rebyte/src/systems/peer_sync/peer_commands.rs` | 375 | `fn` | `append` | `private` |  |
| `crates/rebyte/src/systems/peer_sync/peer_commands.rs` | 387 | `fn` | `members` | `private` |  |
| `crates/rebyte/src/systems/peer_sync/peer_commands.rs` | 391 | `fn` | `names` | `pub(super)` |  |
| `crates/rebyte/src/systems/peer_sync/peer_commands.rs` | 398 | `fn` | `label` | `pub(super)` |  |
| `crates/rebyte/src/systems/peer_sync/peer_commands.rs` | 406 | `fn` | `resolve` | `pub(super)` | A member named by peer id (64 hex digits) or by its exact display name. |
| `crates/rebyte/src/systems/peer_sync/peer_commands.rs` | 424 | `fn` | `parse_role` | `private` |  |
| `crates/rebyte/src/systems/peer_sync/peer_commands.rs` | 429 | `fn` | `node_status` | `private` |  |
| `crates/rebyte/src/systems/peer_sync/peer_commands.rs` | 434 | `fn` | `ignored_note` | `private` |  |
