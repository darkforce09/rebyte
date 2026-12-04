# Symbols — `rebyte_engines_emulator`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 18 | `struct` | `FastU64Hasher` | `pub` | Fast, deterministic non-cryptographic hasher tuned for `u64` addresses and page keys. |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 24 | `fn` | `mix` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 31 | `fn` | `finish` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 39 | `fn` | `write` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 52 | `fn` | `write_u32` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 57 | `fn` | `write_u64` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 62 | `fn` | `write_usize` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 81 | `struct` | `DirtyLine` | `pub` | One 64-byte aligned cache line of non-stack bytes written during a run. |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 93 | `fn` | `new` | `pub` | Creates an empty dirty line anchored at 64-byte aligned `base`. |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 103 | `fn` | `write_slice` | `pub` | Writes `bytes` at `offset..offset + bytes.len()` inside this 64-byte line. |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 123 | `struct` | `WriteMap` | `pub` | Compact canonical map of non-stack bytes written during a single emulation run. |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 130 | `fn` | `from_sorted_lines` | `pub` | Creates an empty [`WriteMap`] from an already-canonical sorted `Vec<DirtyLine>`. |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 135 | `fn` | `from_unsorted_lines` | `pub` | Creates a canonical [`WriteMap`] from unsorted non-empty [`DirtyLine`] entries. |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 143 | `fn` | `clear` | `pub` | Clears all recorded writes while preserving the backing line vector's allocation. |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 149 | `fn` | `is_empty` | `pub` | Returns `true` when zero non-stack bytes were written. |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 155 | `fn` | `len` | `pub` | Total number of distinct written byte addresses. |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 164 | `fn` | `estimated_bytes` | `pub` | Estimated heap footprint in bytes (for bounded cache accounting). |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 172 | `fn` | `lines` | `pub` | Backing sorted dirty lines slice. |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 178 | `fn` | `get` | `pub` | Looks up the written byte at `address`, if any. |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 196 | `fn` | `contains_key` | `pub` | Returns `true` if `address` was written. |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 201 | `fn` | `keys` | `pub` | Iterates every written byte address in ascending order. |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 217 | `fn` | `values` | `pub` | Iterates references to every written byte value in ascending address order. |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 232 | `fn` | `insert` | `pub` | Inserts a single byte at `address` (convenience helper for tests and rare edits). |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 237 | `fn` | `write_bytes` | `pub` | Records `bytes` written starting at `address`, splitting across 64-byte boundaries. |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 257 | `fn` | `from_raw_entries` | `pub(crate)` | Materializes a [`WriteMap`] from a linear slice of `(address, size, le_value)` raw writes, |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 301 | `fn` | `from_iter` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/fast_hash.rs` | 311 | `fn` | `serialize` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/memory_map.rs` | 84 | `fn` | `unserved` | `pub(in crate::engines::emulator)` | Whether the emulator names [`UNSERVED_PAGE`] for an access at `address`. |
| `crates/rebyte/src/engines/emulator/core/memory_map.rs` | 90 | `fn` | `in_hot_stack` | `pub(in crate::engines::emulator)` | Whether `address` lies inside the permanently mapped 20 KiB hot stack window. |
| `crates/rebyte/src/engines/emulator/core/memory_map.rs` | 97 | `fn` | `range_unserved` | `pub(in crate::engines::emulator)` | Whether `[address, address + size)` wraps the 64-bit address space or touches any |
| `crates/rebyte/src/engines/emulator/core/memory_map.rs` | 120 | `fn` | `fill_fixed_tls_slice` | `pub(in crate::engines::emulator)` | Fills `out` with synthetic Win64 TEB (`TEB_BASE`) or TLS pointer-table (`TLS_ARRAY_BASE`) |
| `crates/rebyte/src/engines/emulator/core/memory_map.rs` | 148 | `fn` | `is_overridable_mem` | `pub` | Returns whether `[address, address + size)` may safely carry a coverage-guided initial |
| `crates/rebyte/src/engines/emulator/core/overrides.rs` | 8 | `struct` | `IndirectHint` | `pub` | Indirect call-site hint passed symmetrically from `recomp`'s CodeView `S_CALLSITEINFO` |
| `crates/rebyte/src/engines/emulator/core/overrides.rs` | 19 | `struct` | `OutField` | `pub` | One field a stubbed call writes into an object on the caller's stack that it was handed by |
| `crates/rebyte/src/engines/emulator/core/overrides.rs` | 35 | `struct` | `CellWrite` | `pub` | One value a stubbed call writes into memory outside the stack, as a callee does that changes |
| `crates/rebyte/src/engines/emulator/core/overrides.rs` | 45 | `struct` | `CallOverride` | `pub` | Deterministic override for one stubbed outgoing call during coverage-guided runs. |
| `crates/rebyte/src/engines/emulator/core/overrides.rs` | 58 | `struct` | `ValueSourceBias` | `pub` | Optional [`Pool`] profile overrides for a coverage-guided run. |
| `crates/rebyte/src/engines/emulator/core/overrides.rs` | 67 | `fn` | `is_empty` | `pub` | Returns `true` when the bias sets no non-default profile overrides. |
| `crates/rebyte/src/engines/emulator/core/overrides.rs` | 78 | `struct` | `Overrides` | `pub` | Deterministic input overrides applied identically to both the game's function and our |
| `crates/rebyte/src/engines/emulator/core/overrides.rs` | 95 | `fn` | `is_empty` | `pub` | Returns `true` when the bias sets no non-default profile overrides. |
| `crates/rebyte/src/engines/emulator/core/overrides.rs` | 104 | `fn` | `depth` | `pub` | Search tree depth: total number of memory, call, callee, and bias overrides. |
| `crates/rebyte/src/engines/emulator/core/overrides.rs` | 115 | `fn` | `override_for_call` | `pub(in crate::engines::emulator)` | The override of the stand-in call number `number` to `target`: the one for that call, else |
| `crates/rebyte/src/engines/emulator/core/registers.rs` | 15 | `fn` | `note_home_write` | `pub(in crate::engines::emulator)` | Marks any Win64 caller home-space 8-byte slots `[ENTRY_RSP+8..ENTRY_RSP+0x28)` touched |
| `crates/rebyte/src/engines/emulator/core/registers.rs` | 38 | `fn` | `stack_stand_in_write_len` | `pub(in crate::engines::emulator)` | Safe byte length (in `0..=24`) for a stubbed call's synthetic write through a stack-pointing |
| `crates/rebyte/src/engines/emulator/core/registers.rs` | 67 | `fn` | `on_stack` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/core/registers.rs` | 74 | `fn` | `vaddr_to_paddr` | `pub(in crate::engines::emulator)` | Translates a guest virtual address to its Unicorn physical backing address under |
| `crates/rebyte/src/engines/emulator/core/registers.rs` | 90 | `fn` | `paddr_to_vaddr` | `pub(in crate::engines::emulator)` | Translates a Unicorn physical address reported by `MEM_WRITE`/`MEM_READ` hooks back to the |
| `crates/rebyte/src/engines/emulator/core/registers.rs` | 103 | `fn` | `read_vmem` | `pub(in crate::engines::emulator)` | Reads guest virtual memory across arbitrary page boundaries through `vaddr_to_paddr`. |
| `crates/rebyte/src/engines/emulator/core/registers.rs` | 123 | `fn` | `write_vmem` | `pub(in crate::engines::emulator)` | Writes guest virtual memory across arbitrary page boundaries through `vaddr_to_paddr`. |
| `crates/rebyte/src/engines/emulator/core/registers.rs` | 142 | `fn` | `read_reg` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/core/registers.rs` | 150 | `fn` | `read_xmm` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/core/registers.rs` | 160 | `fn` | `write_xmm` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/core/registers.rs` | 170 | `fn` | `mem_read_u64` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/core/run_cleanup.rs` | 13 | `fn` | `cleanup_run` | `pub(super)` | Restores all persistent memory mutated during the run, invalidates translations for any |
| `crates/rebyte/src/engines/emulator/core/run_one.rs` | 18 | `fn` | `run_inner` | `pub(super)` |  |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 15 | `struct` | `InlineVec` | `pub` | Small-buffer-optimized vector storing up to `N` elements inline with zero heap allocation |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 24 | `fn` | `default` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 32 | `fn` | `new` | `pub` | Creates an empty [`InlineVec`] with zero heap allocation. |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 42 | `fn` | `reserve` | `pub` | Reserves capacity when `additional > N`. |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 55 | `fn` | `push` | `pub` | Appends one element, spilling to the heap only once length exceeds `N`. |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 75 | `fn` | `as_slice` | `pub` | Returns a contiguous slice of all stored elements. |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 88 | `fn` | `deref` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 95 | `fn` | `eq` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 103 | `fn` | `serialize` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 120 | `struct` | `Call` | `pub` | One recorded call out of the function: its target, and either typed arguments (the callee's |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 151 | `enum` | `Status` | `pub` | How a run ended. |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 158 | `fn` | `fmt` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 170 | `struct` | `Run` | `pub` | One run of one version: its end, its calls, the bytes it wrote, the blocks it covered, and |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 182 | `struct` | `InputArg` | `pub` | One input argument passed to a function on entry (register or stack slot). |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 192 | `struct` | `WriteEvent` | `pub` | One non-stack write captured in execution order during a traced diagnostic run. |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 202 | `struct` | `ReadEvent` | `pub` | One non-stack read captured during a traced diagnostic run (first read of each address/size). |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 210 | `struct` | `CallReturn` | `pub` | The stubbed return value delivered to one outgoing call during a traced diagnostic run. |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 220 | `struct` | `ExecTraceStep` | `pub` | One executed instruction step captured strictly during a traced diagnostic run (`TRACED == true`). |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 251 | `struct` | `RegionCheckpoint` | `pub` | Compact region checkpoint sampled strictly during traced runs (`TRACED == true`). |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 270 | `struct` | `HangHotLoop` | `pub` | Hot backward-branch loop summary extracted on `Status::Hang` during traced runs. |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 285 | `struct` | `TracedRun` | `pub` | Output of [`Emulator::run_traced`]: the exact [`Run`] plus execution-order diagnostic details. |
| `crates/rebyte/src/engines/emulator/core/run_result.rs` | 305 | `struct` | `RunSpec` | `pub` | One run's inputs: which version, which seed, and what stand-in calls may assume. |
| `crates/rebyte/src/engines/emulator/core/run_setup.rs` | 51 | `struct` | `EntryFrame` | `pub(in crate::engines::emulator)` | Passive seeded Win64 entry state shared verbatim by `UnicornBackend` and `FastVM`. |
| `crates/rebyte/src/engines/emulator/core/run_setup.rs` | 61 | `fn` | `sync_values_and_overrides` | `pub(in crate::engines::emulator)` | Synchronizes `values` and coverage-guided `mem_overrides` / `call_overrides` / |
| `crates/rebyte/src/engines/emulator/core/run_setup.rs` | 121 | `fn` | `build_entry_frame` | `pub(in crate::engines::emulator)` | Builds the deterministic Win64 entry arguments (`RCX/RDX/R8/R9`, `XMM0..3`, and the 1 KiB |
| `crates/rebyte/src/engines/emulator/core/run_setup.rs` | 235 | `fn` | `setup_run` | `pub(super)` |  |
| `crates/rebyte/src/engines/emulator/core/run_state.rs` | 25 | `struct` | `RawWrite` | `pub(in crate::engines::emulator)` | Raw non-stack write event buffered linearly during execution and packed into a |
| `crates/rebyte/src/engines/emulator/core/run_state.rs` | 33 | `struct` | `UndoEntry` | `pub(in crate::engines::emulator)` | Index into [`UndoLog::bytes`] recording one mutated non-lazy memory span. |
| `crates/rebyte/src/engines/emulator/core/run_state.rs` | 42 | `struct` | `UndoLog` | `pub(in crate::engines::emulator)` | Append-only undo log of original bytes overwritten in persistent memory regions |
| `crates/rebyte/src/engines/emulator/core/run_state.rs` | 48 | `fn` | `push` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/core/run_state.rs` | 66 | `fn` | `is_empty` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/core/run_state.rs` | 70 | `fn` | `clear` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/core/run_state.rs` | 75 | `fn` | `iter_rev` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/core/run_state.rs` | 85 | `struct` | `TraceBuffer` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/core/run_state.rs` | 110 | `fn` | `with_step_limit` | `pub(in crate::engines::emulator)` | An empty buffer that records up to `step_limit` executed instructions. |
| `crates/rebyte/src/engines/emulator/core/run_state.rs` | 144 | `struct` | `RunState` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/core/run_state.rs` | 233 | `fn` | `new` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/core/stand_in_logic.rs` | 37 | `struct` | `StandInPointers` | `pub(in crate::engines::emulator)` | Inline-buffered list of `(pointer_va, stack_write_cap)` arguments collected from a stand-in call. |
| `crates/rebyte/src/engines/emulator/core/stand_in_logic.rs` | 49 | `fn` | `new` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/stand_in_logic.rs` | 60 | `fn` | `place` | `private` | Notes the pointer argument at `position` when it is one of the first four on the stack. |
| `crates/rebyte/src/engines/emulator/core/stand_in_logic.rs` | 69 | `fn` | `push` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/stand_in_logic.rs` | 78 | `fn` | `iter` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/stand_in_logic.rs` | 87 | `struct` | `StandInCallInputs` | `pub(in crate::engines::emulator)` | Passive snapshot of call-site metadata passed to [`build_stand_in_call`]. |
| `crates/rebyte/src/engines/emulator/core/stand_in_logic.rs` | 110 | `fn` | `passed_signature` | `pub(in crate::engines::emulator)` | The signature the called address is declared with, when it describes what this call passes. |
| `crates/rebyte/src/engines/emulator/core/stand_in_logic.rs` | 119 | `fn` | `build_stand_in_call` | `pub(in crate::engines::emulator)` | Decodes direct or indirect stand-in call arguments into a [`Call`] record and pointer list. |
| `crates/rebyte/src/engines/emulator/core/stand_in_logic.rs` | 268 | `struct` | `StandInMemWrite` | `pub(in crate::engines::emulator)` | One candidate 24-byte pointer-argument stand-in memory fill. |
| `crates/rebyte/src/engines/emulator/core/stand_in_logic.rs` | 276 | `struct` | `StandInEffects` | `pub(in crate::engines::emulator)` | Complete register and memory side effects synthesized for one returning stand-in call. |
| `crates/rebyte/src/engines/emulator/core/stand_in_logic.rs` | 293 | `fn` | `mem_writes` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/core/stand_in_logic.rs` | 306 | `fn` | `compute_stand_in_effects` | `pub(in crate::engines::emulator)` | Computes deterministic return values, volatile register poisons, pointer-argument out-writes, |
| `crates/rebyte/src/engines/emulator/core/vm.rs` | 26 | `struct` | `UnicornBackend` | `pub(in crate::engines::emulator)` | Lazily initialized Unicorn 2.1.5 fallback engine using `UC_TLB_VIRTUAL` physical pools. |
| `crates/rebyte/src/engines/emulator/core/vm.rs` | 33 | `fn` | `new` | `pub(super)` |  |
| `crates/rebyte/src/engines/emulator/core/vm.rs` | 110 | `fn` | `sync_linked` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/vm.rs` | 141 | `struct` | `Emulator` | `pub` | Hybrid x86-64 emulator: executes natively on pure-Rust [`FastVm`] (~40 KiB, zero syscalls) |
| `crates/rebyte/src/engines/emulator/core/vm.rs` | 157 | `fn` | `floats_equal` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/core/vm.rs` | 166 | `fn` | `new` | `pub` | Creates a lightweight hybrid emulator (`~40 KiB` baseline; Unicorn is allocated lazily). |
| `crates/rebyte/src/engines/emulator/core/vm.rs` | 196 | `fn` | `with_cached` | `pub` | Runs `f` with a thread-local [`Emulator`] bound to `orig` and `linked`. |
| `crates/rebyte/src/engines/emulator/core/vm.rs` | 220 | `fn` | `set_block_limit` | `pub` | Overrides the per-run basic-block limit before a run counts as a hang. |
| `crates/rebyte/src/engines/emulator/core/vm.rs` | 229 | `fn` | `last_used_unicorn` | `pub` | Returns `true` if the most recent [`Self::run`] executed on the Unicorn fallback backend. |
| `crates/rebyte/src/engines/emulator/core/vm.rs` | 233 | `fn` | `run_on_unicorn` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/vm.rs` | 258 | `fn` | `dispatch` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/vm.rs` | 288 | `fn` | `run` | `pub` | One run of one version: same memory, same arguments, same seed as its twin. |
| `crates/rebyte/src/engines/emulator/core/vm.rs` | 294 | `fn` | `run_traced` | `pub` | Re-runs one seed with diagnostic tracing (input arguments, ordered writes, |
| `crates/rebyte/src/engines/emulator/core/vm.rs` | 311 | `fn` | `run_traced_steps` | `pub` | [`Self::run_traced`] with room for `step_limit` executed instructions in the trace, for |
| `crates/rebyte/src/engines/emulator/core/vm.rs` | 386 | `fn` | `covered_spans_equal` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/vm.rs` | 430 | `fn` | `fault_offset_in_spec` | `private` |  |
| `crates/rebyte/src/engines/emulator/core/vm.rs` | 436 | `fn` | `assert_backend_parity` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/decode/decode_sse.rs` | 7 | `fn` | `map_sse_op` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/decode/decoder.rs` | 13 | `fn` | `compile_ranges` | `pub(in crate::engines::emulator::fast_vm)` | Decodes one or more `(base_va, bytes)` code slices once into a [`CompiledProgram`]. |
| `crates/rebyte/src/engines/emulator/fast_vm/decode/decoder.rs` | 85 | `fn` | `translate_insn` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/decode/decoder.rs` | 105 | `fn` | `map_op` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/decode/decoder.rs` | 272 | `fn` | `map_operands` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/decode/decoder.rs` | 360 | `fn` | `decode_operand` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/decode/decoder.rs` | 415 | `fn` | `decode_register` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/decode/decoder.rs` | 443 | `fn` | `gpr_index` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/decode/ir.rs` | 15 | `struct` | `MemAddr` | `pub(in crate::engines::emulator::fast_vm)` | Pre-parsed x86-64 effective address `[base + index * scale + disp]`. |
| `crates/rebyte/src/engines/emulator/fast_vm/decode/ir.rs` | 32 | `enum` | `Operand` | `pub(in crate::engines::emulator::fast_vm)` | Decoded operand (fits in 16 bytes, `Copy`). |
| `crates/rebyte/src/engines/emulator/fast_vm/decode/ir.rs` | 53 | `enum` | `CondCode` | `pub(in crate::engines::emulator::fast_vm)` | x86-64 condition code for `Jcc`, `CMOVcc`, and `SETcc`. |
| `crates/rebyte/src/engines/emulator/fast_vm/decode/ir.rs` | 74 | `enum` | `Op` | `pub(in crate::engines::emulator::fast_vm)` | Operation kind for one pre-decoded x86-64 instruction. |
| `crates/rebyte/src/engines/emulator/fast_vm/decode/ir.rs` | 322 | `enum` | `OpGroup` | `pub(in crate::engines::emulator::fast_vm)` | Execution dispatch group precomputed once per instruction at decode time. |
| `crates/rebyte/src/engines/emulator/fast_vm/decode/ir.rs` | 332 | `struct` | `FastInsn` | `pub(in crate::engines::emulator::fast_vm)` | One pre-decoded x86-64 instruction inside a [`CompiledCode`]. |
| `crates/rebyte/src/engines/emulator/fast_vm/decode/ir.rs` | 357 | `enum` | `CompiledProgram` | `pub(in crate::engines::emulator)` | Result of pre-decoding one function's code range(s) for `FastVM`. |
| `crates/rebyte/src/engines/emulator/fast_vm/decode/ir.rs` | 366 | `struct` | `CompiledCode` | `pub(in crate::engines::emulator)` | Pre-decoded straight-line instruction array with O(1) VA lookup for indirect jumps and returns. |
| `crates/rebyte/src/engines/emulator/fast_vm/decode/ir.rs` | 373 | `fn` | `index_of` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_bit.rs` | 11 | `fn` | `exec_int_ext` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_bit.rs` | 130 | `fn` | `exec_bt` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_bit.rs` | 189 | `fn` | `exec_stos` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_bit.rs` | 219 | `fn` | `exec_movs` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_int.rs` | 12 | `enum` | `ExecError` | `pub(in crate::engines::emulator::fast_vm)` | Non-control-flow instruction stop reason. |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_int.rs` | 20 | `fn` | `from` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_int.rs` | 26 | `fn` | `read_int_op` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_int.rs` | 47 | `fn` | `write_int_op` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_int.rs` | 72 | `fn` | `op_width` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_int.rs` | 80 | `fn` | `push_u64` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_int.rs` | 94 | `fn` | `pop_u64` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_int.rs` | 106 | `fn` | `exec_int_core` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_int.rs` | 260 | `fn` | `exec_alu2` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_int.rs` | 322 | `fn` | `exec_alu1` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_mul_div.rs` | 11 | `fn` | `exec_shift_rot` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_mul_div.rs` | 82 | `fn` | `exec_double_shift` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_mul_div.rs` | 118 | `fn` | `exec_mul` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_mul_div.rs` | 205 | `fn` | `exec_div` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse.rs` | 13 | `fn` | `read_xmm128` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse.rs` | 33 | `fn` | `read_f32_op` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse.rs` | 51 | `fn` | `read_f64_op` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse.rs` | 69 | `fn` | `set_low_f32` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse.rs` | 74 | `fn` | `set_low_f64` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse.rs` | 79 | `fn` | `lanes_f32` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse.rs` | 89 | `fn` | `pack_f32` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse.rs` | 97 | `fn` | `lanes_f64` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse.rs` | 102 | `fn` | `pack_f64` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse.rs` | 107 | `fn` | `dst_xmm` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse.rs` | 115 | `fn` | `exec_sse_fp` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_cvt.rs` | 17 | `fn` | `pick_nan_f32` | `private` | Exact Unicorn 2.1.5 / QEMU softfloat `pick_nan` for `f32`: QNaN beats SNaN; within the same |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_cvt.rs` | 35 | `fn` | `pick_nan_f64` | `private` | Exact Unicorn 2.1.5 / QEMU softfloat `pick_nan` for `f64`. |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_cvt.rs` | 52 | `fn` | `f32_x86_binop` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_cvt.rs` | 73 | `fn` | `f32_x86_sqrt` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_cvt.rs` | 84 | `fn` | `f64_x86_binop` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_cvt.rs` | 105 | `fn` | `f64_x86_sqrt` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_cvt.rs` | 116 | `fn` | `cvt_f32_to_f64` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_cvt.rs` | 130 | `fn` | `cvt_f64_to_f32` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_cvt.rs` | 142 | `fn` | `round_f32_mode` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_cvt.rs` | 152 | `fn` | `round_f64_mode` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_cvt.rs` | 162 | `fn` | `cmp_f32_pred` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_cvt.rs` | 177 | `fn` | `cmp_f64_pred` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_cvt.rs` | 192 | `fn` | `f64_to_i32_x86` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_cvt.rs` | 201 | `fn` | `f64_to_i64_x86` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_cvt.rs` | 210 | `fn` | `exec_sse_cmp_cvt` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_int.rs` | 12 | `fn` | `map_u8` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_int.rs` | 19 | `fn` | `map_u16` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_int.rs` | 29 | `fn` | `map_u32` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_int.rs` | 39 | `fn` | `map_u64` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_int.rs` | 44 | `fn` | `read_shift_count` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/exec_sse_int.rs` | 59 | `fn` | `exec_sse_int` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 21 | `enum` | `LazyOp` | `pub(in crate::engines::emulator::fast_vm)` | Deferred arithmetic flag computation state. |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 38 | `struct` | `LazyFlags` | `pub(in crate::engines::emulator::fast_vm)` | Lazy arithmetic flags (`CF/PF/AF/ZF/SF/OF`) plus direct direction flag (`DF`). |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 51 | `fn` | `default` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 66 | `fn` | `width_mask` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 76 | `fn` | `sign_bit` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 86 | `fn` | `sign_extend` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 96 | `fn` | `parity_even` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 102 | `fn` | `reset` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 109 | `fn` | `set_add` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 124 | `fn` | `set_adc` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 141 | `fn` | `set_sub` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 156 | `fn` | `set_sbb` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 173 | `fn` | `set_inc` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 183 | `fn` | `set_dec` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 193 | `fn` | `set_neg` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 201 | `fn` | `set_logic` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 208 | `fn` | `set_shift` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 224 | `fn` | `set_materialized` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 230 | `fn` | `set_cf_only` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 241 | `fn` | `set_cf_of_only` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 253 | `fn` | `set_zf_only` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 264 | `fn` | `set_szp_cf_of` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 292 | `fn` | `zf` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 300 | `fn` | `sf` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 308 | `fn` | `pf` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 316 | `fn` | `cf` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 353 | `fn` | `of` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 374 | `fn` | `af` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 387 | `fn` | `materialize_arith` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 414 | `fn` | `materialize_rflags` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 419 | `fn` | `load_rflags` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/exec/flags.rs` | 425 | `fn` | `eval_cc` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/mod.rs` | 19 | `enum` | `BackendMode` | `pub(in crate::engines::emulator)` | Selected emulation backend mode from `REBYTE_EMU_BACKEND` (`auto` by default). |
| `crates/rebyte/src/engines/emulator/fast_vm/mod.rs` | 32 | `fn` | `active` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/mod.rs` | 52 | `fn` | `compile_orig_cached` | `pub(in crate::engines::emulator::fast_vm)` | Returns a cached pre-decoded [`CompiledProgram`] for an `OrigImage` function slice `[low, high)`. |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/checkpoints.rs` | 24 | `fn` | `fnv_mix_u64` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/checkpoints.rs` | 37 | `fn` | `note_traced_write` | `pub(in crate::engines::emulator::fast_vm)` | Folds one non-stack write `(addr, size, value)` into the traced run's rolling write digest. |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/checkpoints.rs` | 51 | `fn` | `hash_regs_rsp_writes` | `pub(in crate::engines::emulator::fast_vm)` | Computes a deterministic hash of architectural GPRs + rolling non-stack write digest. |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/checkpoints.rs` | 65 | `fn` | `record_checkpoint` | `pub(in crate::engines::emulator::fast_vm)` | Records one [`RegionCheckpoint`] into `buf.checkpoints` while preserving early milestones |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/checkpoints.rs` | 93 | `fn` | `track_loop_reg` | `pub(in crate::engines::emulator::fast_vm)` | Extracts a candidate loop induction / exit-test GPR index (`0..=15`) and its concrete value |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/checkpoints.rs` | 125 | `fn` | `record_back_edge` | `pub(in crate::engines::emulator::fast_vm)` | Records one backward branch (`target_va <= latch_va`) in the back-edge hit histogram and |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/checkpoints.rs` | 155 | `fn` | `record_hang` | `pub(in crate::engines::emulator::fast_vm)` | Records the final checkpoint and extracts top-3 hot loops when a traced run hangs. |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/checkpoints.rs` | 170 | `fn` | `finalize_hang_loops` | `pub(in crate::engines::emulator::fast_vm)` | Extracts up to 3 hottest backward-branch loops on `Status::Hang` (sorted deterministically |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/cpu.rs` | 25 | `struct` | `CpuState` | `pub(in crate::engines::emulator::fast_vm)` | Complete architectural x86-64 CPU register state (~450 bytes, L1-cache resident). |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/cpu.rs` | 34 | `fn` | `default` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/cpu.rs` | 48 | `fn` | `reset` | `pub(in crate::engines::emulator::fast_vm)` | Resets all GPRs, XMMs, MXCSR, and RFLAGS to the exact clean Win64 entry state. |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/cpu.rs` | 60 | `fn` | `read_gpr` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/cpu.rs` | 74 | `fn` | `write_gpr` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/cpu.rs` | 95 | `fn` | `read_xmm_low64` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/cpu.rs` | 100 | `fn` | `write_xmm_low64_zero_hi` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/cpu.rs` | 109 | `fn` | `compute_addr` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/dataflow.rs` | 18 | `enum` | `SliceTarget` | `pub` | Target value or memory cell from which to compute a backward causal dataflow slice. |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/dataflow.rs` | 31 | `fn` | `eval_mem_addr` | `pub(in crate::engines::emulator::fast_vm)` | Computes the effective virtual address of `mem` against the current `cpu` state. |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/dataflow.rs` | 58 | `fn` | `reg_bit` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/dataflow.rs` | 70 | `fn` | `op_read_regs` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/dataflow.rs` | 88 | `fn` | `op_write_regs` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/dataflow.rs` | 96 | `fn` | `read_op_concrete` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/dataflow.rs` | 120 | `fn` | `is_pure_overwrite` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/dataflow.rs` | 161 | `fn` | `is_compare_op` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/dataflow.rs` | 177 | `fn` | `sets_flags` | `private` | Whether `op` leaves the condition flags a later conditional jump reads other than it found |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/dataflow.rs` | 224 | `fn` | `record_trace_step` | `pub(in crate::engines::emulator::fast_vm)` | Records one executed instruction into `trace.exec_steps` during a traced diagnostic run. |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/dataflow.rs` | 371 | `fn` | `backward_slice_steps` | `pub` | Computes a bounded backward causal dataflow slice (in chronological execution order) from |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/dataflow.rs` | 430 | `fn` | `collect_backward` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/limits.rs` | 6 | `fn` | `set_block_limit` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/limits.rs` | 11 | `fn` | `set_trace_step_limit` | `pub(in crate::engines::emulator)` | Sets how many executed instructions the traced runs from now on record. |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 23 | `enum` | `MemError` | `pub(in crate::engines::emulator::fast_vm)` | Memory access failure or Unicorn fallback trigger returned by [`FastMemory`]. |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 30 | `fn` | `fault_label` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 40 | `struct` | `FastMemory` | `pub(in crate::engines::emulator::fast_vm)` | Reusable pure-Rust memory engine (~40 KiB baseline footprint, zero `mmap`/`munmap`). |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 66 | `fn` | `new` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 97 | `fn` | `orig` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 101 | `fn` | `reload_linked` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 107 | `fn` | `read_scratch_slice` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 125 | `fn` | `reset_run` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 165 | `fn` | `take_write_map` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 175 | `fn` | `init_entry_stack` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 185 | `fn` | `read_hot_stack` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 191 | `fn` | `write_hot_stack` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 203 | `fn` | `mark_hot_dirty` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 219 | `fn` | `extra_stack_slot` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 233 | `fn` | `has_lazy_page` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 239 | `fn` | `touch_lazy_page` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 257 | `fn` | `touch_external_fetch` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 282 | `fn` | `find_dirty_line` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 295 | `fn` | `write_dirty_slice` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 335 | `fn` | `read` | `pub(in crate::engines::emulator::fast_vm)` | Reads `out.len()` bytes starting at guest virtual `raw_addr` (monomorphized for `TRACED`). |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 378 | `fn` | `write` | `pub(in crate::engines::emulator::fast_vm)` | Writes `bytes` starting at guest virtual `raw_addr` (monomorphized for `TRACED`). |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory.rs` | 410 | `fn` | `read_u64_lossy` | `pub(in crate::engines::emulator::fast_vm)` | Host-side non-faulting 8-byte read used by stand-in calls (matches Unicorn's `mem_read_u64`: |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory_slow.rs` | 15 | `fn` | `read_lazy_clean` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory_slow.rs` | 38 | `fn` | `overlay_line_slice` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory_slow.rs` | 57 | `fn` | `overlay_dirty` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory_slow.rs` | 83 | `fn` | `read_slow` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory_slow.rs` | 140 | `fn` | `write_slow` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory_slow.rs` | 196 | `fn` | `record_non_stack_write` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/memory_slow.rs` | 231 | `fn` | `stand_in_write` | `pub(in crate::engines::emulator::fast_vm)` | Stand-in call write helper: mutates stack or arena memory without recording into `WriteMap`. |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/run.rs` | 30 | `enum` | `FastOutcome` | `pub(in crate::engines::emulator)` | Outcome of attempting one seeded run on [`FastVm`]. |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/run.rs` | 37 | `enum` | `StepNext` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/run.rs` | 45 | `struct` | `FastVm` | `pub(in crate::engines::emulator)` | Reusable pure-Rust x86-64 virtual machine (~40 KiB baseline footprint, zero syscalls). |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/run.rs` | 60 | `fn` | `new` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/run.rs` | 75 | `fn` | `reload_linked` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/run.rs` | 81 | `fn` | `set_lazy_limit` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/run.rs` | 95 | `fn` | `execute` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/run.rs` | 165 | `fn` | `exec_loop` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/run.rs` | 355 | `fn` | `exec_insn` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/run.rs` | 492 | `fn` | `map_exec_err` | `private` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/setup.rs` | 14 | `fn` | `setup_fast_run` | `pub(in crate::engines::emulator::fast_vm)` |  |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/setup.rs` | 63 | `fn` | `compile_extra_ranges` | `pub(in crate::engines::emulator::fast_vm)` | Decodes scratch-memory code ranges (`extra`) into a reusable [`CompiledProgram`]. |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/setup.rs` | 88 | `fn` | `resolve_program` | `pub(in crate::engines::emulator::fast_vm)` | Resolves (or caches) the decoded [`CompiledProgram`] for `spec` (orig image, scratch extra, or mixed). |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/setup.rs` | 136 | `fn` | `drain_covered` | `pub(in crate::engines::emulator::fast_vm)` | Drains dirty basic-block coverage entries into a fresh `HashSet` (or resets them cleanly). |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/stand_in.rs` | 19 | `struct` | `CallState` | `pub(in crate::engines::emulator::fast_vm)` | Mutable run-scoped stand-in call state shared with [`super::run`]. |
| `crates/rebyte/src/engines/emulator/fast_vm/runtime/stand_in.rs` | 31 | `fn` | `leave_fast` | `pub(in crate::engines::emulator::fast_vm)` | Handles a call (or tail jump) leaving the function under test, returning the resume PC. |
| `crates/rebyte/src/engines/emulator/hooks/access_hooks.rs` | 20 | `fn` | `on_home_write` | `pub(in crate::engines::emulator)` | Records writes overlapping the 32-byte Win64 caller home space (`[ENTRY_RSP+8..ENTRY_RSP+0x28)`). |
| `crates/rebyte/src/engines/emulator/hooks/access_hooks.rs` | 40 | `fn` | `is_readonly_pe_section` | `private` | Returns `true` when every page touched by `[address, address + size)` belongs to a |
| `crates/rebyte/src/engines/emulator/hooks/access_hooks.rs` | 65 | `fn` | `on_write` | `pub(in crate::engines::emulator)` | Records non-stack writes into `writes_log` (translating `PHYS_LAZY_POOL` physical addresses |
| `crates/rebyte/src/engines/emulator/hooks/access_hooks.rs` | 128 | `fn` | `on_read_trace` | `pub(in crate::engines::emulator)` | Captures initial non-stack memory reads during [`Emulator::run_traced`] only. |
| `crates/rebyte/src/engines/emulator/hooks/access_hooks.rs` | 177 | `fn` | `on_block` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/hooks/lazy_pages.rs` | 21 | `fn` | `try_map_ro_pe_chunk` | `private` | Maps the aligned read-only PE chunk containing `page` if `page` lies in a non-writable PE |
| `crates/rebyte/src/engines/emulator/hooks/lazy_pages.rs` | 57 | `fn` | `zero_range` | `pub(in crate::engines::emulator)` |  |
| `crates/rebyte/src/engines/emulator/hooks/lazy_pages.rs` | 72 | `fn` | `pages_of` | `pub(in crate::engines::emulator)` | The first and the last page of a range. |
| `crates/rebyte/src/engines/emulator/hooks/lazy_pages.rs` | 80 | `fn` | `fault_for_unmapped` | `private` |  |
| `crates/rebyte/src/engines/emulator/hooks/lazy_pages.rs` | 91 | `fn` | `ensure_lazy_page_paddr` | `private` | Assigns or retrieves a physical backing page inside `PHYS_LAZY_POOL` for virtual `page`, |
| `crates/rebyte/src/engines/emulator/hooks/lazy_pages.rs` | 154 | `fn` | `ensure_extra_stack_paddr` | `private` | Assigns or retrieves a zero-initialized physical backing page for a transient extra stack page |
| `crates/rebyte/src/engines/emulator/hooks/lazy_pages.rs` | 191 | `fn` | `on_tlb_fill` | `pub(in crate::engines::emulator)` | `UC_TLB_VIRTUAL` software TLB miss handler: resolves every guest virtual page to either an |
| `crates/rebyte/src/engines/emulator/hooks/lazy_pages.rs` | 298 | `fn` | `map_range` | `pub(in crate::engines::emulator)` | Maps every on-demand lazy page in `[address, address + size)` (used by stand-in calls), |
| `crates/rebyte/src/engines/emulator/hooks/lazy_pages.rs` | 336 | `fn` | `ensure_stack_pages` | `pub(in crate::engines::emulator)` | Ensures every stack page in `[address, address + size)` has a zero-initialized backing slot. |
| `crates/rebyte/src/engines/emulator/hooks/stand_in_calls.rs` | 34 | `fn` | `leave` | `pub(in crate::engines::emulator)` | A call (or tail jump) out of the function. The stack probe returns at once, unrecorded and |
| `crates/rebyte/src/engines/emulator/hooks/stand_in_calls.rs` | 44 | `fn` | `return_to_caller` | `private` | Pops the return address the call pushed and has the run go on there. |
| `crates/rebyte/src/engines/emulator/hooks/stand_in_calls.rs` | 54 | `fn` | `stand_in_write_non_stack` | `private` | Writes `bytes` into non-stack memory at `address`, mapping pages and recording an undo entry |
| `crates/rebyte/src/engines/emulator/hooks/stand_in_calls.rs` | 75 | `fn` | `stand_in_call` | `private` | An ordinary call (or tail jump) out of the function: record it, answer it, return. A call to |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 21 | `fn` | `prob_to_thresh` | `private` |  |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 93 | `struct` | `Rng` | `pub` | A deterministic generator: splitmix64. |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 98 | `fn` | `new` | `pub` | Creates a deterministic generator from `seed`. |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 104 | `fn` | `next_u64` | `pub` | Draws the next 64-bit pseudo-random word. |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 114 | `fn` | `below` | `pub` | Uniformly below `n`. |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 120 | `fn` | `unit` | `pub` | Uniformly in `[0, 1)`. |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 126 | `fn` | `chance_thresh` | `pub` | Returns `true` when the next 53-bit draw is strictly below `thresh`. |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 132 | `fn` | `chance` | `pub` | Returns `true` with the given `probability` in `[0.0, 1.0]`. |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 138 | `fn` | `pick` | `pub` | Picks a random element from a non-empty slice. |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 145 | `fn` | `float_bits` | `pub` | The bits of a float value as the emulator passes it. |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 155 | `fn` | `is_nan` | `pub` | Whether float bits are a NaN (any NaN equals any NaN in a comparison). |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 167 | `struct` | `ValueSource` | `pub` | One seed's profile: how often memory holds pointers, zeros, floats, and a few hot values |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 198 | `fn` | `new` | `pub` | Creates a seeded value source initialised for `seed`. |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 222 | `fn` | `reset_seed` | `pub` | Switches to `seed` in place while keeping `extra_ints`, `extra_floats`, `extra_ptrs`, |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 236 | `fn` | `apply_bias` | `pub` | Applies coverage-guided profile overrides for one run (after [`reset_seed`]). |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 257 | `fn` | `pointer` | `pub` | Draws a seeded 64-bit pointer into `ARENA` (or an `extra_ptrs` target). |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 266 | `fn` | `integer` | `pub` | Draws a seeded integer from the hot values, `extra_ints`, or the integer table. |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 279 | `fn` | `real` | `pub` | Draws a seeded floating-point value from the hot values, `extra_floats`, or float table. |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 291 | `fn` | `slot` | `pub` | Eight bytes of seeded memory: zeros, a pointer, floats, integers, or a mix. |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 323 | `fn` | `slot_at` | `pub` | Deterministic 8-byte seeded slot at an 8-byte-aligned address `qword_addr` in O(1), |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 337 | `fn` | `starts_object` | `private` | Whether `qword_addr` is where [`Self::pointer`] lets a seeded object start. |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 343 | `fn` | `is_pointer` | `private` | Whether a seeded slot holds one of the pointers [`Self::pointer`] hands out. |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 348 | `fn` | `fill_slice` | `pub` | Fills `out` with deterministic per-qword seeded untouched memory starting at `address`. |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 375 | `fn` | `any_float` | `pub` | Any float of the value source's table, unweighted by profile. |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 383 | `fn` | `signed_result` | `pub` | The result of a call with no known signature, when the function tests such a result's |
| `crates/rebyte/src/engines/emulator/seeded_values/mod.rs` | 389 | `fn` | `typed` | `pub` | A seeded argument or stand-in call result of the given shape. |
