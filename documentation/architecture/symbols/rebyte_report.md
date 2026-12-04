# Symbols — `rebyte_report`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `tools/rebyte_report/src/main.rs` | 22 | `struct` | `Cli` | `private` |  |
| `tools/rebyte_report/src/main.rs` | 40 | `fn` | `main` | `private` |  |
| `tools/rebyte_report/src/main.rs` | 51 | `fn` | `resolve_root` | `private` |  |
| `tools/rebyte_report/src/main.rs` | 58 | `fn` | `run` | `private` |  |
| `tools/rebyte_report/src/report/checks.rs` | 12 | `struct` | `ListedItem` | `pub(crate)` | One engine area or library row derived from the project configuration and the claims. |
| `tools/rebyte_report/src/report/checks.rs` | 22 | `fn` | `build_lists` | `pub(crate)` | Builds ordered engine-area and library lists from `project` and active `claims`. |
| `tools/rebyte_report/src/report/checks.rs` | 52 | `fn` | `check_lists` | `pub(crate)` | Validates the configured areas & libraries against unit counts: every area listed once, on the right list. |
| `tools/rebyte_report/src/report/counts.rs` | 9 | `struct` | `Counts` | `pub(crate)` | One area's functions per picture bucket, plus its bytes. |
| `tools/rebyte_report/src/report/counts.rs` | 22 | `fn` | `done` | `pub(crate)` | Total functions considered complete (`accepted + library`). |
| `tools/rebyte_report/src/report/counts.rs` | 27 | `fn` | `total` | `pub(crate)` | Total functions across every state bucket. |
| `tools/rebyte_report/src/report/counts.rs` | 32 | `fn` | `finished` | `pub(crate)` | True when no functions remain in `review`, `parked`, or `open`. |
| `tools/rebyte_report/src/report/counts.rs` | 37 | `fn` | `buckets` | `pub(crate)` | Bucket counts in bar order: `[accepted, library, review, parked, open]`. |
| `tools/rebyte_report/src/report/counts.rs` | 47 | `fn` | `add_row` | `private` |  |
| `tools/rebyte_report/src/report/counts.rs` | 65 | `fn` | `count` | `pub(crate)` | Every area's counts by reconstruction state. |
| `tools/rebyte_report/src/report/generate.rs` | 14 | `fn` | `run` | `pub(crate)` | Draws the four status pictures into `dir` under `root`. Returns the exit code. |
| `tools/rebyte_report/src/report/generate.rs` | 43 | `fn` | `write_pictures` | `pub(crate)` |  |
| `tools/rebyte_report/src/svg/badges.rs` | 9 | `fn` | `draw_badges` | `pub(crate)` | Renders the summary badges SVG header at `path`. |
| `tools/rebyte_report/src/svg/checklist.rs` | 9 | `struct` | `ChecklistRow` | `pub(crate)` | One row of the checklist, in the roadmap's order. |
| `tools/rebyte_report/src/svg/checklist.rs` | 22 | `fn` | `buckets_done` | `pub(super)` |  |
| `tools/rebyte_report/src/svg/checklist.rs` | 26 | `fn` | `buckets_total` | `pub(super)` |  |
| `tools/rebyte_report/src/svg/checklist.rs` | 30 | `fn` | `buckets_finished` | `pub(super)` |  |
| `tools/rebyte_report/src/svg/checklist.rs` | 35 | `fn` | `draw_checklist` | `pub(crate)` | Renders the engine-area checklist SVG to `path`. |
| `tools/rebyte_report/src/svg/libraries.rs` | 10 | `struct` | `LibraryRow` | `pub(crate)` | One row of the libraries picture, in the roadmap's order. |
| `tools/rebyte_report/src/svg/libraries.rs` | 39 | `fn` | `draw_libraries` | `pub(crate)` | Renders the Track L libraries SVG to `path`. |
| `tools/rebyte_report/src/svg/primitives.rs` | 10 | `fn` | `percent` | `pub(crate)` | One decimal, rounded down, so only a finished count reads 100.0%. |
| `tools/rebyte_report/src/svg/primitives.rs` | 17 | `fn` | `escape` | `pub(crate)` | Escapes XML special characters for safe SVG text nodes. |
| `tools/rebyte_report/src/svg/primitives.rs` | 25 | `fn` | `text` | `pub(super)` | A text line; `halo` outlines it in the background colour so it reads over coloured cells. |
| `tools/rebyte_report/src/svg/primitives.rs` | 38 | `fn` | `label` | `pub(super)` |  |
| `tools/rebyte_report/src/svg/primitives.rs` | 60 | `fn` | `write_svg` | `pub(super)` |  |
| `tools/rebyte_report/src/svg/primitives.rs` | 74 | `fn` | `segment` | `pub(super)` | The path commands of a bar piece from x0 to x1, rounded where it meets an end of the track. |
| `tools/rebyte_report/src/svg/primitives.rs` | 125 | `fn` | `rule` | `pub(super)` |  |
| `tools/rebyte_report/src/svg/primitives.rs` | 133 | `fn` | `bar` | `pub(crate)` | A bar of one area's buckets: the open functions stay the track colour. |
| `tools/rebyte_report/src/svg/primitives.rs` | 153 | `fn` | `tick_box` | `pub(super)` | A rounded box, filled green with a tick when ticked. |
| `tools/rebyte_report/src/svg/primitives.rs` | 191 | `fn` | `next_mark` | `pub(super)` |  |
| `tools/rebyte_report/src/svg/primitives.rs` | 215 | `fn` | `legend` | `pub(super)` | Colour swatches with their names, then the "next" mark with what it marks. |
| `tools/rebyte_report/src/svg/treemap.rs` | 10 | `struct` | `TreemapArea` | `pub(crate)` | One area of the treemap. |
| `tools/rebyte_report/src/svg/treemap.rs` | 16 | `fn` | `squarify` | `pub(crate)` | Squarified treemap (Bruls, Huizing, van Wijk): one rectangle per value, in order. |
| `tools/rebyte_report/src/svg/treemap.rs` | 57 | `fn` | `worst` | `pub(super)` |  |
| `tools/rebyte_report/src/svg/treemap.rs` | 77 | `fn` | `lay_row` | `pub(super)` |  |
| `tools/rebyte_report/src/svg/treemap.rs` | 116 | `fn` | `area_cells` | `pub(super)` | One area of the treemap: a grid of one cell per function, filled row by row in |
| `tools/rebyte_report/src/svg/treemap.rs` | 183 | `fn` | `draw_treemap` | `pub(crate)` | Renders the squarified function-level treemap SVG to `path`. |
