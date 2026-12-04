# `rebyte_storage::core`

Core persistence engine for `rebyte_storage`, organized as strict branch-vs-leaf subfolders:

- `database/`: SQLite connection lifecycle (`db.rs`), `meta` key/value settings (`meta.rs`), worktree registry & row type (`worktrees.rs`), and single-writer thread handle (`writer.rs`).
- `schema/`: SQLite DDL schemas and lossless in-place migrations (`tables.rs`, `ghidra_tables.rs`).
