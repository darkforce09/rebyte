# Symbols — `rebyte_ui`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte_ui/src/lib.rs` | 22 | `fn` | `run` | `pub` | Launches the native Iced live progress dashboard window for `repo` (optional worktree filter). |
| `crates/rebyte_ui/src/panels/inspector/agents.rs` | 14 | `fn` | `agents_tab` | `pub(super)` |  |
| `crates/rebyte_ui/src/panels/inspector/agents.rs` | 98 | `fn` | `disclosure_row` | `private` |  |
| `crates/rebyte_ui/src/panels/inspector/agents.rs` | 123 | `fn` | `agent_columns` | `private` | Cards per row from the inspector's width (window minus the two side columns). |
| `crates/rebyte_ui/src/panels/inspector/agents.rs` | 128 | `fn` | `card_grid` | `private` |  |
| `crates/rebyte_ui/src/panels/inspector/agents.rs` | 148 | `fn` | `agent_card` | `private` |  |
| `crates/rebyte_ui/src/panels/inspector/attempt_stages.rs` | 10 | `fn` | `attempt_stages` | `pub(super)` |  |
| `crates/rebyte_ui/src/panels/inspector/class_and_area.rs` | 14 | `fn` | `class_view` | `pub(super)` |  |
| `crates/rebyte_ui/src/panels/inspector/class_and_area.rs` | 108 | `fn` | `area_view` | `pub(super)` |  |
| `crates/rebyte_ui/src/panels/inspector/function.rs` | 18 | `fn` | `function_tab` | `pub(super)` |  |
| `crates/rebyte_ui/src/panels/inspector/function.rs` | 35 | `fn` | `function_view` | `private` |  |
| `crates/rebyte_ui/src/panels/inspector/function.rs` | 98 | `fn` | `tries_table` | `private` |  |
| `crates/rebyte_ui/src/panels/inspector/mod.rs` | 23 | `fn` | `view` | `pub(crate)` |  |
| `crates/rebyte_ui/src/panels/inspector/now_card.rs` | 12 | `fn` | `now_card` | `pub(super)` | The single most important card: what is happening to this function now. |
| `crates/rebyte_ui/src/panels/inspector/now_card.rs` | 167 | `fn` | `step` | `private` |  |
| `crates/rebyte_ui/src/panels/inspector/size_bands.rs` | 13 | `fn` | `size_band_tab` | `pub(super)` |  |
| `crates/rebyte_ui/src/panels/inspector/size_bands.rs` | 197 | `fn` | `size_bands_tab` | `pub(super)` |  |
| `crates/rebyte_ui/src/panels/layout/overview.rs` | 11 | `fn` | `view` | `pub(crate)` | Four glanceable cells: whole project, current size band, live pipeline, spend. |
| `crates/rebyte_ui/src/panels/layout/tree.rs` | 16 | `fn` | `view` | `pub(crate)` |  |
| `crates/rebyte_ui/src/panels/layout/tree.rs` | 41 | `fn` | `tree` | `private` |  |
| `crates/rebyte_ui/src/panels/layout/tree.rs` | 64 | `fn` | `group_label` | `private` |  |
| `crates/rebyte_ui/src/panels/layout/tree.rs` | 68 | `fn` | `disclosure` | `private` |  |
| `crates/rebyte_ui/src/panels/layout/tree.rs` | 76 | `fn` | `push_area` | `private` |  |
| `crates/rebyte_ui/src/panels/layout/tree.rs` | 161 | `fn` | `live_badge` | `private` |  |
| `crates/rebyte_ui/src/panels/layout/tree.rs` | 178 | `fn` | `push_class` | `private` |  |
| `crates/rebyte_ui/src/panels/layout/tree.rs` | 278 | `fn` | `hits` | `private` |  |
| `crates/rebyte_ui/src/panels/layout/work_lanes.rs` | 19 | `fn` | `view` | `pub(crate)` |  |
| `crates/rebyte_ui/src/panels/layout/work_lanes.rs` | 75 | `fn` | `lane` | `private` |  |
| `crates/rebyte_ui/src/panels/layout/work_lanes.rs` | 199 | `fn` | `compact_row` | `private` | One line per agent: hue, class, target, elapsed. |
| `crates/rebyte_ui/src/panels/layout/work_lanes.rs` | 242 | `fn` | `agent_row` | `private` |  |
| `crates/rebyte_ui/src/panels/layout/work_lanes.rs` | 292 | `fn` | `loose_row` | `private` | Work whose unit is not in the live list: a unit that just finished, or a |
| `crates/rebyte_ui/src/panels/layout/work_lanes.rs` | 337 | `fn` | `finished` | `private` |  |
| `crates/rebyte_ui/src/panels/mod.rs` | 18 | `fn` | `view` | `pub(crate)` |  |
| `crates/rebyte_ui/src/panels/mod.rs` | 71 | `fn` | `titlebar` | `private` |  |
| `crates/rebyte_ui/src/panels/shared/format.rs` | 6 | `fn` | `fmt_int` | `pub(crate)` | Formats a signed integer with thousands separators. |
| `crates/rebyte_ui/src/panels/shared/format.rs` | 16 | `fn` | `clock` | `pub(crate)` | Formats a Unix timestamp as local `HH:MM:SS`. |
| `crates/rebyte_ui/src/panels/shared/format.rs` | 25 | `fn` | `elapsed` | `pub(crate)` | Formats a non-negative duration as `"41 s"`, `"3 m 10 s"`, or `"2 h 05 m"`. |
| `crates/rebyte_ui/src/panels/shared/format.rs` | 37 | `fn` | `money` | `pub(crate)` | Formats a USD amount with magnitude-appropriate precision. |
| `crates/rebyte_ui/src/panels/shared/format.rs` | 50 | `fn` | `short_model` | `pub(crate)` | Shortens model identifiers such as `muse-spark-1.3-contributor:low` to `muse low`. |
| `crates/rebyte_ui/src/panels/shared/widgets.rs` | 26 | `fn` | `bar` | `pub(crate)` | A macOS storage-style bar: colored segments over a track. |
| `crates/rebyte_ui/src/panels/shared/widgets.rs` | 62 | `fn` | `progress` | `pub(crate)` |  |
| `crates/rebyte_ui/src/panels/shared/widgets.rs` | 71 | `fn` | `dot` | `pub(crate)` |  |
| `crates/rebyte_ui/src/panels/shared/widgets.rs` | 79 | `fn` | `ring` | `private` |  |
| `crates/rebyte_ui/src/panels/shared/widgets.rs` | 88 | `fn` | `state_dot` | `pub(crate)` | The recipe state as a dot: filled for decided states, hollow for open. |
| `crates/rebyte_ui/src/panels/shared/widgets.rs` | 95 | `fn` | `outcome_dot` | `pub(crate)` |  |
| `crates/rebyte_ui/src/panels/shared/widgets.rs` | 100 | `fn` | `stripe` | `pub(crate)` | A rounded vertical stripe in the agent's area hue. |
| `crates/rebyte_ui/src/panels/shared/widgets.rs` | 108 | `fn` | `pill` | `pub(crate)` |  |
| `crates/rebyte_ui/src/panels/shared/widgets.rs` | 119 | `fn` | `verdict_pill` | `pub(crate)` |  |
| `crates/rebyte_ui/src/panels/shared/widgets.rs` | 128 | `fn` | `state_pill` | `pub(crate)` |  |
| `crates/rebyte_ui/src/panels/shared/widgets.rs` | 141 | `fn` | `chip` | `pub(crate)` | The agent chip: area name in its hue, the color that marks this agent everywhere. |
| `crates/rebyte_ui/src/panels/shared/widgets.rs` | 158 | `fn` | `label` | `pub(crate)` |  |
| `crates/rebyte_ui/src/panels/shared/widgets.rs` | 162 | `fn` | `hline` | `pub(crate)` |  |
| `crates/rebyte_ui/src/panels/shared/widgets.rs` | 170 | `fn` | `vline` | `pub(crate)` |  |
| `crates/rebyte_ui/src/panels/shared/widgets.rs` | 179 | `fn` | `card` | `pub(crate)` | A card with a header strip and a body. |
| `crates/rebyte_ui/src/panels/shared/widgets.rs` | 197 | `fn` | `plain_card` | `pub(crate)` |  |
| `crates/rebyte_ui/src/panels/shared/widgets.rs` | 208 | `fn` | `empty` | `pub(crate)` |  |
| `crates/rebyte_ui/src/panels/shared/widgets.rs` | 224 | `fn` | `segmented` | `pub(crate)` | A macOS segmented control. |
| `crates/rebyte_ui/src/panels/shared/widgets.rs` | 254 | `fn` | `list_row` | `pub(crate)` | A full-width list row with hover and selection tint. |
| `crates/rebyte_ui/src/state/live_work.rs` | 13 | `enum` | `Lane` | `pub(crate)` | Pipeline lane in which a live agent is currently executing. |
| `crates/rebyte_ui/src/state/live_work.rs` | 21 | `enum` | `Activity` | `pub(crate)` | Fine-grained current activity of a live agent within its pipeline lane. |
| `crates/rebyte_ui/src/state/live_work.rs` | 38 | `fn` | `lane` | `pub(crate)` |  |
| `crates/rebyte_ui/src/state/live_work.rs` | 47 | `fn` | `label` | `pub(crate)` | Zero-allocation human-readable label for the current stage. |
| `crates/rebyte_ui/src/state/live_work.rs` | 60 | `fn` | `progress` | `pub(crate)` | Fraction through the try: model ≈ first third, compile second, emulator last. |
| `crates/rebyte_ui/src/state/live_work.rs` | 75 | `fn` | `index` | `pub(crate)` |  |
| `crates/rebyte_ui/src/state/live_work.rs` | 83 | `fn` | `icon` | `pub(crate)` |  |
| `crates/rebyte_ui/src/state/live_work.rs` | 91 | `fn` | `title` | `pub(crate)` |  |
| `crates/rebyte_ui/src/state/live_work.rs` | 102 | `struct` | `Agent` | `pub(crate)` | One live unit in flight across the model, compiler, or emulator lanes. |
| `crates/rebyte_ui/src/state/live_work.rs` | 119 | `struct` | `LiveWork` | `pub(crate)` | Active units and loose compiler/emulator runs with no unit directory behind them. |
| `crates/rebyte_ui/src/state/live_work.rs` | 126 | `fn` | `is_header` | `pub(crate)` |  |
| `crates/rebyte_ui/src/state/live_work.rs` | 131 | `fn` | `target` | `pub(crate)` | `0x140bd…` for a function, `class header` for the class-header ladder. |
| `crates/rebyte_ui/src/state/live_work.rs` | 141 | `fn` | `working` | `pub(crate)` |  |
| `crates/rebyte_ui/src/state/live_work.rs` | 145 | `fn` | `stalled` | `pub(crate)` |  |
| `crates/rebyte_ui/src/state/live_work.rs` | 149 | `fn` | `stalled_count` | `pub(crate)` |  |
| `crates/rebyte_ui/src/state/live_work.rs` | 153 | `fn` | `agent_for` | `pub(crate)` |  |
| `crates/rebyte_ui/src/state/live_work.rs` | 161 | `fn` | `areas` | `pub(crate)` | Live areas in a stable order, for hue assignment. |
| `crates/rebyte_ui/src/state/live_work.rs` | 168 | `fn` | `working_count` | `pub(crate)` |  |
| `crates/rebyte_ui/src/state/live_work.rs` | 172 | `fn` | `is_live` | `pub(crate)` |  |
| `crates/rebyte_ui/src/state/live_work.rs` | 179 | `fn` | `update_stalled` | `pub(crate)` | Updates stall status for all agents purely in memory as `now` advances. |
| `crates/rebyte_ui/src/state/live_work.rs` | 197 | `fn` | `starts_with_hex_t` | `private` |  |
| `crates/rebyte_ui/src/state/live_work.rs` | 218 | `fn` | `matches_area_stem_name` | `private` |  |
| `crates/rebyte_ui/src/state/live_work.rs` | 238 | `fn` | `compile_matches` | `private` |  |
| `crates/rebyte_ui/src/state/live_work.rs` | 250 | `fn` | `build` | `pub(crate)` | Joins active units with live compiler and emulator entries into a sorted [`LiveWork`] projection. |
| `crates/rebyte_ui/src/state/model.rs` | 21 | `enum` | `Tab` | `pub(crate)` | Active middle-column inspector tab. |
| `crates/rebyte_ui/src/state/model.rs` | 30 | `enum` | `Hit` | `pub(crate)` | One search result in the left-column filter panel. |
| `crates/rebyte_ui/src/state/model.rs` | 47 | `struct` | `Data` | `pub(crate)` | Snapshot and aggregated area/cost projections computed off the UI thread. |
| `crates/rebyte_ui/src/state/model.rs` | 57 | `struct` | `LiveViewCache` | `pub(crate)` | Pre-computed maps and sorted index vectors rebuilt only when live work or snapshot |
| `crates/rebyte_ui/src/state/model.rs` | 71 | `fn` | `agents_in_lane` | `pub(crate)` | Returns indices into `state.live_work.agents` for working agents in `lane`. |
| `crates/rebyte_ui/src/state/model.rs` | 77 | `struct` | `State` | `pub(crate)` | Complete Iced application state for the native live reconstruction dashboard. |
| `crates/rebyte_ui/src/state/model.rs` | 125 | `fn` | `area_hue` | `pub(crate)` | Resolves the sticky theme color for `area` in the active light or dark mode. |
| `crates/rebyte_ui/src/state/model.rs` | 132 | `enum` | `Message` | `pub(crate)` | Iced update messages dispatched by subscriptions, background tasks, and user widgets. |
| `crates/rebyte_ui/src/state/model.rs` | 156 | `fn` | `boot` | `pub(crate)` | Initializes dashboard state for `repo` (optional worktree filter) and requests system theme. |
| `crates/rebyte_ui/src/state/refresh.rs` | 19 | `fn` | `compute_data` | `pub(crate)` | Builds the dashboard [`Data`] snapshot and recent-call feed on a background blocking thread. |
| `crates/rebyte_ui/src/state/refresh.rs` | 49 | `fn` | `spawn_refresh_data` | `pub(crate)` | Spawns [`compute_data`] off the UI thread with a monotonic generation tag. |
| `crates/rebyte_ui/src/state/refresh.rs` | 74 | `fn` | `apply_data_ready` | `pub(crate)` | Applies a completed background snapshot if its generation is current; returns `false` if stale. |
| `crates/rebyte_ui/src/state/refresh.rs` | 106 | `fn` | `refresh_live_work` | `pub(crate)` | Applies live daemon `StatusEvent` payloads purely in memory without touching disk. |
| `crates/rebyte_ui/src/state/refresh.rs` | 125 | `fn` | `rebuild_live_cache` | `pub(crate)` | Pre-computes all live maps and sorted index vectors so `view()` does zero sorting or map builds. |
| `crates/rebyte_ui/src/state/refresh.rs` | 182 | `fn` | `resort_open_tree_classes` | `pub(crate)` | Re-sorts all cached `tree_classes` entries with live classes first, then canonical stem order. |
| `crates/rebyte_ui/src/state/refresh.rs` | 189 | `fn` | `sort_classes_live_first` | `private` |  |
| `crates/rebyte_ui/src/state/refresh.rs` | 210 | `fn` | `sorted_band_areas` | `private` |  |
| `crates/rebyte_ui/src/state/refresh.rs` | 225 | `fn` | `refresh_tree` | `pub(crate)` |  |
| `crates/rebyte_ui/src/state/refresh.rs` | 244 | `fn` | `refresh_selection` | `pub(crate)` |  |
| `crates/rebyte_ui/src/state/refresh.rs` | 248 | `fn` | `load_classes` | `pub(crate)` |  |
| `crates/rebyte_ui/src/state/refresh.rs` | 257 | `fn` | `load_fns` | `pub(crate)` |  |
| `crates/rebyte_ui/src/state/refresh.rs` | 269 | `fn` | `refresh_headers` | `pub(crate)` | Updates cached header counts for `area` from `UnitIndex` with zero filesystem `stat` syscalls, |
| `crates/rebyte_ui/src/state/refresh.rs` | 295 | `fn` | `refresh_tries` | `pub(crate)` |  |
| `crates/rebyte_ui/src/state/refresh.rs` | 303 | `fn` | `group_try_stages` | `private` |  |
| `crates/rebyte_ui/src/state/refresh.rs` | 317 | `fn` | `refresh_size_band` | `pub(crate)` |  |
| `crates/rebyte_ui/src/state/refresh.rs` | 334 | `fn` | `refresh_size_band_fns` | `pub(crate)` |  |
| `crates/rebyte_ui/src/state/refresh.rs` | 348 | `fn` | `refresh_hits` | `pub(crate)` |  |
| `crates/rebyte_ui/src/state/subscription.rs` | 12 | `fn` | `subscription` | `pub(crate)` | Registers active subscriptions for daemon telemetry, theme changes, resize events, and 1s ticks. |
| `crates/rebyte_ui/src/state/subscription.rs` | 27 | `enum` | `SubEvent` | `private` |  |
| `crates/rebyte_ui/src/state/subscription.rs` | 32 | `enum` | `SubscribeState` | `private` |  |
| `crates/rebyte_ui/src/state/subscription.rs` | 40 | `fn` | `subscribe_stream` | `private` |  |
| `crates/rebyte_ui/src/state/subscription.rs` | 80 | `fn` | `sub_event_to_message` | `private` |  |
| `crates/rebyte_ui/src/state/update.rs` | 15 | `fn` | `update` | `pub(crate)` | Applies one dashboard [`Message`] to [`State`] and returns any follow-up async [`Task`]. |
| `crates/rebyte_ui/src/state/update.rs` | 137 | `fn` | `select_area` | `private` |  |
| `crates/rebyte_ui/src/state/update.rs` | 148 | `fn` | `reveal_class` | `private` |  |
| `crates/rebyte_ui/src/state/update.rs` | 161 | `fn` | `select_function` | `private` |  |
| `crates/rebyte_ui/src/theme/hues.rs` | 21 | `fn` | `hue_index` | `pub(crate)` | Stable FNV-1a hash slot for `area` in `0..HUES_LIGHT.len()`. |
| `crates/rebyte_ui/src/theme/hues.rs` | 33 | `struct` | `AreaHues` | `pub(crate)` | Per-dashboard sticky hue table so concurrent live areas never share a hue while slots remain. |
| `crates/rebyte_ui/src/theme/hues.rs` | 40 | `fn` | `assign` | `pub(crate)` | Gives every live area a slot: its existing sticky slot when free among live |
| `crates/rebyte_ui/src/theme/hues.rs` | 67 | `fn` | `slot_of` | `pub(crate)` | Returns the assigned sticky slot for `area`, falling back to its deterministic hash slot. |
| `crates/rebyte_ui/src/theme/hues.rs` | 75 | `fn` | `color` | `pub(crate)` | Resolves the palette color for `area` in light or dark mode. |
| `crates/rebyte_ui/src/theme/palette.rs` | 10 | `struct` | `OutcomeStyle` | `pub(crate)` | Visual color and status glyph paired for one call outcome word. |
| `crates/rebyte_ui/src/theme/palette.rs` | 17 | `struct` | `Pal` | `pub(crate)` | Active light or dark palette tokens used across dashboard views and styles. |
| `crates/rebyte_ui/src/theme/palette.rs` | 40 | `fn` | `rgb` | `pub(crate)` |  |
| `crates/rebyte_ui/src/theme/palette.rs` | 48 | `fn` | `rgba` | `private` |  |
| `crates/rebyte_ui/src/theme/palette.rs` | 96 | `fn` | `for_dark` | `pub(crate)` |  |
| `crates/rebyte_ui/src/theme/palette.rs` | 101 | `fn` | `state` | `pub(crate)` | Maps a typed function verdict state to its semantic palette color. |
| `crates/rebyte_ui/src/theme/palette.rs` | 113 | `fn` | `outcome_style` | `pub(crate)` | Maps a call outcome word once to its theme color and status glyph. |
| `crates/rebyte_ui/src/theme/palette.rs` | 143 | `fn` | `outcome` | `pub(crate)` | Maps a call outcome word to its theme color. |
| `crates/rebyte_ui/src/theme/palette.rs` | 147 | `fn` | `theme` | `pub(crate)` |  |
| `crates/rebyte_ui/src/theme/palette.rs` | 166 | `fn` | `with_alpha` | `pub(crate)` |  |
| `crates/rebyte_ui/src/theme/styles.rs` | 7 | `fn` | `radius` | `private` |  |
| `crates/rebyte_ui/src/theme/styles.rs` | 16 | `fn` | `window` | `pub(crate)` |  |
| `crates/rebyte_ui/src/theme/styles.rs` | 24 | `fn` | `side_panel` | `pub(crate)` |  |
| `crates/rebyte_ui/src/theme/styles.rs` | 36 | `fn` | `bar_strip` | `pub(crate)` |  |
| `crates/rebyte_ui/src/theme/styles.rs` | 43 | `fn` | `card` | `pub(crate)` |  |
| `crates/rebyte_ui/src/theme/styles.rs` | 65 | `fn` | `now_card` | `pub(crate)` | A card that is "now": tinted with the agent's area hue. |
| `crates/rebyte_ui/src/theme/styles.rs` | 77 | `fn` | `tint_card` | `pub(crate)` |  |
| `crates/rebyte_ui/src/theme/styles.rs` | 85 | `fn` | `card_head` | `pub(crate)` |  |
| `crates/rebyte_ui/src/theme/styles.rs` | 101 | `fn` | `fill` | `pub(crate)` |  |
| `crates/rebyte_ui/src/theme/styles.rs` | 109 | `fn` | `ring` | `pub(crate)` |  |
| `crates/rebyte_ui/src/theme/styles.rs` | 121 | `fn` | `hairline` | `pub(crate)` |  |
| `crates/rebyte_ui/src/theme/styles.rs` | 131 | `fn` | `row_button` | `pub(crate)` | A list row: transparent, hover tint, accent tint when selected. |
| `crates/rebyte_ui/src/theme/styles.rs` | 155 | `fn` | `segment` | `pub(crate)` | One segment of a macOS segmented control. |
| `crates/rebyte_ui/src/theme/styles.rs` | 184 | `fn` | `segment_track` | `pub(crate)` |  |
| `crates/rebyte_ui/src/theme/styles.rs` | 192 | `fn` | `link` | `pub(crate)` |  |
| `crates/rebyte_ui/src/theme/styles.rs` | 207 | `fn` | `search` | `pub(crate)` |  |
| `crates/rebyte_ui/src/theme/styles.rs` | 228 | `fn` | `scroll` | `pub(crate)` |  |
