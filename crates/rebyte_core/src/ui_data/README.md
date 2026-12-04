# ui_data

Read-only SQLite projection, incremental sync, and zero-disk-walk progress snapshots for `rebyte watch` and `rebyte_ui`:

- **`index/`**: Independently versioned `Arc<UnitIndex>` and `Arc<CallIndex>` (`UiIndex`), typed `CallRow`, O(1) address/area/header lookups, and zero-alloc hex filtering.
- **`sync/`**: Checkout path resolution (`checkout_paths.rs`), persistent read-only `IndexSync` gated by `data_version` and `units_revision` (`index_sync.rs`), and daemon `subscribe` event stream (`live_subscription.rs`).
- **`snapshot/`**: Daemon-driven live activity models (`live_status.rs`) and typed progress snapshot math (`progress_snapshot.rs`).
