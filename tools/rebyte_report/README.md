# rebyte_report (`rebyte-report`)

Standalone repository status SVG generator kept under `/tools/` (never linked into `rebyte`). Reads unit counts, claims and project configuration from `rebyte.db` (the operation log) to render the four README status pictures:

- `status-badges.svg`
- `status-checklist.svg`
- `status-libraries.svg`
- `status-treemap.svg`

## Usage

```bash
cargo run --locked -p rebyte_report -- documentation/status
cargo run --locked -p rebyte_report -- --db /path/to/rebyte.db documentation/status
```

## Boundaries

- Depends only on `rebyte_storage`, `rebyte_core`, and `clap` (never on `rebyte`, `rebyte_ui`, `rusqlite`, `iced`, `unicorn-engine`, or `capstone`).
- No crate under `/crates/` may depend on `rebyte_report`.
- Fails before writing any SVG if an area or library in the project configuration has no classes in the log (or the reverse).
