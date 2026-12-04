# Symbols — `xtask`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `tools/xtask/src/code_map/mod.rs` | 16 | `fn` | `write_code_map` | `pub(crate)` | Scans workspace crates, validates `//!` and unrestricted `pub` `///` docs, and writes |
| `tools/xtask/src/code_map/mod.rs` | 60 | `fn` | `check_code_map` | `pub(crate)` | Validates `//!` and unrestricted `pub` `///` docs and verifies every generated |
| `tools/xtask/src/code_map/mod.rs` | 106 | `fn` | `report_validation_errors` | `private` |  |
| `tools/xtask/src/code_map/mod.rs` | 113 | `fn` | `compare_file` | `private` |  |
| `tools/xtask/src/code_map/mod.rs` | 135 | `fn` | `list_existing_symbol_mds` | `private` |  |
| `tools/xtask/src/code_map/render.rs` | 10 | `struct` | `RenderedFiles` | `pub(super)` | Deterministic markdown output for `code_map.md` and every `symbols/<group>.md` file. |
| `tools/xtask/src/code_map/render.rs` | 18 | `fn` | `render_all` | `pub(super)` | Renders `code_map.md` and all grouped symbol index files with LF line endings. |
| `tools/xtask/src/code_map/render.rs` | 47 | `fn` | `symbol_group_name` | `private` |  |
| `tools/xtask/src/code_map/render.rs` | 68 | `fn` | `render_code_map` | `private` |  |
| `tools/xtask/src/code_map/render.rs` | 117 | `fn` | `render_symbol_file` | `private` |  |
| `tools/xtask/src/code_map/render.rs` | 144 | `fn` | `module_sort_key` | `private` |  |
| `tools/xtask/src/code_map/render.rs` | 166 | `fn` | `escape_cell` | `private` |  |
| `tools/xtask/src/code_map/scan.rs` | 10 | `struct` | `CrateScan` | `pub(super)` | Scanned metadata for one workspace crate under `crates/` or `tools/`. |
| `tools/xtask/src/code_map/scan.rs` | 18 | `struct` | `ModuleInfo` | `pub(super)` | Scanned metadata for one non-test Rust source file. |
| `tools/xtask/src/code_map/scan.rs` | 26 | `struct` | `SymbolInfo` | `pub(super)` | One captured top-level or `impl`-level Rust declaration. |
| `tools/xtask/src/code_map/scan.rs` | 37 | `struct` | `ScanReport` | `pub(super)` | Complete scan result plus any missing-documentation validation errors. |
| `tools/xtask/src/code_map/scan.rs` | 43 | `struct` | `LexState` | `private` |  |
| `tools/xtask/src/code_map/scan.rs` | 49 | `struct` | `Patterns` | `private` |  |
| `tools/xtask/src/code_map/scan.rs` | 56 | `fn` | `scan_workspace` | `pub(super)` | Scans every crate directly under `crates/` and `tools/` and validates doc comments. |
| `tools/xtask/src/code_map/scan.rs` | 101 | `fn` | `discover_crates` | `private` |  |
| `tools/xtask/src/code_map/scan.rs` | 124 | `fn` | `collect_non_test_rs_files` | `private` |  |
| `tools/xtask/src/code_map/scan.rs` | 157 | `fn` | `is_test_path` | `private` |  |
| `tools/xtask/src/code_map/scan.rs` | 164 | `fn` | `extract_purpose_line` | `private` |  |
| `tools/xtask/src/code_map/scan.rs` | 190 | `fn` | `extract_symbols` | `private` |  |
| `tools/xtask/src/code_map/scan.rs` | 285 | `fn` | `has_cfg_test_attr` | `private` |  |
| `tools/xtask/src/code_map/scan.rs` | 296 | `fn` | `starts_non_impl_item` | `private` |  |
| `tools/xtask/src/code_map/scan.rs` | 314 | `fn` | `extract_doc_line` | `private` |  |
| `tools/xtask/src/code_map/scan.rs` | 363 | `fn` | `unescape_doc_string` | `private` |  |
| `tools/xtask/src/code_map/scan.rs` | 378 | `fn` | `count_brackets` | `private` |  |
| `tools/xtask/src/code_map/scan.rs` | 382 | `fn` | `count_brackets_in_stripped` | `private` |  |
| `tools/xtask/src/code_map/scan.rs` | 389 | `fn` | `match_raw_string_start` | `private` |  |
| `tools/xtask/src/code_map/scan.rs` | 408 | `fn` | `match_char_literal_end` | `private` |  |
| `tools/xtask/src/code_map/scan.rs` | 422 | `fn` | `strip_comments_and_literals` | `private` |  |
| `tools/xtask/src/commands/git_hook.rs` | 9 | `fn` | `install_hooks` | `pub(crate)` |  |
| `tools/xtask/src/commands/git_hook.rs` | 49 | `fn` | `hook_path` | `private` |  |
| `tools/xtask/src/commands/package_ui.rs` | 15 | `fn` | `copy_replace` | `private` | Copies `src` to a sibling temp file and renames it onto `dst`. |
| `tools/xtask/src/commands/package_ui.rs` | 31 | `fn` | `stage_release_binary` | `private` |  |
| `tools/xtask/src/commands/package_ui.rs` | 54 | `fn` | `package_ui` | `pub(crate)` |  |
| `tools/xtask/src/commands/process.rs` | 6 | `fn` | `run_cmd` | `pub(crate)` |  |
| `tools/xtask/src/commands/repo_paths.rs` | 12 | `fn` | `root` | `pub(crate)` | Resolves the repository root: the nearest ancestor of the current working directory |
| `tools/xtask/src/commands/repo_paths.rs` | 29 | `fn` | `find_root` | `pub(crate)` | Walks upward from `start` until an ancestor contains `.repository_root`. |
| `tools/xtask/src/commands/repo_paths.rs` | 47 | `fn` | `main_checkout` | `pub(crate)` | Resolves the main checkout for `root`: a linked worktree (whose `.git` is a file |
| `tools/xtask/src/commands/repo_paths.rs` | 71 | `fn` | `rebyte_dir_for` | `pub(crate)` |  |
| `tools/xtask/src/commands/repo_paths.rs` | 75 | `fn` | `bin_dir_for` | `pub(crate)` |  |
| `tools/xtask/src/commands/repo_paths.rs` | 80 | `fn` | `which` | `pub(crate)` |  |
| `tools/xtask/src/laws/cargo_manifest.rs` | 7 | `struct` | `CrateManifest` | `pub(crate)` |  |
| `tools/xtask/src/laws/cargo_manifest.rs` | 29 | `struct` | `DepSpec` | `pub(crate)` |  |
| `tools/xtask/src/laws/cargo_manifest.rs` | 34 | `struct` | `WorkspaceManifest` | `pub(crate)` |  |
| `tools/xtask/src/laws/cargo_manifest.rs` | 42 | `fn` | `strip_comment` | `private` | Strips TOML comments outside double/single quoted strings. |
| `tools/xtask/src/laws/cargo_manifest.rs` | 62 | `fn` | `unquote` | `private` |  |
| `tools/xtask/src/laws/cargo_manifest.rs` | 76 | `fn` | `split_kv` | `private` |  |
| `tools/xtask/src/laws/cargo_manifest.rs` | 98 | `fn` | `is_workspace_true` | `private` |  |
| `tools/xtask/src/laws/cargo_manifest.rs` | 110 | `fn` | `array_balance` | `private` | Counts unmatched `[` and `]` outside quotes to read multi-line arrays. |
| `tools/xtask/src/laws/cargo_manifest.rs` | 132 | `fn` | `parse_string_array` | `private` |  |
| `tools/xtask/src/laws/cargo_manifest.rs` | 166 | `fn` | `parse_workspace` | `pub(crate)` |  |
| `tools/xtask/src/laws/cargo_manifest.rs` | 225 | `fn` | `extract_inline_string` | `private` |  |
| `tools/xtask/src/laws/cargo_manifest.rs` | 240 | `fn` | `parse_crate` | `pub(crate)` |  |
| `tools/xtask/src/laws/central_env_config.rs` | 18 | `fn` | `is_test_source` | `private` |  |
| `tools/xtask/src/laws/central_env_config.rs` | 25 | `fn` | `has_cfg_test_attr` | `private` |  |
| `tools/xtask/src/laws/central_env_config.rs` | 34 | `fn` | `strip_line_comment` | `private` | Strips `//` line comments outside string literals (best-effort single-line strip). |
| `tools/xtask/src/laws/central_env_config.rs` | 65 | `fn` | `check_central_env_config` | `pub(crate)` | Checks every production `.rs` file under `crates/` and `tools/rebyte_report/` for scattered env reads. |
| `tools/xtask/src/laws/crate_anatomy.rs` | 9 | `fn` | `feature_allowed` | `private` |  |
| `tools/xtask/src/laws/crate_anatomy.rs` | 16 | `fn` | `check_crate_anatomy` | `pub(crate)` |  |
| `tools/xtask/src/laws/crate_discovery.rs` | 11 | `struct` | `DiscoveredCrate` | `pub(crate)` |  |
| `tools/xtask/src/laws/crate_discovery.rs` | 19 | `fn` | `walk_zone` | `private` |  |
| `tools/xtask/src/laws/crate_discovery.rs` | 72 | `fn` | `discover_crates` | `pub(crate)` |  |
| `tools/xtask/src/laws/crate_discovery.rs` | 117 | `fn` | `member_matches` | `pub(super)` |  |
| `tools/xtask/src/laws/crate_tiers.rs` | 12 | `fn` | `validate_boundary_metadata` | `private` |  |
| `tools/xtask/src/laws/crate_tiers.rs` | 84 | `fn` | `check_forbid_unsafe_in_crate` | `private` |  |
| `tools/xtask/src/laws/crate_tiers.rs` | 140 | `fn` | `check_crate_tiers` | `pub(crate)` |  |
| `tools/xtask/src/laws/dependency_firewalls.rs` | 35 | `fn` | `push_err` | `private` |  |
| `tools/xtask/src/laws/dependency_firewalls.rs` | 45 | `fn` | `flat_role_allows_internal` | `private` |  |
| `tools/xtask/src/laws/dependency_firewalls.rs` | 56 | `fn` | `transitive_workspace_deps` | `private` |  |
| `tools/xtask/src/laws/dependency_firewalls.rs` | 75 | `fn` | `check_crate_dependencies` | `pub(crate)` |  |
| `tools/xtask/src/laws/doc_links.rs` | 23 | `fn` | `heading_slug` | `private` | GitHub-compatible Markdown heading slugification. |
| `tools/xtask/src/laws/doc_links.rs` | 40 | `fn` | `collect_headings` | `private` |  |
| `tools/xtask/src/laws/doc_links.rs` | 65 | `fn` | `strip_inline_code` | `private` |  |
| `tools/xtask/src/laws/doc_links.rs` | 78 | `fn` | `check_doc_links` | `pub(crate)` |  |
| `tools/xtask/src/laws/file_length.rs` | 12 | `fn` | `is_test_source` | `private` |  |
| `tools/xtask/src/laws/file_length.rs` | 21 | `fn` | `check_file_length` | `pub(crate)` | Checks every `.rs` file under `crates/` and `tools/` against the production and test limits. |
| `tools/xtask/src/laws/folder_readme.rs` | 8 | `fn` | `sorted_child_dirs` | `private` |  |
| `tools/xtask/src/laws/folder_readme.rs` | 21 | `fn` | `is_tests_dir` | `private` |  |
| `tools/xtask/src/laws/folder_readme.rs` | 25 | `fn` | `has_non_test_child_dir` | `private` |  |
| `tools/xtask/src/laws/folder_readme.rs` | 34 | `fn` | `require_folder_readme` | `private` |  |
| `tools/xtask/src/laws/folder_readme.rs` | 62 | `fn` | `check_folder_readme` | `pub(crate)` | Checks that every crate root, every depth-1 `src/` subfolder with non-test subdirectories, |
| `tools/xtask/src/laws/history_residue.rs` | 10 | `fn` | `build_residue_regex` | `private` |  |
| `tools/xtask/src/laws/history_residue.rs` | 27 | `fn` | `is_frozen_doc` | `private` |  |
| `tools/xtask/src/laws/history_residue.rs` | 33 | `fn` | `check_history_residue` | `pub(crate)` |  |
| `tools/xtask/src/laws/mod.rs` | 28 | `fn` | `is_snake_case` | `pub(super)` | Returns `true` when `name` is a non-empty ASCII `snake_case` identifier. |
| `tools/xtask/src/laws/mod.rs` | 52 | `enum` | `Verdict` | `pub(crate)` |  |
| `tools/xtask/src/laws/mod.rs` | 59 | `fn` | `exit_code` | `pub(crate)` |  |
| `tools/xtask/src/laws/mod.rs` | 67 | `fn` | `label` | `pub(crate)` |  |
| `tools/xtask/src/laws/mod.rs` | 77 | `enum` | `Severity` | `pub(crate)` |  |
| `tools/xtask/src/laws/mod.rs` | 84 | `struct` | `Finding` | `pub(crate)` |  |
| `tools/xtask/src/laws/mod.rs` | 93 | `struct` | `LawOutcome` | `pub(crate)` |  |
| `tools/xtask/src/laws/mod.rs` | 101 | `struct` | `RunReport` | `pub(crate)` |  |
| `tools/xtask/src/laws/mod.rs` | 108 | `fn` | `run_law` | `pub(crate)` | Evaluates one named repository law, failing closed with [`Verdict::NotRun`] |
| `tools/xtask/src/laws/mod.rs` | 160 | `fn` | `run_all` | `pub(crate)` | Evaluates all repository laws (or the requested subset), returning the worst |
| `tools/xtask/src/laws/module_layout.rs` | 14 | `fn` | `check_branch_vs_leaf` | `private` |  |
| `tools/xtask/src/laws/module_layout.rs` | 75 | `fn` | `check_module_layout` | `pub(crate)` | Checks every workspace crate's `src/` tree against the `module-layout` law: |
| `tools/xtask/src/laws/no_duplicate_tooling.rs` | 9 | `fn` | `check_no_duplicate_tooling` | `pub(crate)` |  |
| `tools/xtask/src/laws/no_loose_state_files.rs` | 14 | `fn` | `build_loose_state_regex` | `private` |  |
| `tools/xtask/src/laws/no_loose_state_files.rs` | 28 | `fn` | `is_test_source` | `private` |  |
| `tools/xtask/src/laws/no_loose_state_files.rs` | 35 | `fn` | `has_cfg_test_attr` | `private` |  |
| `tools/xtask/src/laws/no_loose_state_files.rs` | 43 | `fn` | `strip_line_comment` | `private` |  |
| `tools/xtask/src/laws/no_loose_state_files.rs` | 73 | `fn` | `is_allowed_schema_drop` | `private` |  |
| `tools/xtask/src/laws/no_loose_state_files.rs` | 83 | `fn` | `check_no_loose_state_files` | `pub(crate)` | Checks every production `.rs` file under `crates/` and `tools/rebyte_report/` for retired |
| `tools/xtask/src/laws/no_tracked_data_files.rs` | 13 | `fn` | `check_no_tracked_data_files` | `pub(crate)` |  |
| `tools/xtask/src/laws/no_tracked_data_files.rs` | 53 | `fn` | `data_files` | `private` | Paths among `tracked` whose extension is a data format. |
| `tools/xtask/src/laws/test_file_reachability.rs` | 10 | `fn` | `contains_mod_decl` | `private` |  |
| `tools/xtask/src/laws/test_file_reachability.rs` | 21 | `fn` | `parent_has_mod_decl` | `private` |  |
| `tools/xtask/src/laws/test_file_reachability.rs` | 36 | `fn` | `is_inside_src_tests_dir` | `private` |  |
| `tools/xtask/src/laws/test_file_reachability.rs` | 44 | `fn` | `check_test_file_reachability` | `pub(crate)` |  |
| `tools/xtask/src/main.rs` | 14 | `fn` | `usage` | `private` |  |
| `tools/xtask/src/main.rs` | 31 | `fn` | `main` | `private` |  |
| `tools/xtask/src/main.rs` | 41 | `fn` | `run` | `private` |  |
| `tools/xtask/src/main.rs` | 63 | `fn` | `run_check` | `private` |  |
| `tools/xtask/src/main.rs` | 151 | `enum` | `Gate` | `private` |  |
| `tools/xtask/src/main.rs` | 159 | `fn` | `run_laws` | `private` |  |
| `tools/xtask/src/main.rs` | 187 | `fn` | `display_rel` | `private` |  |
