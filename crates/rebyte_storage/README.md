# rebyte_storage

**Zone:** `/crates` · **Role:** `storage`

Sole owner of `rusqlite` (`0.43.0`, `bundled`) across the `a3-cpp` workspace (`#![forbid(unsafe_code)]`, zero `rusqlite` types leaked in the public API).

Provides:
- Complete `rebyte.db` (26 tables, 11 of them the operation log) and read-only `ghidra.db` (8 tables) SQLite schemas with split `history_schema_version` (never dropped; backed up before migrations; preserved across worktree deletion) vs. `rebuildable_schema_version`.
- Direct WAL + `busy_timeout = 5000` connections (`Database::open_rw`), read-only connections (`Database::open_ro` with `PRAGMA query_only = ON`), read-only `ghidra.db` attachment (`ATTACH DATABASE 'file:...?mode=ro' AS ghidra;`), and a dedicated single-writer thread handle (`WriterHandle`) with graceful `PRAGMA wal_checkpoint(TRUNCATE)` shutdown.
- Permanent atomic `ghidra.db` builder for the pinned Ghidra export (`functions.tsv`, `callgraph-functions.tsv`, `vtables.tsv`, `rtti-classes.tsv`, `rtti-tree.txt`, `data-references.tsv`, `*/*.c`).
- The signed operation log (`db.oplog()`, [src/oplog](/crates/rebyte_storage/src/oplog/README.md)): Ed25519 peer keys (`ed25519-dalek`), `postcard`-encoded operations applied in one shared order, and the `log_*` state rebuilt from them. It holds all tracked project data: classes, function states, claims, waivers, configuration, pins and planted self-test bugs.
