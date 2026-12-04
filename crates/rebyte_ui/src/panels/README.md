# panels

Pure read-only Iced view layer for `rebyte_ui` — zero disk I/O, zero sorting, and zero `HashMap` construction inside `view()`:

- **`shared/`**: Shared visual widgets (`widgets.rs`) and display formatters (`format.rs`).
- **`layout/`**: Top overview strip (`overview.rs`), left area/class/function tree (`tree.rs`), and right live work lanes (`work_lanes.rs`).
- **`inspector/`**: Middle detail column tabs (`function.rs`, `now_card.rs`, `attempt_stages.rs`, `class_and_area.rs`, `agents.rs`, `size_bands.rs`).
