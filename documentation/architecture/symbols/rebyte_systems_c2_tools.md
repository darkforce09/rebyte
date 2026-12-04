# Symbols — `rebyte_systems_c2_tools`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/c2_tools/browse/mod.rs` | 14 | `fn` | `search` | `pub` | Symbols whose decorated or demangled name matches `pattern`, as report lines |
| `crates/rebyte/src/systems/c2_tools/browse/mod.rs` | 47 | `fn` | `disassemble` | `pub` | Disassembles `count` instructions of `site` (symbol or RVA) starting `offset` bytes in. |
| `crates/rebyte/src/systems/c2_tools/fpfast/mod.rs` | 27 | `fn` | `probe` | `pub` | The float-fold probe (six hooks; spec text as proven by the original trace session). |
| `crates/rebyte/src/systems/c2_tools/fpfast/mod.rs` | 62 | `struct` | `Attempt` | `pub` | One matched `-x CMP const`. |
| `crates/rebyte/src/systems/c2_tools/fpfast/mod.rs` | 89 | `struct` | `MultiUser` | `pub` | One `SimplifyMultiUserInstruction` on a negation. |
| `crates/rebyte/src/systems/c2_tools/fpfast/mod.rs` | 100 | `struct` | `FloatFolds` | `pub` | The decoded fold trace. |
| `crates/rebyte/src/systems/c2_tools/fpfast/mod.rs` | 111 | `fn` | `constant_text` | `pub` | A float constant's raw bits shown the way the original report did: as a double when that is |
| `crates/rebyte/src/systems/c2_tools/fpfast/mod.rs` | 135 | `fn` | `parse` | `pub` | Decodes the probe's events. |
| `crates/rebyte/src/systems/c2_tools/fpfast/mod.rs` | 198 | `fn` | `option_text` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/fpfast/mod.rs` | 203 | `fn` | `render` | `pub` | The report for `label`. |
| `crates/rebyte/src/systems/c2_tools/fpfast/repro.rs` | 110 | `fn` | `emitted_code` | `pub` | For each case, the compares, negations, unsigned branches and constant loads it compiled to, |
| `crates/rebyte/src/systems/c2_tools/fpfast/repro.rs` | 160 | `fn` | `repro_target` | `pub` | Writes the reproducer under `.rebyte/tmp/c2trace/` and returns it as a trace target |
| `crates/rebyte/src/systems/c2_tools/il/mod.rs` | 28 | `fn` | `probe` | `pub` | The final-IL probe. |
| `crates/rebyte/src/systems/c2_tools/il/mod.rs` | 38 | `struct` | `Tuple` | `pub` | One emitted tuple. |
| `crates/rebyte/src/systems/c2_tools/il/mod.rs` | 49 | `struct` | `FunctionIl` | `pub` | Emitted tuples of one function. |
| `crates/rebyte/src/systems/c2_tools/il/mod.rs` | 57 | `fn` | `parse` | `pub` | Decodes the probe's events, grouped by function. |
| `crates/rebyte/src/systems/c2_tools/il/mod.rs` | 80 | `fn` | `same_instruction` | `pub` | Whether the compiler's opcode name and the disassembled mnemonic name the same instruction |
| `crates/rebyte/src/systems/c2_tools/il/mod.rs` | 90 | `fn` | `render_function` | `pub` | The report for one function: each tuple with the instruction at its offset, then a count of |
| `crates/rebyte/src/systems/c2_tools/mod.rs` | 21 | `fn` | `report_probes` | `pub` | The probes of every report, for combined runs and the self-test. |
| `crates/rebyte/src/systems/c2_tools/regs/dds.rs` | 18 | `fn` | `probe` | `pub` | The duplicate-spill probe (seven hooks). |
| `crates/rebyte/src/systems/c2_tools/regs/dds.rs` | 65 | `struct` | `BitAssignment` | `pub` | One bit assignment (bit `None` when the mask overflowed). |
| `crates/rebyte/src/systems/c2_tools/regs/dds.rs` | 80 | `struct` | `DuplicateSpills` | `pub` | The decoded duplicate-spill pass. |
| `crates/rebyte/src/systems/c2_tools/regs/dds.rs` | 91 | `fn` | `name_of` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/regs/dds.rs` | 96 | `fn` | `parse` | `pub` | Decodes the probe's events. |
| `crates/rebyte/src/systems/c2_tools/regs/dds.rs` | 146 | `fn` | `render` | `pub` | The report. |
| `crates/rebyte/src/systems/c2_tools/regs/mod.rs` | 27 | `fn` | `probe` | `pub` | The allocator probe (eleven hooks; spec text as proven by the original trace session). |
| `crates/rebyte/src/systems/c2_tools/regs/mod.rs` | 83 | `struct` | `Region` | `pub` | One colored region of a candidate. |
| `crates/rebyte/src/systems/c2_tools/regs/mod.rs` | 98 | `struct` | `Recalc` | `pub` | One cost/benefit check of whether recalculating the definition beats a register. |
| `crates/rebyte/src/systems/c2_tools/regs/mod.rs` | 113 | `struct` | `Candidate` | `pub` | One `NColor` candidate (lifetime). |
| `crates/rebyte/src/systems/c2_tools/regs/mod.rs` | 160 | `struct` | `SpillEvent` | `pub` | One spill store or reload. |
| `crates/rebyte/src/systems/c2_tools/regs/mod.rs` | 171 | `struct` | `Allocation` | `pub` | The decoded allocator trace. |
| `crates/rebyte/src/systems/c2_tools/regs/mod.rs` | 179 | `fn` | `sym_label` | `pub` | `tN`, `kN` or `sN` for an unnamed symbol, else its name. |
| `crates/rebyte/src/systems/c2_tools/regs/mod.rs` | 196 | `fn` | `text` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/regs/mod.rs` | 200 | `fn` | `int` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/regs/mod.rs` | 205 | `fn` | `parse` | `pub` | Decodes the probe's events. |
| `crates/rebyte/src/systems/c2_tools/regs/render.rs` | 12 | `fn` | `candidate_line` | `pub` | One candidate line. |
| `crates/rebyte/src/systems/c2_tools/regs/render.rs` | 88 | `fn` | `list_text` | `pub` | Python-style list text (`['a', 'b']`), the form the spill and DDS lines use. |
| `crates/rebyte/src/systems/c2_tools/regs/render.rs` | 93 | `fn` | `is_constant` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/regs/render.rs` | 102 | `fn` | `spill_section` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/regs/render.rs` | 149 | `fn` | `render` | `pub` | The report. `all` lists every candidate; `grep` lists the candidate lines matching it |
| `crates/rebyte/src/systems/c2_tools/regs/subsume.rs` | 27 | `fn` | `probe` | `pub` | The subsumption probe. |
| `crates/rebyte/src/systems/c2_tools/regs/subsume.rs` | 51 | `enum` | `Outcome` | `pub` | What decided a considered pair. |
| `crates/rebyte/src/systems/c2_tools/regs/subsume.rs` | 65 | `fn` | `text` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/regs/subsume.rs` | 78 | `struct` | `Pair` | `pub` | One considered pair. |
| `crates/rebyte/src/systems/c2_tools/regs/subsume.rs` | 94 | `fn` | `name` | `private` | The lifetime's name, or `tN`/`kN`/`sN` like the allocator report, or its address. |
| `crates/rebyte/src/systems/c2_tools/regs/subsume.rs` | 118 | `fn` | `parse` | `pub` | Decodes the probe's events into considered pairs, in order. |
| `crates/rebyte/src/systems/c2_tools/regs/subsume.rs` | 182 | `fn` | `render` | `pub` | The report: every considered pair (or those matching `grep`), then merge counts per kept |
| `crates/rebyte/src/systems/c2_tools/sched/mod.rs` | 25 | `fn` | `probe` | `pub` | The scheduler probe. |
| `crates/rebyte/src/systems/c2_tools/sched/mod.rs` | 47 | `struct` | `Issue` | `pub` | One issued node. |
| `crates/rebyte/src/systems/c2_tools/sched/mod.rs` | 70 | `struct` | `Edge` | `pub` | One dependence edge, as order indexes. |
| `crates/rebyte/src/systems/c2_tools/sched/mod.rs` | 81 | `struct` | `Graph` | `pub` | One scheduled DAG (one block). |
| `crates/rebyte/src/systems/c2_tools/sched/mod.rs` | 89 | `fn` | `parse` | `pub` | Decodes the probe's events into graphs. |
| `crates/rebyte/src/systems/c2_tools/sched/mod.rs` | 145 | `struct` | `Instruction` | `pub` | An instruction of the traced function. |
| `crates/rebyte/src/systems/c2_tools/sched/mod.rs` | 155 | `fn` | `instructions` | `pub` | Disassembles the traced function's code. |
| `crates/rebyte/src/systems/c2_tools/sched/mod.rs` | 177 | `fn` | `align` | `pub` | Index of the instruction where the graph's issue order best matches the emitted mnemonics, |
| `crates/rebyte/src/systems/c2_tools/sched/mod.rs` | 201 | `fn` | `predecessors` | `private` | Predecessors of each node, as `(order, memory?)` sorted like the original report. |
| `crates/rebyte/src/systems/c2_tools/sched/mod.rs` | 215 | `fn` | `render_graph` | `pub` | The table rows of one graph (by order index), mapping issue positions to `code` from `start`. |
| `crates/rebyte/src/systems/c2_tools/sched/mod.rs` | 269 | `fn` | `render` | `pub` | The whole report: every graph with a header, or only graph `only` (rows alone). |
| `crates/rebyte/src/systems/c2_tools/setup/mod.rs` | 28 | `struct` | `Check` | `pub` | One setup step or doctor check. |
| `crates/rebyte/src/systems/c2_tools/setup/mod.rs` | 38 | `fn` | `pass` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/setup/mod.rs` | 46 | `fn` | `fail` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/setup/mod.rs` | 55 | `fn` | `line` | `pub` | `ok   name: detail` or `FAIL name: detail`. |
| `crates/rebyte/src/systems/c2_tools/setup/mod.rs` | 65 | `fn` | `real_identity` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/setup/mod.rs` | 82 | `fn` | `entry_point_check` | `pub` | Checks that every named layout entry point carries its `c2.pdb` public name and every unnamed |
| `crates/rebyte/src/systems/c2_tools/setup/mod.rs` | 116 | `fn` | `file_checks` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/setup/mod.rs` | 205 | `fn` | `setup` | `pub` | Installs whatever is missing, then runs the doctor checks and the self-test. |
| `crates/rebyte/src/systems/c2_tools/setup/mod.rs` | 243 | `fn` | `doctor_files` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/setup/mod.rs` | 250 | `fn` | `run_self_test` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/setup/mod.rs` | 258 | `fn` | `doctor` | `pub` | Runs every check (and the self-test unless `quick`) without changing anything. |
| `crates/rebyte/src/systems/c2_tools/setup/self_test.rs` | 19 | `struct` | `SelfTestReport` | `pub` | Result of a passing self-test. |
| `crates/rebyte/src/systems/c2_tools/setup/self_test.rs` | 34 | `fn` | `summary` | `pub` | One-line summary. |
| `crates/rebyte/src/systems/c2_tools/setup/self_test.rs` | 49 | `fn` | `smoke_probe` | `pub` | Hooks that exercise every relocation kind and value source the proxy supports: a function |
| `crates/rebyte/src/systems/c2_tools/setup/self_test.rs` | 73 | `fn` | `all_probes` | `pub` | Every report probe plus the smoke probe. |
| `crates/rebyte/src/systems/c2_tools/setup/self_test.rs` | 80 | `fn` | `self_test` | `pub` | Runs the self-test on `target` (default: [`DEFAULT_SELF_TEST_TARGET`]). |
| `crates/rebyte/src/systems/c2_tools/slots/frame.rs` | 11 | `fn` | `immediate_operand` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/slots/frame.rs` | 25 | `fn` | `frame_pointer_offset` | `pub` | `rbp - rsp` after the prologue of `code`, or `None` when the function sets no frame pointer. |
| `crates/rebyte/src/systems/c2_tools/slots/mod.rs` | 28 | `fn` | `probe` | `pub` | The frame-packer probe (nine hooks; spec text as proven by the original trace session). |
| `crates/rebyte/src/systems/c2_tools/slots/mod.rs` | 87 | `struct` | `Element` | `pub` | One stack element as `colorElemental` visited it. |
| `crates/rebyte/src/systems/c2_tools/slots/mod.rs` | 116 | `struct` | `Member` | `pub` | One member of a packed color. |
| `crates/rebyte/src/systems/c2_tools/slots/mod.rs` | 129 | `struct` | `Color` | `pub` | One packed color in final (sorted) order. |
| `crates/rebyte/src/systems/c2_tools/slots/mod.rs` | 144 | `struct` | `Reservation` | `pub` | One `allotemp` reservation. |
| `crates/rebyte/src/systems/c2_tools/slots/mod.rs` | 161 | `struct` | `FrameInfo` | `pub` | Frame values from `MdmCalculateFrameInfo`. |
| `crates/rebyte/src/systems/c2_tools/slots/mod.rs` | 180 | `struct` | `Packing` | `pub` | The decoded frame-packer trace. |
| `crates/rebyte/src/systems/c2_tools/slots/mod.rs` | 202 | `fn` | `sym_label` | `pub` | `tN`, `aN`, `pN` or `sN` for an unnamed symbol, else its name. |
| `crates/rebyte/src/systems/c2_tools/slots/mod.rs` | 220 | `fn` | `int` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/slots/mod.rs` | 224 | `fn` | `hex_or` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/slots/mod.rs` | 229 | `fn` | `parse` | `pub` | Decodes the probe's events. |
| `crates/rebyte/src/systems/c2_tools/slots/render.rs` | 11 | `fn` | `hex` | `private` | Hex with a leading `-` for negatives (never two's complement). |
| `crates/rebyte/src/systems/c2_tools/slots/render.rs` | 20 | `fn` | `signed_hex` | `private` | Sign, then zero-padded hex, `width` characters in all (`+0030`, `-00b0`). |
| `crates/rebyte/src/systems/c2_tools/slots/render.rs` | 29 | `fn` | `option_text` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/slots/render.rs` | 35 | `struct` | `RenderOptions` | `pub` | Options of the report. |
| `crates/rebyte/src/systems/c2_tools/slots/render.rs` | 43 | `fn` | `render` | `pub` | The report. `rbp_minus_rsp` (from the compiled prologue) places `[rbp±]` offsets. |
| `crates/rebyte/src/systems/c2_tools/target/mod.rs` | 17 | `struct` | `TargetArgs` | `pub` | Command-line description of a trace target. |
| `crates/rebyte/src/systems/c2_tools/target/mod.rs` | 32 | `struct` | `TraceTarget` | `pub` | A resolved trace target. |
| `crates/rebyte/src/systems/c2_tools/target/mod.rs` | 53 | `fn` | `parse_address` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/target/mod.rs` | 62 | `fn` | `unit_include_dirs` | `pub` | Include directories for a unit, as unit compiles use them: the area's include folder, the |
| `crates/rebyte/src/systems/c2_tools/target/mod.rs` | 81 | `fn` | `filter_from_symbol` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/target/mod.rs` | 93 | `fn` | `joined_flags` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/target/mod.rs` | 103 | `fn` | `resolve` | `pub` | Resolves `args` against the checkout at `root` (or the linked worktree it names). |
| `crates/rebyte/src/systems/c2_tools/trace/mod.rs` | 13 | `fn` | `format_g` | `pub` | C `%.<precision>g` formatting of `value`. |
| `crates/rebyte/src/systems/c2_tools/trace/mod.rs` | 47 | `fn` | `show_value` | `pub` | A value as the trace listing shows it (floats decoded beside their raw bits). |
| `crates/rebyte/src/systems/c2_tools/trace/mod.rs` | 59 | `fn` | `event_line` | `pub` | One listing line for `event`. |
| `crates/rebyte/src/systems/c2_tools/trace/mod.rs` | 91 | `fn` | `listing` | `pub` | The listing of a whole run: proxy notes as `# …`, a `# thread N` line when the thread |
| `crates/rebyte/src/systems/c2_tools/trace/mod.rs` | 111 | `fn` | `parse_hooks` | `pub` | Parses command-line hook texts (offsets must be `0x…`). |
| `crates/rebyte/src/systems/c2_tools/tracer/cache.rs` | 18 | `fn` | `source_hash` | `pub` | SHA-256 of the source and every header it includes, or `None` when the include set cannot be |
| `crates/rebyte/src/systems/c2_tools/tracer/cache.rs` | 32 | `fn` | `trace_key` | `pub` | Cache key of a traced (or, with an empty config, stock) compile. |
| `crates/rebyte/src/systems/c2_tools/tracer/cache.rs` | 47 | `fn` | `cached_trace` | `pub(super)` |  |
| `crates/rebyte/src/systems/c2_tools/tracer/cache.rs` | 53 | `fn` | `store_trace` | `pub(super)` |  |
| `crates/rebyte/src/systems/c2_tools/tracer/cache.rs` | 60 | `fn` | `work_dir` | `pub(super)` |  |
| `crates/rebyte/src/systems/c2_tools/tracer/cache.rs` | 66 | `struct` | `Captured` | `pub(super)` |  |
| `crates/rebyte/src/systems/c2_tools/tracer/cache.rs` | 74 | `fn` | `record` | `pub(super)` |  |
| `crates/rebyte/src/systems/c2_tools/tracer/cache.rs` | 105 | `fn` | `store_report` | `pub` | Stores a rendered report and its model in `cache.db` beside the trace it came from. |
| `crates/rebyte/src/systems/c2_tools/tracer/mod.rs` | 36 | `struct` | `Toolchain` | `pub` | The staged toolchain, ready to trace. |
| `crates/rebyte/src/systems/c2_tools/tracer/mod.rs` | 47 | `fn` | `open` | `pub` | Opens the staged toolchain, failing with a setup hint when it is missing or stale. |
| `crates/rebyte/src/systems/c2_tools/tracer/mod.rs` | 64 | `fn` | `plan` | `pub` | Resolves and safety-checks `requests` into hooks. |
| `crates/rebyte/src/systems/c2_tools/tracer/mod.rs` | 98 | `fn` | `symbol_rows` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/tracer/mod.rs` | 112 | `fn` | `index_symbols` | `pub` | Reads `c2.pdb` and stores its public symbols in `cache.db`, returning how many. |
| `crates/rebyte/src/systems/c2_tools/tracer/mod.rs` | 122 | `fn` | `load_symbols` | `pub` | The symbol index from `cache.db`, rebuilt from `c2.pdb` when the cache has none. |
| `crates/rebyte/src/systems/c2_tools/tracer/mod.rs` | 146 | `struct` | `Probe` | `pub` | A named set of hooks one report decodes. |
| `crates/rebyte/src/systems/c2_tools/tracer/mod.rs` | 156 | `fn` | `new` | `pub` | Builds a probe from `(rva, offset, specs)` entries, reading spec text like the proxy |
| `crates/rebyte/src/systems/c2_tools/tracer/mod.rs` | 179 | `struct` | `RunOptions` | `pub` | Options for a traced run. |
| `crates/rebyte/src/systems/c2_tools/tracer/mod.rs` | 187 | `fn` | `default` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/tracer/mod.rs` | 197 | `struct` | `TraceRun` | `pub` | One traced compile carrying several probes. |
| `crates/rebyte/src/systems/c2_tools/tracer/mod.rs` | 225 | `fn` | `probe_events` | `pub` | Events of probe `kind`, with hook ids and values as that probe defined them (probes that |
| `crates/rebyte/src/systems/c2_tools/tracer/mod.rs` | 234 | `fn` | `stock_object` | `pub` | Compiles `target` with the stock toolchain (cached like traces, under an empty config). |
| `crates/rebyte/src/systems/c2_tools/tracer/mod.rs` | 279 | `fn` | `run_probes` | `pub` | Runs one traced compile of `target` carrying every probe in `probes`. |
| `crates/rebyte/src/systems/c2_tools/tracer/mod.rs` | 377 | `fn` | `traced_function` | `pub` | Decorated name and code of the traced function inside a compiled object: by recipe address |
| `crates/rebyte/src/systems/c2_tools/tracer/mod.rs` | 404 | `fn` | `function_code` | `pub` | Code of the function named exactly `symbol` inside a compiled object. |
| `crates/rebyte/src/systems/c2_tools/tracer/sites.rs` | 10 | `struct` | `Slot` | `pub(super)` | Where one probe hook's values sit inside a merged site hook. |
| `crates/rebyte/src/systems/c2_tools/tracer/sites.rs` | 26 | `fn` | `merge_sites` | `pub(super)` | Merges hooks of all probes that share a site and refuses sites whose displaced bytes overlap. |
| `crates/rebyte/src/systems/c2_tools/tracer/sites.rs` | 86 | `fn` | `events_of` | `pub(super)` | Events of probe `probe`, with hook ids and values as that probe defined them. |
| `crates/rebyte/src/systems/c2_tools/why/compare.rs` | 12 | `struct` | `CodeFacts` | `pub` | Facts about one function. |
| `crates/rebyte/src/systems/c2_tools/why/compare.rs` | 30 | `fn` | `constant_key` | `pub` | Hex key of a constant the way MSVC names it: bytes from most to least significant. |
| `crates/rebyte/src/systems/c2_tools/why/compare.rs` | 35 | `fn` | `register_name` | `pub` | `xmm7`, `rbx`, … for a register, or `None` for registers the comparison ignores. |
| `crates/rebyte/src/systems/c2_tools/why/compare.rs` | 50 | `fn` | `plain_register` | `pub` | Plain register name of a compiler register name (`fxmm15s` → `xmm15`, `r14d` → `r14`). |
| `crates/rebyte/src/systems/c2_tools/why/compare.rs` | 84 | `trait` | `Resolver` | `pub` | Where a RIP-relative operand or call target points, as the caller resolves it. |
| `crates/rebyte/src/systems/c2_tools/why/compare.rs` | 91 | `fn` | `prologue_xmm_save` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/why/compare.rs` | 105 | `fn` | `facts` | `pub` | Facts of `code` (decoded at offset 0), resolving constants and calls with `resolver`. |
| `crates/rebyte/src/systems/c2_tools/why/compare.rs` | 167 | `fn` | `negations` | `pub` | Loads of the sign mask `__xmm@80000000…` (float negations). |
| `crates/rebyte/src/systems/c2_tools/why/diagnose.rs` | 14 | `enum` | `Basis` | `pub` | How a finding is known. |
| `crates/rebyte/src/systems/c2_tools/why/diagnose.rs` | 25 | `struct` | `Finding` | `pub` | One line of the diagnosis. |
| `crates/rebyte/src/systems/c2_tools/why/diagnose.rs` | 35 | `fn` | `signed_hex` | `private` | `+0x60` / `-0x60`. |
| `crates/rebyte/src/systems/c2_tools/why/diagnose.rs` | 43 | `fn` | `push` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/why/diagnose.rs` | 47 | `fn` | `constant_value` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/why/diagnose.rs` | 66 | `fn` | `constant_findings` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/why/diagnose.rs` | 158 | `fn` | `register_findings` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/why/diagnose.rs` | 234 | `fn` | `diagnose` | `pub` | Every finding for the evidence, most structural first. |
| `crates/rebyte/src/systems/c2_tools/why/diagnose.rs` | 342 | `fn` | `render` | `pub` | Text form, one tagged line per finding. |
| `crates/rebyte/src/systems/c2_tools/why/mod.rs` | 35 | `fn` | `probes` | `pub` | The probes `why` runs together. |
| `crates/rebyte/src/systems/c2_tools/why/mod.rs` | 47 | `struct` | `Evidence` | `pub` | Everything the diagnosis reads. |
| `crates/rebyte/src/systems/c2_tools/why/mod.rs` | 68 | `struct` | `GameResolver` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/why/mod.rs` | 74 | `fn` | `constant` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/why/mod.rs` | 89 | `fn` | `call_target` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/why/mod.rs` | 97 | `struct` | `ObjectResolver` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/why/mod.rs` | 102 | `fn` | `symbol_in` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/why/mod.rs` | 108 | `fn` | `constant` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/why/mod.rs` | 115 | `fn` | `call_target` | `private` |  |
| `crates/rebyte/src/systems/c2_tools/why/mod.rs` | 124 | `fn` | `our_function` | `private` | Our traced function's code and the symbol each relocation in it names (function-relative). |
| `crates/rebyte/src/systems/c2_tools/why/mod.rs` | 156 | `fn` | `evidence` | `pub` | Gathers the evidence for `run` (a trace carrying [`probes`]) against the game image. |
| `crates/rebyte/src/systems/c2_tools/why/mod.rs` | 185 | `fn` | `candidate_target` | `pub` | Trace target for a candidate compiled outside the unit file (an agent or retry trial): |
| `crates/rebyte/src/systems/c2_tools/why/mod.rs` | 206 | `fn` | `findings_for` | `pub` | Traces `target` with [`probes`] (cached when possible) and returns its findings. |
| `crates/rebyte/src/systems/c2_tools/why/mod.rs` | 224 | `fn` | `hint_text` | `pub` | Compact hint text for a model: traced (CONFIRMED) and deduced (INFERRED) findings with the |
| `crates/rebyte/src/systems/c2_tools/why/mod.rs` | 253 | `fn` | `is_near_miss` | `pub` | Whether a check result is a near miss worth a compiler-decision hint: no call or symbol |
