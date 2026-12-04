# Symbols — `rebyte_systems_function_diff`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/systems/function_diff/analysis.rs` | 13 | `struct` | `Side` | `pub` | The code and instructions of one side. |
| `crates/rebyte/src/systems/function_diff/analysis.rs` | 21 | `fn` | `new` | `pub` | A side from its code and decoded instructions; collects its calls. |
| `crates/rebyte/src/systems/function_diff/analysis.rs` | 27 | `fn` | `byte_range` | `pub` | Byte range covered by an instruction index range. |
| `crates/rebyte/src/systems/function_diff/analysis.rs` | 42 | `struct` | `Fuzzy` | `pub` | Weighted instruction matches of [`disasm::classified_diff_with_metrics`] and its |
| `crates/rebyte/src/systems/function_diff/analysis.rs` | 49 | `fn` | `pct` | `pub` | The match in percent (100 for an empty function). |
| `crates/rebyte/src/systems/function_diff/analysis.rs` | 59 | `fn` | `fuzzy` | `pub(super)` | Fuzzy instruction match of two code slices, through the checker's classified diff. |
| `crates/rebyte/src/systems/function_diff/analysis.rs` | 82 | `struct` | `RegionStats` | `pub` | Statistics of one region. |
| `crates/rebyte/src/systems/function_diff/analysis.rs` | 105 | `fn` | `orig_bytes` | `pub` | Bytes of the region on the game side. |
| `crates/rebyte/src/systems/function_diff/analysis.rs` | 110 | `fn` | `recomp_bytes` | `pub` | Bytes of the region on the compiled side. |
| `crates/rebyte/src/systems/function_diff/analysis.rs` | 117 | `struct` | `Analysis` | `pub` | Both sides, aligned and split into regions. |
| `crates/rebyte/src/systems/function_diff/analysis.rs` | 125 | `fn` | `in_range` | `private` |  |
| `crates/rebyte/src/systems/function_diff/analysis.rs` | 136 | `fn` | `new` | `pub` | Aligns the calls of both sides, plans regions by `spec` and measures each region. |
| `crates/rebyte/src/systems/function_diff/analysis.rs` | 160 | `fn` | `fuzzy` | `pub` | Fuzzy match over the whole function: the sum of the regions' weighted matches. |
| `crates/rebyte/src/systems/function_diff/analysis.rs` | 168 | `fn` | `first_mismatch` | `pub` | The first lockstep position whose instructions differ: (region, index in region). |
| `crates/rebyte/src/systems/function_diff/analysis.rs` | 192 | `fn` | `position_of` | `pub` | The lockstep position of the game-side instruction covering function offset `off`. |
| `crates/rebyte/src/systems/function_diff/analysis.rs` | 203 | `fn` | `window` | `pub` | Lockstep instruction pairs `[k - before, k + after)` of `region`. |
| `crates/rebyte/src/systems/function_diff/analysis.rs` | 225 | `fn` | `region_stats` | `private` |  |
| `crates/rebyte/src/systems/function_diff/calls.rs` | 10 | `struct` | `CallSite` | `pub` | One call instruction. |
| `crates/rebyte/src/systems/function_diff/calls.rs` | 18 | `fn` | `call_sites` | `pub(super)` | The calls of one side, in order. |
| `crates/rebyte/src/systems/function_diff/calls.rs` | 35 | `enum` | `PairKind` | `pub` | How an aligned pair of calls relates. |
| `crates/rebyte/src/systems/function_diff/calls.rs` | 45 | `fn` | `compatible` | `pub(super)` | Whether two call signatures can be the same call. |
| `crates/rebyte/src/systems/function_diff/calls.rs` | 57 | `struct` | `CallPair` | `pub` | A pair of calls, by index into each side's call list. |
| `crates/rebyte/src/systems/function_diff/calls.rs` | 65 | `struct` | `CallAlignment` | `pub` | The aligned call sequences. |
| `crates/rebyte/src/systems/function_diff/calls.rs` | 73 | `fn` | `matched` | `pub` | Calls that align exactly or softly. |
| `crates/rebyte/src/systems/function_diff/calls.rs` | 81 | `fn` | `soft` | `pub` | Pairs where one side names a symbol without a game address. |
| `crates/rebyte/src/systems/function_diff/calls.rs` | 89 | `fn` | `anchors` | `pub` | Pairs usable as region anchors (exact or soft), in order. |
| `crates/rebyte/src/systems/function_diff/calls.rs` | 95 | `fn` | `align` | `pub(super)` | Aligns the two call sequences. |
| `crates/rebyte/src/systems/function_diff/constants.rs` | 13 | `struct` | `ConstantDelta` | `pub` | One constant value whose reference count differs between the sides. |
| `crates/rebyte/src/systems/function_diff/constants.rs` | 24 | `fn` | `delta` | `pub` | Compiled-side count minus game-side count. |
| `crates/rebyte/src/systems/function_diff/constants.rs` | 30 | `fn` | `render_constant` | `pub(super)` | Renders the bytes of a constant by its width. |
| `crates/rebyte/src/systems/function_diff/constants.rs` | 47 | `fn` | `counts` | `private` |  |
| `crates/rebyte/src/systems/function_diff/constants.rs` | 57 | `fn` | `constant_deltas` | `pub(super)` | Constant values with different reference counts (or every value when `all`), largest |
| `crates/rebyte/src/systems/function_diff/constants.rs` | 82 | `fn` | `reference_count` | `pub(super)` | Total constant references of one side. |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 16 | `enum` | `CallSig` | `pub` | What a call instruction calls, independent of where the instruction sits. |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 29 | `fn` | `label` | `pub` | Short label for reports: `FUN_14…`, the symbol name, `[+0x18]`, or `reg`. |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 42 | `enum` | `StackBase` | `pub` | The base register of a stack memory operand. |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 49 | `struct` | `StackRef` | `pub` | A stack memory operand `[rbp ± disp]` or `[rsp ± disp]` without an index register. |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 58 | `enum` | `Reference` | `pub` | What a rip-relative or branch field refers to. |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 71 | `struct` | `Insn` | `pub` | One decoded instruction of a function. |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 87 | `fn` | `mnemonic` | `pub` | The instruction's mnemonic. |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 92 | `fn` | `flow` | `pub` | How the instruction transfers control. |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 97 | `fn` | `end` | `pub` | Offset just past the instruction. |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 103 | `fn` | `same_as` | `pub` | Whether two instructions are the same apart from where they and their targets sit: |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 115 | `fn` | `mnemonic_name` | `pub(super)` | Lowercase mnemonic name as disassemblers print it (`movss`, `jbe`, `call`). |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 120 | `fn` | `register_name` | `pub(super)` | Lowercase register name (`rbp`, `r13`, `xmm6`). |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 125 | `trait` | `References` | `pub(super)` | Resolves the reference fields of one side's instructions. |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 133 | `struct` | `OrigReferences` | `pub(super)` | The game's side: targets are absolute in the decoded instruction. |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 140 | `fn` | `image_read_only` | `private` | `size` bytes of read-only non-code data of the game at `address`. |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 149 | `fn` | `resolve` | `private` |  |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 163 | `fn` | `read_only` | `private` |  |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 169 | `struct` | `RecompReferences` | `pub(super)` | The compiled object's side: references come from the relocation at the field. |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 178 | `fn` | `new` | `pub(super)` | Collects the relocations inside function `symbol` of `section`. |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 211 | `fn` | `resolve` | `private` |  |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 231 | `fn` | `read_only` | `private` |  |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 236 | `fn` | `is_near_branch` | `private` |  |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 245 | `fn` | `has_xmm_operand` | `private` |  |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 250 | `fn` | `has_memory_operand` | `private` |  |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 254 | `fn` | `stack_ref` | `private` |  |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 270 | `fn` | `call_sig` | `private` |  |
| `crates/rebyte/src/systems/function_diff/decoded.rs` | 290 | `fn` | `decode` | `pub(super)` | Decodes `code` (decoded at `ip`: the game address for orig, `0` for the object) linearly. |
| `crates/rebyte/src/systems/function_diff/frame.rs` | 16 | `struct` | `XmmSave` | `pub` | One non-volatile XMM register saved in the prologue, and where. |
| `crates/rebyte/src/systems/function_diff/frame.rs` | 23 | `struct` | `Prologue` | `pub` | The prologue of a function. |
| `crates/rebyte/src/systems/function_diff/frame.rs` | 34 | `fn` | `render` | `pub` | One line: `push rbp rdi \| lea rbp,[rax-0xa18] \| sub rsp,0xaf8 \| xmm14 xmm6 …`. |
| `crates/rebyte/src/systems/function_diff/frame.rs` | 53 | `fn` | `memory_text` | `pub(super)` | `[base±disp]` text for a memory operand. |
| `crates/rebyte/src/systems/function_diff/frame.rs` | 63 | `fn` | `is_nonvolatile_xmm` | `private` |  |
| `crates/rebyte/src/systems/function_diff/frame.rs` | 68 | `fn` | `prologue` | `pub(super)` | Reads the prologue from the instructions before the first call. |
| `crates/rebyte/src/systems/function_diff/frame.rs` | 119 | `struct` | `StackSlots` | `pub(super)` | Distinct stack slots of one side. |
| `crates/rebyte/src/systems/function_diff/frame.rs` | 126 | `fn` | `stack_slots` | `pub(super)` |  |
| `crates/rebyte/src/systems/function_diff/kuna_view.rs` | 23 | `struct` | `KunaSegment` | `pub` | One Kuna segment: the code from one landmark call to the next. |
| `crates/rebyte/src/systems/function_diff/kuna_view.rs` | 38 | `struct` | `KunaReport` | `pub` | `rebyte diff kuna`. |
| `crates/rebyte/src/systems/function_diff/kuna_view.rs` | 47 | `fn` | `hex_sha256` | `private` |  |
| `crates/rebyte/src/systems/function_diff/kuna_view.rs` | 54 | `fn` | `write` | `private` |  |
| `crates/rebyte/src/systems/function_diff/kuna_view.rs` | 64 | `fn` | `recomp_pseudo_c` | `private` | Kuna pseudo-C of `FUN_<address>` in `obj_bytes`, cached under `.rebyte/cache/kuna_diff/` |
| `crates/rebyte/src/systems/function_diff/kuna_view.rs` | 95 | `fn` | `kuna_report` | `pub` | Decompiles both sides of `analysis` and diffs them per segment; the segment holding |
| `crates/rebyte/src/systems/function_diff/kuna_view.rs` | 120 | `fn` | `segment_report` | `pub(super)` | Segments both bodies at the regions' direct-call anchors and diffs each segment. |
| `crates/rebyte/src/systems/function_diff/kuna_view.rs` | 193 | `fn` | `kuna_text` | `pub` | Text rendering of a [`KunaReport`]: the segment table and any requested diff. |
| `crates/rebyte/src/systems/function_diff/mod.rs` | 32 | `fn` | `analyze_parts` | `pub` | Decodes both sides of function `symbol` in `section` of `coff` against the game's |
| `crates/rebyte/src/systems/function_diff/mod.rs` | 62 | `fn` | `analyze` | `pub` | [`analyze_parts`] for a loaded [`Target`]. |
| `crates/rebyte/src/systems/function_diff/regions.rs` | 19 | `enum` | `RegionSpec` | `pub` | How to choose region boundaries. |
| `crates/rebyte/src/systems/function_diff/regions.rs` | 32 | `struct` | `Region` | `pub` | One region: instruction index ranges on each side. |
| `crates/rebyte/src/systems/function_diff/regions.rs` | 39 | `fn` | `parse_region_count` | `pub` | Parses `--regions`: a count or `calls`. |
| `crates/rebyte/src/systems/function_diff/regions.rs` | 52 | `fn` | `parse_ranges` | `pub` | Parses `--ranges 0x0-0x9c,0x9c-0x4b9`: function-relative game offsets. |
| `crates/rebyte/src/systems/function_diff/regions.rs` | 80 | `fn` | `plan` | `pub(super)` | Regions for `spec`. Cuts sit on aligned calls; a region starts with its anchor call. |
| `crates/rebyte/src/systems/function_diff/regions.rs` | 136 | `fn` | `nearest_cuts` | `private` | For `count` regions: the anchor nearest each even byte boundary, strictly increasing. |
| `crates/rebyte/src/systems/function_diff/regions.rs` | 158 | `struct` | `OpcodeDelta` | `pub` | One mnemonic whose count differs between the sides. |
| `crates/rebyte/src/systems/function_diff/regions.rs` | 166 | `fn` | `delta` | `pub` | Compiled-side count minus game-side count. |
| `crates/rebyte/src/systems/function_diff/regions.rs` | 171 | `fn` | `counts` | `private` |  |
| `crates/rebyte/src/systems/function_diff/regions.rs` | 180 | `fn` | `opcode_deltas` | `pub(super)` | Mnemonics whose counts differ, largest change first. |
| `crates/rebyte/src/systems/function_diff/regions.rs` | 204 | `fn` | `render_deltas` | `pub(super)` | `ja:+1 jbe:-1` for the first `limit` deltas. |
| `crates/rebyte/src/systems/function_diff/render.rs` | 14 | `fn` | `signed` | `private` |  |
| `crates/rebyte/src/systems/function_diff/render.rs` | 18 | `fn` | `summary_text` | `private` |  |
| `crates/rebyte/src/systems/function_diff/render.rs` | 79 | `fn` | `region_row` | `private` |  |
| `crates/rebyte/src/systems/function_diff/render.rs` | 107 | `fn` | `regions_text` | `private` |  |
| `crates/rebyte/src/systems/function_diff/render.rs` | 122 | `fn` | `fn_text` | `pub` | Text of `rebyte diff fn`: summary, region table, and the window or region diff. |
| `crates/rebyte/src/systems/function_diff/render.rs` | 144 | `fn` | `clip` | `private` |  |
| `crates/rebyte/src/systems/function_diff/render.rs` | 153 | `fn` | `calls_text` | `private` |  |
| `crates/rebyte/src/systems/function_diff/render.rs` | 176 | `fn` | `frame_text` | `private` |  |
| `crates/rebyte/src/systems/function_diff/render.rs` | 201 | `fn` | `opcodes_text` | `private` |  |
| `crates/rebyte/src/systems/function_diff/render.rs` | 218 | `fn` | `constants_text` | `private` |  |
| `crates/rebyte/src/systems/function_diff/render.rs` | 241 | `fn` | `audit_text` | `pub` | Text of the whole audit: summary, calls, frame, opcodes, constants, regions. |
| `crates/rebyte/src/systems/function_diff/render.rs` | 256 | `fn` | `audit_part_text` | `pub` | One part of the audit (see [`AUDIT_PARTS`]): the summary plus that section. |
| `crates/rebyte/src/systems/function_diff/report.rs` | 16 | `struct` | `Pair` | `pub` | A value on each side. |
| `crates/rebyte/src/systems/function_diff/report.rs` | 23 | `struct` | `CallSummary` | `pub` | Call alignment counts. |
| `crates/rebyte/src/systems/function_diff/report.rs` | 33 | `struct` | `Summary` | `pub` | What both `fn` and `audit` report. |
| `crates/rebyte/src/systems/function_diff/report.rs` | 52 | `struct` | `WindowRow` | `pub` | One row of a side-by-side window. |
| `crates/rebyte/src/systems/function_diff/report.rs` | 60 | `struct` | `FnReport` | `pub` | `rebyte diff fn`. |
| `crates/rebyte/src/systems/function_diff/report.rs` | 71 | `struct` | `CallMismatch` | `pub` | One call that does not align. |
| `crates/rebyte/src/systems/function_diff/report.rs` | 82 | `struct` | `SlotReport` | `pub` | Distinct stack slot counts. |
| `crates/rebyte/src/systems/function_diff/report.rs` | 91 | `struct` | `AuditReport` | `pub` | `rebyte diff audit`. |
| `crates/rebyte/src/systems/function_diff/report.rs` | 103 | `struct` | `WindowRequest` | `pub` | Where the side-by-side window of `rebyte diff fn` sits. |
| `crates/rebyte/src/systems/function_diff/report.rs` | 112 | `fn` | `summary` | `pub(super)` |  |
| `crates/rebyte/src/systems/function_diff/report.rs` | 150 | `fn` | `instruction_text` | `pub(super)` | Reads one instruction as text (`mov rax, qword ptr [rcx + 0x170]`), branch targets as |
| `crates/rebyte/src/systems/function_diff/report.rs` | 180 | `fn` | `window_rows` | `pub(super)` | Lockstep rows of `region` around index `k` (4 before, `context` after). |
| `crates/rebyte/src/systems/function_diff/report.rs` | 198 | `fn` | `fn_report` | `pub` | The `fn` report: summary plus a window at the first mismatch, at an offset, or a region's classified diff. |
| `crates/rebyte/src/systems/function_diff/report.rs` | 246 | `fn` | `audit_report` | `pub` | The structural audit: call mismatches, stack slots, opcode and constant deltas. |
| `crates/rebyte/src/systems/function_diff/target.rs` | 21 | `struct` | `DiffSource` | `pub` | Where the compiled side comes from. |
| `crates/rebyte/src/systems/function_diff/target.rs` | 33 | `struct` | `CompileInfo` | `pub` | How the compiled side was obtained. |
| `crates/rebyte/src/systems/function_diff/target.rs` | 42 | `struct` | `Target` | `pub` | One function, both sides loaded. |
| `crates/rebyte/src/systems/function_diff/target.rs` | 59 | `fn` | `compare` | `pub` | The checker's byte comparison of the two sides. |
| `crates/rebyte/src/systems/function_diff/target.rs` | 71 | `fn` | `unit_row` | `private` |  |
| `crates/rebyte/src/systems/function_diff/target.rs` | 82 | `fn` | `include_dirs` | `private` | Include folders in the verifier's order (`unit_check::compile` `compile_unit_to_disk`): |
| `crates/rebyte/src/systems/function_diff/target.rs` | 101 | `fn` | `checkout_root` | `private` |  |
| `crates/rebyte/src/systems/function_diff/target.rs` | 118 | `fn` | `read` | `private` |  |
| `crates/rebyte/src/systems/function_diff/target.rs` | 125 | `fn` | `compile` | `private` |  |
| `crates/rebyte/src/systems/function_diff/target.rs` | 194 | `fn` | `load_target` | `pub` | Loads both sides of `src.address`. |
| `crates/rebyte/src/systems/function_diff/target.rs` | 266 | `fn` | `target_from_object` | `pub` | A target from an object already in memory (the agent's last compiled candidate). |
