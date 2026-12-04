# `rebyte_storage::components`

Scoped per-table SQLite handles with each record type colocated in the module that owns its table:

- `units/`: Branch-scoped `units` + `functions` row types (`record.rs`) and read/write handles (`read.rs`, `write.rs`).
- `history/`: Permanent history tables (`jobs.rs`, `calls.rs`, stage labels in `call_stage.rs`) and the call texts of the attached `trace.db` (`traces.rs`): each distinct text once in `trace_blobs`, linked to its `calls` row by kind in `call_trace`, written in the same transaction as the row.
- `ledgers/`: Log-derived contributor ledgers (`claims.rs`, `waivers.rs`).
- `caches/`: Shared workstation caches (`verdicts.rs`, `embeddings.rs`, `corpus_features.rs`, `skipped_addrs.rs`, `undname.rs`).
