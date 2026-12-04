# Symbols — `rebyte_engines_binary`

**Status:** live

Generated from non-test Rust declarations and their `///` doc lines by `cargo xtask code-map`. Do not edit by hand; verify with `cargo xtask check code-map`.

| File | Line | Kind | Name | Visibility | Doc |
| --- | ---: | --- | --- | --- | --- |
| `crates/rebyte/src/engines/binary/byte_compare/mod.rs` | 15 | `struct` | `Compared` | `pub` | What the byte comparison found. |
| `crates/rebyte/src/engines/binary/byte_compare/mod.rs` | 28 | `fn` | `literal` | `pub` | The bytes of a literal symbol: a datum in a section without code or relocations. |
| `crates/rebyte/src/engines/binary/byte_compare/mod.rs` | 41 | `fn` | `compare` | `pub` | Compares a compiled recomp function with the original executable's bytes. |
| `crates/rebyte/src/engines/binary/call_sites/call_site_map.rs` | 11 | `struct` | `CallSites` | `pub` | Indirect call-site signatures mapped to placed addresses inside linked `SCRATCH` code. |
| `crates/rebyte/src/engines/binary/call_sites/call_site_map.rs` | 22 | `fn` | `is_empty` | `pub` | Returns `true` when no indirect `call` or tail-call `jmp` signatures are recorded. |
| `crates/rebyte/src/engines/binary/call_sites/call_site_map.rs` | 28 | `fn` | `lookup` | `pub` | Looks up an indirect call site either by its pushed return address (`call`) or by |
| `crates/rebyte/src/engines/binary/call_sites/call_site_map.rs` | 48 | `fn` | `indirect_site_in_block` | `pub` | Returns `(call_ret_addr, has_tail_jmp)` when the basic block `[blk_start, blk_start + blk_len)` |
| `crates/rebyte/src/engines/binary/call_sites/call_site_map.rs` | 63 | `fn` | `digest_into` | `pub` | Feeds a deterministic digest of every call-site signature into `hasher` (for cache keys). |
| `crates/rebyte/src/engines/binary/call_sites/call_site_map.rs` | 87 | `fn` | `hash_sig` | `private` |  |
| `crates/rebyte/src/engines/binary/call_sites/call_site_map.rs` | 99 | `fn` | `slot_tag` | `private` |  |
| `crates/rebyte/src/engines/binary/call_sites/codeview.rs` | 27 | `fn` | `read_numeric_leaf` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/call_sites/codeview.rs` | 44 | `fn` | `read_cstr_bytes` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/call_sites/codeview.rs` | 50 | `fn` | `read_cstr` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/call_sites/codeview.rs` | 54 | `fn` | `u16_le` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/call_sites/codeview.rs` | 61 | `fn` | `u32_le` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/call_sites/codeview.rs` | 68 | `fn` | `u64_le` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/call_sites/codeview.rs` | 76 | `fn` | `classify_primitive` | `pub(super)` | Where a value of the built-in type `tid` travels: a pointer mode makes it an address. |
| `crates/rebyte/src/engines/binary/call_sites/extract.rs` | 18 | `struct` | `RawCallSite` | `private` |  |
| `crates/rebyte/src/engines/binary/call_sites/extract.rs` | 31 | `fn` | `table_displacement` | `private` | The displacement at which the call or jump at the start of `code` reads its target, when |
| `crates/rebyte/src/engines/binary/call_sites/extract.rs` | 44 | `struct` | `ParsedCodeView` | `pub(crate)` | Cached per-object CodeView `.debug$T` / `.debug$S` parse shared across all functions in an object. |
| `crates/rebyte/src/engines/binary/call_sites/extract.rs` | 50 | `fn` | `parse_codeview` | `private` |  |
| `crates/rebyte/src/engines/binary/call_sites/extract.rs` | 160 | `fn` | `extract_call_sites` | `pub` | Extracts all CodeView `S_CALLSITEINFO` indirect call signatures from `obj` whose code |
| `crates/rebyte/src/engines/binary/call_sites/extract.rs` | 184 | `fn` | `calls_through` | `pub` | The indirect calls our code makes in code section `section` (numbered from zero) that read |
| `crates/rebyte/src/engines/binary/call_sites/extract.rs` | 197 | `fn` | `extract_proc_signatures` | `pub` | Extracts CodeView procedure signatures (`S_GPROC32*` / `S_LPROC32*`) from a `/Z7` COFF |
| `crates/rebyte/src/engines/binary/call_sites/extract.rs` | 205 | `fn` | `object_sizes` | `pub` | The sizes of the object types a `/Z7` COFF object describes, which bound what a stand-in |
| `crates/rebyte/src/engines/binary/call_sites/type_table.rs` | 15 | `struct` | `UdtInfo` | `private` |  |
| `crates/rebyte/src/engines/binary/call_sites/type_table.rs` | 25 | `fn` | `write_cap` | `private` | The most bytes a callee writes to an object of this type. |
| `crates/rebyte/src/engines/binary/call_sites/type_table.rs` | 34 | `enum` | `TypeRecord` | `private` |  |
| `crates/rebyte/src/engines/binary/call_sites/type_table.rs` | 67 | `struct` | `TypeTable` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/call_sites/type_table.rs` | 73 | `fn` | `parse` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/call_sites/type_table.rs` | 111 | `fn` | `get` | `private` |  |
| `crates/rebyte/src/engines/binary/call_sites/type_table.rs` | 119 | `fn` | `object_sizes` | `pub(super)` | The complete types by name, for the slots of declarations given as text. |
| `crates/rebyte/src/engines/binary/call_sites/type_table.rs` | 129 | `fn` | `complete` | `private` | The complete struct, class or union that type `tid` names. |
| `crates/rebyte/src/engines/binary/call_sites/type_table.rs` | 141 | `fn` | `unwrap_modifiers` | `private` |  |
| `crates/rebyte/src/engines/binary/call_sites/type_table.rs` | 154 | `fn` | `resolve_callable` | `pub(super)` | Resolves a CodeView type index referenced by `S_CALLSITEINFO` or `S_*PROC32*` |
| `crates/rebyte/src/engines/binary/call_sites/type_table.rs` | 178 | `fn` | `build_signature` | `private` |  |
| `crates/rebyte/src/engines/binary/call_sites/type_table.rs` | 254 | `fn` | `stack_write_cap_for_arg` | `private` | The most bytes a callee writes through a slot of type `raw_tid`: 8 behind a pointer to |
| `crates/rebyte/src/engines/binary/call_sites/type_table.rs` | 272 | `fn` | `by_value_write_cap` | `private` | The most bytes a callee writes to the object of type `tid` it got or returns by value. |
| `crates/rebyte/src/engines/binary/call_sites/type_table.rs` | 279 | `fn` | `by_address` | `private` | Whether an object of type `tid` that a callee gets or returns by value travels as the |
| `crates/rebyte/src/engines/binary/call_sites/type_table.rs` | 288 | `fn` | `classify_slot` | `private` |  |
| `crates/rebyte/src/engines/binary/call_sites/type_table.rs` | 372 | `fn` | `format_slot` | `private` |  |
| `crates/rebyte/src/engines/binary/call_sites/type_table.rs` | 384 | `fn` | `format_signature_text` | `private` |  |
| `crates/rebyte/src/engines/binary/call_sites/type_table.rs` | 401 | `fn` | `parse_type_record` | `private` |  |
| `crates/rebyte/src/engines/binary/constant_guard/flags.rs` | 7 | `struct` | `Flags` | `pub(super)` | Flags of a compare as the conditional jumps read them. |
| `crates/rebyte/src/engines/binary/constant_guard/flags.rs` | 16 | `fn` | `of` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/constant_guard/flags.rs` | 26 | `fn` | `holds` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/constant_guard/flags.rs` | 49 | `fn` | `mask` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/constant_guard/flags.rs` | 58 | `fn` | `has_immediate` | `pub(super)` | Whether operand 1 of `insn` is an immediate a `cmp` takes. |
| `crates/rebyte/src/engines/binary/constant_guard/flags.rs` | 71 | `fn` | `compare_flags` | `pub(super)` | The flags `compare` leaves when its left side, `bits` wide, holds `left`: for a register |
| `crates/rebyte/src/engines/binary/constant_guard/float_limit.rs` | 60 | `enum` | `Low` | `private` | What is asked of the low four bytes of a vector register. |
| `crates/rebyte/src/engines/binary/constant_guard/float_limit.rs` | 68 | `fn` | `holds` | `private` |  |
| `crates/rebyte/src/engines/binary/constant_guard/float_limit.rs` | 77 | `struct` | `Floats` | `pub(super)` | What the proof knows of the function's vector registers. |
| `crates/rebyte/src/engines/binary/constant_guard/float_limit.rs` | 84 | `fn` | `vector_number` | `private` | Number (0 to 15) of the vector register `register` is part of. |
| `crates/rebyte/src/engines/binary/constant_guard/float_limit.rs` | 89 | `fn` | `register_operand` | `private` | Number of the vector register that is operand `operand` of `insn`. |
| `crates/rebyte/src/engines/binary/constant_guard/float_limit.rs` | 95 | `fn` | `is_single_compare` | `private` |  |
| `crates/rebyte/src/engines/binary/constant_guard/float_limit.rs` | 100 | `fn` | `is_copy` | `private` | Whether `insn` copies its second operand's low four bytes into its first. |
| `crates/rebyte/src/engines/binary/constant_guard/float_limit.rs` | 108 | `fn` | `is_and` | `private` | Whether `insn` leaves in its first operand only bits both operands had. |
| `crates/rebyte/src/engines/binary/constant_guard/float_limit.rs` | 115 | `fn` | `is_call` | `private` |  |
| `crates/rebyte/src/engines/binary/constant_guard/float_limit.rs` | 123 | `fn` | `scan` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/constant_guard/float_limit.rs` | 160 | `fn` | `constant_read` | `private` | The four constant bytes operand 1 of `insn` reads from the image, if it reads such. |
| `crates/rebyte/src/engines/binary/constant_guard/float_limit.rs` | 171 | `fn` | `low_before` | `private` | Whether the low four bytes of vector register `number` are `low` just before |
| `crates/rebyte/src/engines/binary/constant_guard/float_limit.rs` | 209 | `fn` | `writes_low` | `private` | Whether instruction `at`, which writes vector register `number`, leaves its low four |
| `crates/rebyte/src/engines/binary/constant_guard/float_limit.rs` | 236 | `fn` | `unequal_to_zero` | `pub(super)` | Whether the float compare at `second` cannot find its pair equal: it sets against zero |
| `crates/rebyte/src/engines/binary/constant_guard/float_limit.rs` | 303 | `fn` | `masked_copy` | `private` | Whether vector register `copy` holds, at instruction `first`, a copy of register |
| `crates/rebyte/src/engines/binary/constant_guard/growth.rs` | 26 | `fn` | `growth_jump` | `pub(super)` | The proof for the conditional jump at `index`, if it reads `capacity < count + 1` behind |
| `crates/rebyte/src/engines/binary/constant_guard/growth.rs` | 79 | `fn` | `registers_compared` | `private` | The two 32-bit registers of `cmp left, right`. |
| `crates/rebyte/src/engines/binary/constant_guard/growth.rs` | 90 | `fn` | `one_more_than` | `private` | The register `base` of `lea sum, [base + 1]`, when `insn` is that with a 32-bit `sum`. |
| `crates/rebyte/src/engines/binary/constant_guard/kept_local.rs` | 58 | `struct` | `HandedObjects` | `pub` | How far the calls of a function write through the addresses they are handed, as far as |
| `crates/rebyte/src/engines/binary/constant_guard/kept_local.rs` | 66 | `fn` | `sizes` | `private` |  |
| `crates/rebyte/src/engines/binary/constant_guard/kept_local.rs` | 78 | `fn` | `note_direct` | `pub` | Notes our declaration of the function at `target`. |
| `crates/rebyte/src/engines/binary/constant_guard/kept_local.rs` | 85 | `fn` | `note_through` | `pub` | Notes the type of one indirect call of our code that reads its target at `displacement` |
| `crates/rebyte/src/engines/binary/constant_guard/kept_local.rs` | 99 | `fn` | `size` | `private` | The size of the object `call` is handed in argument `position`, when a declaration |
| `crates/rebyte/src/engines/binary/constant_guard/kept_local.rs` | 118 | `struct` | `Local` | `private` | A local of the running call: where it starts and ends, from the `rsp` the function was |
| `crates/rebyte/src/engines/binary/constant_guard/kept_local.rs` | 123 | `fn` | `is_call` | `private` |  |
| `crates/rebyte/src/engines/binary/constant_guard/kept_local.rs` | 130 | `fn` | `writes` | `private` |  |
| `crates/rebyte/src/engines/binary/constant_guard/kept_local.rs` | 140 | `fn` | `after` | `private` | The instructions that can run right after instruction `at`. `None` where control leaves |
| `crates/rebyte/src/engines/binary/constant_guard/kept_local.rs` | 156 | `fn` | `fills` | `private` | What instruction `at` does to `local`: `Some(Some(value))` when it fills all of it with |
| `crates/rebyte/src/engines/binary/constant_guard/kept_local.rs` | 201 | `fn` | `kept_value` | `private` | The one constant `local` holds just before instruction `read`, when on every way there |
| `crates/rebyte/src/engines/binary/constant_guard/kept_local.rs` | 227 | `fn` | `handed_within` | `private` | Whether the address that instruction `taken` puts into general register `number`, of an |
| `crates/rebyte/src/engines/binary/constant_guard/kept_local.rs` | 274 | `fn` | `copy_kept_apart` | `private` | Whether the copy of `rsp` that instruction `taken` puts into a register stays apart |
| `crates/rebyte/src/engines/binary/constant_guard/kept_local.rs` | 327 | `fn` | `handed_to_no_call` | `private` | Whether nothing but the function's own placed stores can write `local` before |
| `crates/rebyte/src/engines/binary/constant_guard/kept_local.rs` | 392 | `fn` | `kept_local_jump` | `pub(super)` | The proof for the conditional jump at `index`, if its compare tests a local that holds |
| `crates/rebyte/src/engines/binary/constant_guard/mod.rs` | 50 | `enum` | `GuardKind` | `pub` | Why a jump can only go one way. |
| `crates/rebyte/src/engines/binary/constant_guard/mod.rs` | 81 | `fn` | `from_bytes_alone` | `pub` | Whether the proof reads the function's bytes alone, with no word about its callers. |
| `crates/rebyte/src/engines/binary/constant_guard/mod.rs` | 88 | `fn` | `open_to_an_input` | `pub` | Whether some input still sends the jump the other way: a count at the largest number |
| `crates/rebyte/src/engines/binary/constant_guard/mod.rs` | 96 | `fn` | `rank` | `private` | How much a proof of this kind leaves open: nothing, a caller that breaks the calling |
| `crates/rebyte/src/engines/binary/constant_guard/mod.rs` | 108 | `struct` | `ConstantJump` | `pub` | One conditional jump that can only go one way. |
| `crates/rebyte/src/engines/binary/constant_guard/mod.rs` | 125 | `struct` | `ConstantGuards` | `pub` | The decoded function with what is known of its jumps. |
| `crates/rebyte/src/engines/binary/constant_guard/mod.rs` | 140 | `fn` | `general_number` | `private` | Number (0 to 15) of the general register `register` is part of, in encoding order. |
| `crates/rebyte/src/engines/binary/constant_guard/mod.rs` | 149 | `fn` | `falls_through` | `private` |  |
| `crates/rebyte/src/engines/binary/constant_guard/mod.rs` | 160 | `fn` | `is_conditional_jump` | `private` |  |
| `crates/rebyte/src/engines/binary/constant_guard/mod.rs` | 173 | `fn` | `analyze` | `pub` | Decodes the function at `address` and finds its jumps that can only go one way. |
| `crates/rebyte/src/engines/binary/constant_guard/mod.rs` | 179 | `fn` | `analyze_with` | `pub` | The same; with what our declarations say of the objects the function's calls are |
| `crates/rebyte/src/engines/binary/constant_guard/mod.rs` | 281 | `fn` | `constant_jumps` | `pub` | The jumps that can only go one way, in address order. |
| `crates/rebyte/src/engines/binary/constant_guard/mod.rs` | 288 | `fn` | `written_constant` | `private` | The constant `insn`, which writes general register `number`, leaves in all of it. |
| `crates/rebyte/src/engines/binary/constant_guard/mod.rs` | 329 | `fn` | `before` | `private` | The instructions that can run just before instruction `at`: the one above it, when |
| `crates/rebyte/src/engines/binary/constant_guard/mod.rs` | 342 | `fn` | `value_before` | `private` | The one value general register `number` can hold just before instruction `index`, when |
| `crates/rebyte/src/engines/binary/constant_guard/mod.rs` | 387 | `fn` | `flag_setter` | `private` | The instruction that sets the flags the jump at `index` reads: the nearest one above |
| `crates/rebyte/src/engines/binary/constant_guard/mod.rs` | 407 | `fn` | `constant_jump` | `private` | The proof for the conditional jump at `index`, if it can only go one way. |
| `crates/rebyte/src/engines/binary/constant_guard/own_frame.rs` | 24 | `struct` | `Frame` | `pub(super)` | Where the function keeps its locals, read from its first instructions. |
| `crates/rebyte/src/engines/binary/constant_guard/own_frame.rs` | 38 | `enum` | `Origin` | `private` | Where a register's value comes from. |
| `crates/rebyte/src/engines/binary/constant_guard/own_frame.rs` | 47 | `fn` | `is_memory_base` | `private` |  |
| `crates/rebyte/src/engines/binary/constant_guard/own_frame.rs` | 57 | `fn` | `scan` | `pub(super)` | Reads the entry code: pushes, `sub rsp, n` (also after a stack probe), saves of |
| `crates/rebyte/src/engines/binary/constant_guard/own_frame.rs` | 167 | `fn` | `size` | `pub(super)` | Bytes the entry code moves `rsp` down by. |
| `crates/rebyte/src/engines/binary/constant_guard/own_frame.rs` | 172 | `fn` | `body` | `pub(super)` | Index of the first instruction after the entry code. |
| `crates/rebyte/src/engines/binary/constant_guard/own_frame.rs` | 178 | `fn` | `names_stack` | `pub(super)` | Whether `register` is an address of the stack throughout the function's body: `rsp`, |
| `crates/rebyte/src/engines/binary/constant_guard/own_frame.rs` | 184 | `fn` | `places_rbp` | `pub(super)` | Whether every address of the stack the body forms off `rbp` can be placed: `rbp` is |
| `crates/rebyte/src/engines/binary/constant_guard/own_frame.rs` | 190 | `fn` | `above_entry` | `pub(super)` | Where `[base + displacement]` lies from the `rsp` the function was entered with, for |
| `crates/rebyte/src/engines/binary/constant_guard/own_frame.rs` | 201 | `fn` | `undone_before` | `pub(super)` | Whether the instructions right before `index` give the whole frame back: the pops of the |
| `crates/rebyte/src/engines/binary/constant_guard/own_frame.rs` | 227 | `fn` | `takes_address` | `pub(super)` | Whether `insn` puts an address of the stack into a register or into memory: a `lea` off |
| `crates/rebyte/src/engines/binary/constant_guard/own_frame.rs` | 244 | `fn` | `holds` | `private` | Whether `lea`'s address is that of a local: below the `rsp` the function was entered |
| `crates/rebyte/src/engines/binary/constant_guard/own_frame.rs` | 261 | `fn` | `leaves` | `private` | Whether only instructions that undo the frame follow `index` up to a `ret` or a jump away. |
| `crates/rebyte/src/engines/binary/constant_guard/own_frame.rs` | 279 | `fn` | `written_origin` | `private` | The origin instruction `index`, which writes general register `number`, gives it. |
| `crates/rebyte/src/engines/binary/constant_guard/own_frame.rs` | 337 | `fn` | `no_stack_address_before` | `private` | Whether no instruction that can run before instruction `index` takes an address of the |
| `crates/rebyte/src/engines/binary/constant_guard/own_frame.rs` | 361 | `fn` | `origin_before` | `private` | The one origin general register `number` has just before instruction `index`, when every |
| `crates/rebyte/src/engines/binary/constant_guard/own_frame.rs` | 418 | `fn` | `own_frame_jump` | `pub(super)` | The proof for the jump at `index`, if it follows a compare of the address of an own |
| `crates/rebyte/src/engines/binary/constant_guard/reach.rs` | 9 | `fn` | `fixed` | `private` | The one way of the jump at `index`, when it is among the proofs `with` allows. |
| `crates/rebyte/src/engines/binary/constant_guard/reach.rs` | 19 | `fn` | `reachable` | `private` | Per instruction, whether it can run at all. `with` says which one-way jumps count: |
| `crates/rebyte/src/engines/binary/constant_guard/reach.rs` | 46 | `fn` | `unreachable_with` | `private` |  |
| `crates/rebyte/src/engines/binary/constant_guard/reach.rs` | 57 | `fn` | `unreachable` | `pub` | Addresses of the instructions that the function's jumps lead to, but that cannot run |
| `crates/rebyte/src/engines/binary/constant_guard/reach.rs` | 63 | `fn` | `unreachable_for_conforming_callers` | `pub` | The same, also counting the jumps that compare the address of an own local with a |
| `crates/rebyte/src/engines/binary/constant_guard/reach.rs` | 69 | `fn` | `unreachable_below_the_count_limit` | `pub` | The same, also counting the jumps of array growth that go the other way only for a |
| `crates/rebyte/src/engines/binary/constant_guard/reach.rs` | 76 | `fn` | `unreachable_while_calls_keep_to_their_objects` | `pub` | The same, also counting the jumps that test a local no call was handed: what cannot |
| `crates/rebyte/src/engines/binary/constant_guard/reach.rs` | 83 | `fn` | `guard_of` | `pub` | A one-way jump whose impossible way leads to the instruction at `address`, directly or |
| `crates/rebyte/src/engines/binary/constant_guard/retest.rs` | 21 | `enum` | `Setter` | `private` | What the instruction that set the flags allows. |
| `crates/rebyte/src/engines/binary/constant_guard/retest.rs` | 33 | `fn` | `of` | `private` |  |
| `crates/rebyte/src/engines/binary/constant_guard/retest.rs` | 44 | `fn` | `allows` | `private` |  |
| `crates/rebyte/src/engines/binary/constant_guard/retest.rs` | 67 | `fn` | `retest_jump` | `pub(super)` | The proof for the conditional jump at `index`, if the conditional jumps on the one way |
| `crates/rebyte/src/engines/binary/constant_guard/sign.rs` | 23 | `fn` | `sign_before` | `private` | Whether general register `number`, read `bits` wide, is negative just before |
| `crates/rebyte/src/engines/binary/constant_guard/sign.rs` | 58 | `fn` | `sign_from_jump` | `private` | The sign of general register `number`, `bits` wide, behind the conditional jump at |
| `crates/rebyte/src/engines/binary/constant_guard/sign.rs` | 93 | `fn` | `sign_jump` | `pub(super)` | The proof for the conditional jump at `index`, if its compare sets a register of known |
| `crates/rebyte/src/engines/binary/constant_guard/stored.rs` | 24 | `struct` | `Cell` | `pub(super)` | A memory cell named by a general register and a displacement. |
| `crates/rebyte/src/engines/binary/constant_guard/stored.rs` | 33 | `fn` | `of` | `pub(super)` | The cell operand `operand` of `insn` names, when it is `[register + displacement]` of |
| `crates/rebyte/src/engines/binary/constant_guard/stored.rs` | 51 | `fn` | `overlaps` | `private` |  |
| `crates/rebyte/src/engines/binary/constant_guard/stored.rs` | 63 | `fn` | `straight` | `pub(super)` | Whether control reaches instruction `index` only from the instruction above it. |
| `crates/rebyte/src/engines/binary/constant_guard/stored.rs` | 69 | `fn` | `stored_constant` | `private` | The constant `cell` holds just before instruction `index`, when an instruction in the |
| `crates/rebyte/src/engines/binary/constant_guard/stored.rs` | 124 | `fn` | `stored_value` | `pub(super)` | The constant the instruction at `index` stores into exactly `cell`: `mov` of an |
| `crates/rebyte/src/engines/binary/constant_guard/stored.rs` | 154 | `fn` | `load_above` | `pub(super)` | The load `mov register, [cell]` that last set general register `number` above |
| `crates/rebyte/src/engines/binary/constant_guard/stored.rs` | 181 | `fn` | `stored_jump` | `pub(super)` | The proof for the conditional jump at `index`, if its compare tests a cell the |
| `crates/rebyte/src/engines/binary/disasm/call_patterns.rs` | 11 | `fn` | `call_or_jmp_info` | `pub` | Decodes the first instruction in `bytes` and returns `(is_call, insn_len)` if it is a |
| `crates/rebyte/src/engines/binary/disasm/call_patterns.rs` | 35 | `fn` | `compared_addresses_from_insns` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/disasm/call_patterns.rs` | 78 | `fn` | `compared_addresses` | `pub` | Addresses the function compares a value with: the targets of its `lea reg, [rip + …]` whose |
| `crates/rebyte/src/engines/binary/disasm/call_patterns.rs` | 97 | `fn` | `result_test_after` | `private` | The index of the `test eax, eax` that tests the result of the call at `call_index`: right |
| `crates/rebyte/src/engines/binary/disasm/call_patterns.rs` | 124 | `fn` | `counts_references_from_insns` | `pub(super)` | Whether one of the instructions updates a 32-bit counter in memory with a locked instruction: |
| `crates/rebyte/src/engines/binary/disasm/call_patterns.rs` | 137 | `fn` | `counts_references` | `pub` | Whether the function at `address` updates a reference count with a locked instruction |
| `crates/rebyte/src/engines/binary/disasm/call_patterns.rs` | 149 | `fn` | `tests_result_sign_from_insns` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/disasm/call_patterns.rs` | 177 | `fn` | `tests_result_sign` | `pub` | Whether the function tests the sign of an indirect call's result: a `call` through a register |
| `crates/rebyte/src/engines/binary/disasm/call_patterns.rs` | 202 | `fn` | `stack_probes_from_insns` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/disasm/call_patterns.rs` | 221 | `fn` | `noreturn_targets_from_insns` | `pub(super)` | The targets of the function's direct calls that never return. The compiler emits nothing the |
| `crates/rebyte/src/engines/binary/disasm/call_patterns.rs` | 245 | `fn` | `stack_probes` | `pub` | The stack probes the function calls: the targets of its direct calls that hold |
| `crates/rebyte/src/engines/binary/disasm/callee_registers.rs` | 37 | `fn` | `volatile_reg_bit` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/callee_registers.rs` | 75 | `fn` | `analyze_leaf_preserved` | `private` | Conservatively proves which non-return Win64 volatile registers are never written on |
| `crates/rebyte/src/engines/binary/disasm/callee_registers.rs` | 84 | `fn` | `analyze_leaf_preserved_uncached` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/callee_registers.rs` | 109 | `fn` | `analyze_leaf_bytes` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/callee_registers.rs` | 200 | `fn` | `callee_preserved_volatiles_from_insns` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/disasm/callee_registers.rs` | 233 | `fn` | `callee_preserved_volatiles` | `pub` | For every direct `call` target of `[address, address + size)` (excluding `probes` and |
| `crates/rebyte/src/engines/binary/disasm/cfg_outline.rs` | 23 | `struct` | `RepeatedBlock` | `pub` | One repeated structurally identical instruction subsequence (`>= 12` insns, `>= 2` sites) |
| `crates/rebyte/src/engines/binary/disasm/cfg_outline.rs` | 32 | `fn` | `scan_repeated_blocks_from_bytes` | `pub` | Scans `bytes` (decoded at `address`) for `>= 12`-instruction repeated structural subsequences |
| `crates/rebyte/src/engines/binary/disasm/cfg_outline.rs` | 141 | `fn` | `scan_repeated_blocks` | `pub` | Scans `[address, address + size)` in `orig` for `>= 12`-instruction repeated inlined bodies. |
| `crates/rebyte/src/engines/binary/disasm/cfg_outline.rs` | 150 | `fn` | `build_cfg_outline` | `pub` | Builds a concise deterministic structural outline for `(address, size)` using `iced-x86`. |
| `crates/rebyte/src/engines/binary/disasm/cfg_outline.rs` | 161 | `fn` | `build_cfg_outline_with_options` | `pub` | Like [`build_cfg_outline`], optionally appending repeated-inlined-block helper hints when |
| `crates/rebyte/src/engines/binary/disasm/cfg_outline.rs` | 330 | `fn` | `callee_saved_name` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/cfg_outline.rs` | 344 | `fn` | `interesting_base_name` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/classified_diff.rs` | 11 | `struct` | `DiffInsn` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/classified_diff.rs` | 17 | `fn` | `decode_norm` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/classified_diff.rs` | 56 | `fn` | `classify_operand_diff` | `private` | Classifies a same-mnemonic operand difference into: |
| `crates/rebyte/src/engines/binary/disasm/classified_diff.rs` | 83 | `fn` | `extract_bracket_numbers` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/classified_diff.rs` | 98 | `fn` | `extract_standalone_numbers` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/classified_diff.rs` | 126 | `struct` | `DiffMetrics` | `pub` | Instruction-level similarity metrics produced alongside [`classified_diff_with_metrics`]. |
| `crates/rebyte/src/engines/binary/disasm/classified_diff.rs` | 141 | `struct` | `ClassifiedDiff` | `pub` | Output of [`classified_diff_with_metrics`]: quantitative metrics plus rendered diff lines. |
| `crates/rebyte/src/engines/binary/disasm/classified_diff.rs` | 149 | `fn` | `classified_diff` | `pub` | Produces a classified side-by-side instruction diff (`=` match, `r` reg-only, `o` offset, |
| `crates/rebyte/src/engines/binary/disasm/classified_diff.rs` | 154 | `fn` | `classified_diff_with_metrics` | `pub` | Like [`classified_diff`], also returning structured [`DiffMetrics`] including `match_pct`. |
| `crates/rebyte/src/engines/binary/disasm/classified_diff.rs` | 284 | `fn` | `format_pair` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/control_flow.rs` | 15 | `struct` | `CondBranch` | `pub` | One conditional branch inside a function, with local constants extracted from the |
| `crates/rebyte/src/engines/binary/disasm/control_flow.rs` | 43 | `fn` | `target_va` | `pub` | Address of the jump target, for the function at `function`. |
| `crates/rebyte/src/engines/binary/disasm/control_flow.rs` | 50 | `fn` | `side_to_reach` | `pub` | The side no run has reached yet, as an offset of the function, where `is_reached` tells |
| `crates/rebyte/src/engines/binary/disasm/control_flow.rs` | 60 | `fn` | `has_unreached_side` | `pub` | Whether a side of the branch is still unreached, by `is_reached` as in |
| `crates/rebyte/src/engines/binary/disasm/control_flow.rs` | 67 | `fn` | `base_lea_disp` | `pub(super)` | Extracts the non-zero signed displacement from a register-relative `lea reg, [base + disp]` |
| `crates/rebyte/src/engines/binary/disasm/control_flow.rs` | 89 | `struct` | `FunctionCfg` | `pub` | Lightweight control-flow summary of a function for coverage-guided seeding and waiver inspection. |
| `crates/rebyte/src/engines/binary/disasm/control_flow.rs` | 95 | `fn` | `is_conditional_jump` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/disasm/control_flow.rs` | 99 | `fn` | `function_cfg_from_insns` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/disasm/control_flow.rs` | 210 | `fn` | `function_cfg` | `pub` | Builds the [`FunctionCfg`] for `[address, address + size)`. |
| `crates/rebyte/src/engines/binary/disasm/control_flow.rs` | 226 | `fn` | `dead_padding_offsets` | `pub(super)` | Offsets of the instructions of a function that can never execute: `nop`/`int3` padding and |
| `crates/rebyte/src/engines/binary/disasm/eh_skeleton.rs` | 28 | `struct` | `EhUnwindEntry` | `pub` | One decoded `UnwindMapEntry` state transition and optional funclet destructor summary. |
| `crates/rebyte/src/engines/binary/disasm/eh_skeleton.rs` | 43 | `struct` | `EhCatchHandler` | `pub` | One decoded catch handler (`HandlerType`) attached to an MSVC `TryBlockMapEntry`. |
| `crates/rebyte/src/engines/binary/disasm/eh_skeleton.rs` | 54 | `struct` | `EhTryBlock` | `pub` | One decoded `TryBlockMapEntry` describing a `try { ... } catch (...) { ... }` state span. |
| `crates/rebyte/src/engines/binary/disasm/eh_skeleton.rs` | 63 | `struct` | `EhIpState` | `pub` | One decoded `IPtoStateMapEntry` mapping a code VA to an EH state number. |
| `crates/rebyte/src/engines/binary/disasm/eh_skeleton.rs` | 70 | `struct` | `EhFuncInfo` | `pub` | Parsed MSVC x64 C++ exception-handling `FuncInfo` metadata for one function. |
| `crates/rebyte/src/engines/binary/disasm/eh_skeleton.rs` | 83 | `fn` | `read_u32` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/eh_skeleton.rs` | 88 | `fn` | `read_i32` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/eh_skeleton.rs` | 92 | `fn` | `is_valid_funcinfo_magic` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/eh_skeleton.rs` | 99 | `fn` | `resolve_unwind_handler` | `private` | Walks up to 4 `UNW_FLAG_CHAININFO` hops to find an `UNWIND_INFO` carrying `EHANDLER`/`UHANDLER`, |
| `crates/rebyte/src/engines/binary/disasm/eh_skeleton.rs` | 135 | `fn` | `analyze_cleanup_funclet` | `private` | Disassembles a short MSVC cleanup funclet (`<= 64 B`) to extract the destructor callee target |
| `crates/rebyte/src/engines/binary/disasm/eh_skeleton.rs` | 199 | `fn` | `parse_eh_func_info_uncached` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/eh_skeleton.rs` | 345 | `fn` | `parse_eh_func_info` | `pub` | Parses and caches MSVC C++ EH [`EhFuncInfo`] for `address` from `orig`'s `.pdata`/`.xdata`. |
| `crates/rebyte/src/engines/binary/disasm/eh_skeleton.rs` | 368 | `fn` | `build_eh_skeleton` | `pub` | Formats a compact `# MSVC C++ EH Object-Lifetime Skeleton` markdown section for placement |
| `crates/rebyte/src/engines/binary/disasm/engine.rs` | 12 | `fn` | `engine` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/engine.rs` | 24 | `fn` | `with_engine` | `pub(crate)` |  |
| `crates/rebyte/src/engines/binary/disasm/engine.rs` | 38 | `fn` | `read_orig_bytes` | `pub(super)` | Borrows raw bytes from `orig` without copying when `[address, address + size)` lies inside |
| `crates/rebyte/src/engines/binary/disasm/engine.rs` | 46 | `fn` | `rip_target` | `pub(super)` | The target of a rip-relative operand, if the instruction has one. |
| `crates/rebyte/src/engines/binary/disasm/engine.rs` | 65 | `fn` | `branch_target` | `pub(crate)` | The target of a direct jump or call, if the instruction is one. |
| `crates/rebyte/src/engines/binary/disasm/instruction_diff.rs` | 7 | `fn` | `normalised` | `private` | Instructions with layout-dependent numbers removed: jumps as offsets in the function, other |
| `crates/rebyte/src/engines/binary/disasm/instruction_diff.rs` | 43 | `fn` | `diff` | `pub` | Unified diff of two functions' instructions: `-` the original line, `+` recomp. |
| `crates/rebyte/src/engines/binary/disasm/instruction_diff.rs` | 47 | `fn` | `diff_lines` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/instruction_diff.rs` | 143 | `fn` | `unified_range` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/jump_steps.rs` | 8 | `struct` | `JumpStep` | `pub` | Minimal decoded instruction for splitting merged code blocks without exposing `capstone`. |
| `crates/rebyte/src/engines/binary/disasm/jump_steps.rs` | 17 | `fn` | `end` | `pub` | Returns the virtual address immediately following this instruction. |
| `crates/rebyte/src/engines/binary/disasm/jump_steps.rs` | 22 | `fn` | `leaves` | `pub` | Returns `true` when this instruction unconditionally exits the block (`jmp` or `ret*`). |
| `crates/rebyte/src/engines/binary/disasm/jump_steps.rs` | 28 | `fn` | `decode_jumps` | `pub` | Decodes `size` bytes at `address` into [`JumpStep`] entries. |
| `crates/rebyte/src/engines/binary/disasm/listing.rs` | 10 | `fn` | `listing` | `pub` | The original function as text, and the data addresses it refers to. |
| `crates/rebyte/src/engines/binary/disasm/listing.rs` | 20 | `fn` | `listing_annotated` | `pub` | Like [`listing`], additionally annotating RIP-relative read-only float/string literals and |
| `crates/rebyte/src/engines/binary/disasm/listing.rs` | 29 | `fn` | `listing_impl` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/listing.rs` | 80 | `fn` | `inline_ro_hint` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/listing.rs` | 115 | `fn` | `references_from_insns` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/disasm/listing.rs` | 126 | `fn` | `references` | `pub` | The rip-relative data addresses a function refers to (without formatting a listing). |
| `crates/rebyte/src/engines/binary/disasm/listing.rs` | 135 | `fn` | `starts` | `pub` | Offsets of the function's instructions. |
| `crates/rebyte/src/engines/binary/disasm/listing.rs` | 148 | `fn` | `inspect_missed` | `pub` | Formats disassembly snippets around each missed instruction address (with ±5 instructions |
| `crates/rebyte/src/engines/binary/disasm/listing.rs` | 208 | `fn` | `describe_data` | `pub` | What the referenced addresses hold, for the model: bytes, and their reading as float, integer |
| `crates/rebyte/src/engines/binary/disasm/loop_collapse.rs` | 17 | `struct` | `CollapsedLoop` | `pub` | One detected unrolled loop span inside a disassembled function. |
| `crates/rebyte/src/engines/binary/disasm/loop_collapse.rs` | 43 | `struct` | `InsnShape` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/loop_collapse.rs` | 53 | `struct` | `DecodedItem` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/loop_collapse.rs` | 61 | `fn` | `decode_shapes` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/loop_collapse.rs` | 119 | `fn` | `format_signed_hex` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/loop_collapse.rs` | 127 | `fn` | `format_offset_hex` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/loop_collapse.rs` | 137 | `fn` | `match_unrolled_at` | `private` | Checks whether `items[start..]` begins with `>= MIN_UNROLL_REPEATS` consecutive blocks of |
| `crates/rebyte/src/engines/binary/disasm/loop_collapse.rs` | 212 | `fn` | `detect_unrolled_loops_from_bytes` | `pub` | Detects all non-overlapping unrolled instruction loops in `bytes` decoded at `address`. |
| `crates/rebyte/src/engines/binary/disasm/loop_collapse.rs` | 262 | `fn` | `detect_unrolled_loops` | `pub` | Detects unrolled instruction loops inside `[address, address + size)` of `orig`. |
| `crates/rebyte/src/engines/binary/disasm/loop_collapse.rs` | 270 | `fn` | `parse_listing_line_va` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/loop_collapse.rs` | 285 | `fn` | `collapse_disasm_listing` | `pub` | Collapses middle iterations (`3..N-1`) of detected unrolled loops in a disassembly listing, |
| `crates/rebyte/src/engines/binary/disasm/loop_collapse.rs` | 315 | `fn` | `format_unrolled_loop_summary` | `pub` | Renders a compact markdown summary of all collapsed unrolled loops detected in a function. |
| `crates/rebyte/src/engines/binary/disasm/missed_proofs.rs` | 11 | `struct` | `Proofs` | `pub(super)` | The one-way jumps of a function, with the instructions that cannot run under each kind of |
| `crates/rebyte/src/engines/binary/disasm/missed_proofs.rs` | 19 | `fn` | `register_name` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/missed_proofs.rs` | 25 | `fn` | `of` | `pub(super)` | Sorts out what cannot run under each kind of proof `guards` holds. |
| `crates/rebyte/src/engines/binary/disasm/missed_proofs.rs` | 38 | `fn` | `diagnose` | `pub(super)` | The diagnosis for the unreached instructions at `addresses`, which follow one another, |
| `crates/rebyte/src/engines/binary/disasm/missed_triage.rs` | 22 | `enum` | `MissedCategory` | `pub` | High-level triage classification for a contiguous cluster of unreached instructions. |
| `crates/rebyte/src/engines/binary/disasm/missed_triage.rs` | 52 | `fn` | `label` | `pub` | Short human-readable verdict tag printed by `rebyte waive inspect`. |
| `crates/rebyte/src/engines/binary/disasm/missed_triage.rs` | 70 | `struct` | `MissedDiagnosis` | `pub` | Static triage diagnosis for one contiguous cluster of missed instructions. |
| `crates/rebyte/src/engines/binary/disasm/missed_triage.rs` | 78 | `fn` | `is_trap_or_padding` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/missed_triage.rs` | 84 | `fn` | `is_indirect_call_or_jmp` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/missed_triage.rs` | 107 | `fn` | `is_64bit_ptr_cmp` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/missed_triage.rs` | 130 | `fn` | `detect_msvc_devirt` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/missed_triage.rs` | 183 | `fn` | `detect_msvc_alloca_clamp` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/missed_triage.rs` | 222 | `fn` | `detect_self_ref_cmp` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/missed_triage.rs` | 251 | `fn` | `classify_missed` | `pub` | Classifies contiguous clusters of missed instruction addresses in `[address, address + size)` |
| `crates/rebyte/src/engines/binary/disasm/missed_triage.rs` | 262 | `fn` | `classify_missed_with` | `pub` | The same, with what our declarations say of the objects the function's calls are handed: |
| `crates/rebyte/src/engines/binary/disasm/orig_analysis.rs` | 21 | `struct` | `OrigFunctionAnalysis` | `pub` | All static disassembly facts extracted in one pass for an orig function `[address, address + size)`. |
| `crates/rebyte/src/engines/binary/disasm/orig_analysis.rs` | 53 | `fn` | `analyze_orig_function` | `pub` | Disassembles `[address, address + size)` in `orig` once and caches every static analysis |
| `crates/rebyte/src/engines/binary/disasm/pdata_check.rs` | 15 | `struct` | `PdataEntry` | `pub` | One parsed PE64 `RUNTIME_FUNCTION` entry `(begin_va, end_va)`. |
| `crates/rebyte/src/engines/binary/disasm/pdata_check.rs` | 22 | `fn` | `load_pdata_cached` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/pdata_check.rs` | 41 | `fn` | `parse_pdata` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/pdata_check.rs` | 66 | `fn` | `pdata_entries` | `pub` | Every `.pdata` `RUNTIME_FUNCTION` entry of `orig`, sorted by start address (parsed once per image). |
| `crates/rebyte/src/engines/binary/disasm/pdata_check.rs` | 71 | `fn` | `lookup_pdata_entry` | `pub` | Looks up the exact `.pdata` `RUNTIME_FUNCTION` entry starting at `address`, if any. |
| `crates/rebyte/src/engines/binary/disasm/pdata_check.rs` | 82 | `fn` | `pdata_boundary_warning` | `pub` | Returns a concise diagnostic warning if PE64 `.pdata` (following `UNW_FLAG_CHAININFO` |
| `crates/rebyte/src/engines/binary/disasm/pdata_check.rs` | 98 | `fn` | `chained_pdata_end` | `private` | The end of the function starting at `address` per `.pdata`: the end of its entry, carried on |
| `crates/rebyte/src/engines/binary/disasm/pdata_check.rs` | 115 | `fn` | `trim_x64_padding` | `private` | Strips trailing x86-64 alignment padding (`0xCC`, `0x90`, and standard multi-byte NOPs). |
| `crates/rebyte/src/engines/binary/disasm/pdata_check.rs` | 155 | `fn` | `find_rva_table_start` | `private` | Finds the start offset of a trailing 4-byte-aligned MSVC switch RVA jump table ending at |
| `crates/rebyte/src/engines/binary/disasm/pdata_check.rs` | 187 | `fn` | `strip_trailing_pdata_noncode` | `private` | Strips trailing non-code bytes from a `.pdata` span: single/multi-byte NOPs, `0xCC` padding, |
| `crates/rebyte/src/engines/binary/disasm/pdata_check.rs` | 238 | `fn` | `pdata_code_size` | `pub` | Returns the true executable code size of `address` from chained `.pdata` entries after |
| `crates/rebyte/src/engines/binary/disasm/pdata_check.rs` | 265 | `fn` | `code_size` | `pub` | The size of the code of the function at `address`, whose recorded size is `recorded`. |
| `crates/rebyte/src/engines/binary/disasm/pdata_check.rs` | 270 | `fn` | `code_size_bounded` | `pub` | Like [`code_size`], refusing to extend past a neighboring function starting at `next_fn_va`. |
| `crates/rebyte/src/engines/binary/disasm/region_skeleton.rs` | 20 | `enum` | `RegionKind` | `pub` | Structural role assigned to one macro-region of a large function. |
| `crates/rebyte/src/engines/binary/disasm/region_skeleton.rs` | 37 | `fn` | `label` | `pub` | Human-readable label shown in `# Region Decomposition Map`. |
| `crates/rebyte/src/engines/binary/disasm/region_skeleton.rs` | 51 | `struct` | `RegionSlice` | `pub` | One structural macro-region in a [`RegionPlan`]. |
| `crates/rebyte/src/engines/binary/disasm/region_skeleton.rs` | 72 | `struct` | `RegionPlan` | `pub` | Complete `3..=8`-region structural skeleton plan for one large function. |
| `crates/rebyte/src/engines/binary/disasm/region_skeleton.rs` | 80 | `fn` | `render_markdown` | `pub` | Renders `# Region Decomposition Map` plus a compact C++ `HOLE_0x<off>` skeleton outline. |
| `crates/rebyte/src/engines/binary/disasm/region_skeleton.rs` | 142 | `fn` | `deferred_holes` | `pub` | Returns the list of `HOLE_0x...` identifiers for regions after the initial prefix (`2..`). |
| `crates/rebyte/src/engines/binary/disasm/region_skeleton.rs` | 151 | `struct` | `InsnFact` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/region_skeleton.rs` | 162 | `fn` | `target_region_count` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/region_skeleton.rs` | 172 | `fn` | `clip_cue` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/region_skeleton.rs` | 181 | `fn` | `pick_pseudo_cue` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/region_skeleton.rs` | 206 | `fn` | `partition_regions` | `pub` | Partitions `(address, size)` into `3..=8` structural regions when `size >= REGION_SKELETON_MIN_BYTES`. |
| `crates/rebyte/src/engines/binary/disasm/region_skeleton.rs` | 216 | `fn` | `partition_regions_with_min` | `pub` | Like [`partition_regions`], with an explicit minimum byte threshold (used by unit tests). |
| `crates/rebyte/src/engines/binary/disasm/region_skeleton.rs` | 366 | `fn` | `select_region_cuts` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/region_skeleton.rs` | 408 | `fn` | `summarize_region` | `private` |  |
| `crates/rebyte/src/engines/binary/disasm/region_skeleton.rs` | 480 | `fn` | `build_region_skeleton_map` | `pub` | Renders `# Region Decomposition Map` for `(address, size)` when `size >= REGION_SKELETON_MIN_BYTES`. |
| `crates/rebyte/src/engines/binary/disasm/seed_constants.rs` | 13 | `struct` | `StartsAndSeedConstants` | `pub` | Instruction offsets together with the function's immediates, float constants, |
| `crates/rebyte/src/engines/binary/disasm/seed_constants.rs` | 20 | `fn` | `starts_and_seed_constants_from_insns` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/disasm/seed_constants.rs` | 44 | `fn` | `starts_and_seed_constants` | `pub` | Computes instruction offsets and seed constants for `[address, address + size)` in one pass. |
| `crates/rebyte/src/engines/binary/disasm/seed_constants.rs` | 58 | `fn` | `collect_seed_constants_insn` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/disasm/seed_constants.rs` | 125 | `fn` | `object_field_offsets_from_insns` | `pub(super)` | The 8-byte-aligned offsets of the object fields the function touches: the displacements of |
| `crates/rebyte/src/engines/binary/disasm/ways.rs` | 12 | `struct` | `Ways` | `pub` | The instructions of one function and where control can come to each of them from. |
| `crates/rebyte/src/engines/binary/disasm/ways.rs` | 27 | `fn` | `of` | `pub` | Decodes the function at `address`. `None` when its bytes do not decode as instructions |
| `crates/rebyte/src/engines/binary/disasm/ways.rs` | 84 | `fn` | `to` | `pub` | The addresses of the instructions from which the instruction at `target` can be reached, |
| `crates/rebyte/src/engines/binary/object_file/coff_writer.rs` | 22 | `fn` | `write_coff` | `pub` | Serializes `sections` and `symbols` into a valid Win64 AMD64 COFF `.obj` byte buffer. |
| `crates/rebyte/src/engines/binary/object_file/coff_writer.rs` | 157 | `fn` | `build_orig_function_coff` | `pub` | Builds a standalone Win64 COFF `.obj` representing the original game function at |
| `crates/rebyte/src/engines/binary/object_file/index.rs` | 10 | `struct` | `SectionJumpTables` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/object_file/index.rs` | 15 | `struct` | `ObjectIndex` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/object_file/index.rs` | 28 | `struct` | `ObjectCache` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/object_file/index.rs` | 34 | `fn` | `fmt` | `private` |  |
| `crates/rebyte/src/engines/binary/object_file/index.rs` | 40 | `fn` | `build` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/object_file/index.rs` | 111 | `fn` | `jump_tables_for` | `pub(super)` |  |
| `crates/rebyte/src/engines/binary/object_file/index.rs` | 130 | `fn` | `compute_jump_tables` | `private` |  |
| `crates/rebyte/src/engines/binary/object_file/index.rs` | 204 | `fn` | `next_after` | `pub(super)` | Returns the smallest element strictly greater than `value` in a sorted slice. |
| `crates/rebyte/src/engines/binary/object_file/index.rs` | 209 | `fn` | `index_fun_addrs` | `private` |  |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 22 | `fn` | `rel32_trailing` | `pub` | AMD64 relocations relative to the end of the field, and the bytes following the field. |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 36 | `struct` | `Reloc` | `pub` | One relocation: where in the section, which symbol, what kind. |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 44 | `struct` | `Section` | `pub` | One section of the object. |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 53 | `struct` | `Symbol` | `pub` | One symbol of the object. |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 63 | `struct` | `ObjectFile` | `pub` | The parsed object: sections and symbols (with `None` for auxiliary slots). |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 71 | `fn` | `trim_x64_padding` | `pub` | Strips trailing x86-64 alignment padding (`0xCC`, `0x90`, and standard multi-byte NOPs |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 112 | `fn` | `class_scope` | `private` | The class a decorated MSVC function name belongs to: `ShipEPE` for |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 129 | `fn` | `is_adjustor_thunk` | `private` | Whether a decorated MSVC name is the compiler's adjustor thunk of a virtual method |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 143 | `fn` | `primary_fun_address` | `pub` | Extracts the primary `FUN_14...` address when `name` directly denotes a `FUN_14...` function |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 165 | `fn` | `address_of_name` | `pub` | The game address a name carries (`FUN_`, `DAT_`, `PTR_` and the address), if any. |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 185 | `fn` | `new` | `pub` | Constructs an [`ObjectFile`] from explicit sections and symbol slots. |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 194 | `fn` | `load` | `pub` | Reads and parses an object file. |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 203 | `fn` | `from_bytes` | `pub` | Parses object bytes: sections, relocations, symbols. |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 287 | `fn` | `index` | `private` |  |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 291 | `fn` | `cached_codeview` | `pub(crate)` |  |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 296 | `fn` | `functions` | `pub` | Every function the object defines, as (symbol, section) indexes. |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 302 | `fn` | `function` | `pub` | The function for a game address: by its decorated name when one is given, else by |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 313 | `fn` | `all_functions` | `pub` | Every external or static function defined in a code section (for library `.lib` |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 334 | `fn` | `conflicting_fun_overloads` | `pub` | Detects same-TU C++ overload clashes where one `FUN_<addr>` game address is **defined** in |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 393 | `fn` | `function_by_symbol` | `pub` | Finds an external or static function by its exact COFF symbol name. |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 406 | `fn` | `section_jump_tables` | `pub` | Identifies MSVC inline `switch` jump tables placed at the tail of a code section: |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 415 | `fn` | `code_of_any` | `pub` | A function's bytes using `all_functions()` boundaries (and stopping before any |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 436 | `fn` | `code_of` | `pub` | A function's bytes without the padding that follows it. |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 455 | `fn` | `u16_at` | `private` |  |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 462 | `fn` | `i16_at` | `private` |  |
| `crates/rebyte/src/engines/binary/object_file/mod.rs` | 466 | `fn` | `u32_at` | `private` |  |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 21 | `struct` | `Section` | `pub` | One section of the executable. |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 37 | `struct` | `OrigCaches` | `private` |  |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 46 | `fn` | `fmt` | `private` |  |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 53 | `struct` | `OrigImage` | `pub` | The original executable's bytes with its section table. |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 64 | `fn` | `load` | `pub` | Reads and parses an executable file using the active project manifest's preferred image base. |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 69 | `fn` | `load_with_base` | `pub` | Reads and parses an executable file using an explicit `image_base`. |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 78 | `fn` | `load_cached` | `pub` | Reads and parses an executable file once per process, sharing it via `Arc`. |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 83 | `fn` | `load_cached_with_base` | `pub` | Reads and parses an executable file once per `(canonical_path, image_base)`, sharing via `Arc`. |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 104 | `fn` | `from_bytes` | `pub` | Parses executable bytes, reading PE32+ `OptionalHeader.ImageBase` when present and falling |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 120 | `fn` | `from_bytes_with_base` | `pub` | Parses executable bytes using an explicit preferred `image_base`. |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 151 | `fn` | `image_base` | `pub` | Preferred load address of this PE image. |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 156 | `fn` | `exception_directory` | `pub` | Returns `(virtual_address, size)` of the PE32+ Exception Directory (`.pdata`), if present. |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 174 | `fn` | `directory` | `private` | `(virtual_address, size)` of data directory `index` of a PE32+ header, if it has one. |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 189 | `fn` | `relocated_cells` | `private` | Addresses of the cells the relocation table (data directory 5) names, in rising order. |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 219 | `fn` | `loader_writes` | `private` | Whether the loader writes any of the `size` bytes at `address`: an imported address |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 235 | `fn` | `constant_u32` | `pub` | The four bytes at `address`, when nothing changes them once the program runs: bytes |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 244 | `fn` | `id` | `pub` | Monotonic process-unique identifier for this loaded image, preserved across clones. |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 249 | `fn` | `section_of` | `pub` | The section holding an address, if any. |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 256 | `fn` | `section_raw_slice` | `pub` | The raw in-file bytes of `section` (without trailing zero padding). |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 268 | `fn` | `slice_at` | `pub` | Zero-copy slice of raw file bytes at `address` when `[address, address + size)` lies |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 282 | `fn` | `bytes_eq` | `pub` | Returns `true` iff reading `expected.len()` bytes at `address` equals `expected` |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 302 | `fn` | `read_into` | `pub` | Reads file bytes at `address` into `out`, zeroing any bytes outside the file. |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 321 | `fn` | `read` | `pub` | The bytes the file holds at an address; zeros where the file holds none. |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 328 | `fn` | `find_readonly` | `pub` | An address in a read-only section holding `blob`, for a literal the compiler emitted. |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 382 | `fn` | `cached_leaf_preserved` | `pub(crate)` |  |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 391 | `fn` | `cache_leaf_preserved` | `pub(crate)` |  |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 399 | `fn` | `cached_orig_analysis` | `pub(crate)` |  |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 412 | `fn` | `cache_orig_analysis` | `pub(crate)` |  |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 428 | `fn` | `u16_at` | `private` |  |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 435 | `fn` | `u32_at` | `private` |  |
| `crates/rebyte/src/engines/binary/orig_image/mod.rs` | 442 | `fn` | `u64_opt` | `private` |  |
| `crates/rebyte/src/engines/binary/recomp_link/mod.rs` | 25 | `struct` | `Vftable` | `pub` | One game vftable: its address and slot targets. |
| `crates/rebyte/src/engines/binary/recomp_link/mod.rs` | 32 | `trait` | `VftableLookup` | `pub` | Read-only lookup of game vftables by class name, injected by callers so |
| `crates/rebyte/src/engines/binary/recomp_link/mod.rs` | 38 | `struct` | `NoVftables` | `pub` | Empty [`VftableLookup`] for unit tests and contexts without a Ghidra database. |
| `crates/rebyte/src/engines/binary/recomp_link/mod.rs` | 41 | `fn` | `vftables_for_class` | `private` |  |
| `crates/rebyte/src/engines/binary/recomp_link/mod.rs` | 48 | `struct` | `LinkedRecomp` | `pub` | Recompiled linked function: where it starts and what to map. |
| `crates/rebyte/src/engines/binary/recomp_link/mod.rs` | 58 | `struct` | `RecompLinker` | `private` |  |
| `crates/rebyte/src/engines/binary/recomp_link/mod.rs` | 75 | `fn` | `link` | `pub` | Places the target function and everything it reaches, relocating as it goes. |
| `crates/rebyte/src/engines/binary/recomp_link/mod.rs` | 132 | `fn` | `place` | `private` |  |
| `crates/rebyte/src/engines/binary/recomp_link/mod.rs` | 159 | `fn` | `address_of` | `private` |  |
| `crates/rebyte/src/engines/binary/recomp_link/mod.rs` | 225 | `fn` | `vftable` | `private` |  |
| `crates/rebyte/src/engines/binary/recomp_link/mod.rs` | 292 | `fn` | `relocated` | `private` |  |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 13 | `enum` | `SlotKind` | `pub` | How a value travels: an integer or pointer, a float, or an aggregate passed by hidden pointer. |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 23 | `struct` | `Slot` | `pub` | One argument or result slot: its kind and width in bits. |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 30 | `struct` | `Signature` | `pub` | A function's shape: its result and its argument slots. |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 45 | `fn` | `split_parameters` | `private` | Splits a parameter list on top-level commas. |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 67 | `fn` | `strip_qualifiers` | `private` | Strips `const`, `volatile` and `__ptr64` wherever word boundaries allow. |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 86 | `fn` | `is_word` | `private` |  |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 101 | `struct` | `ObjectSizes` | `pub` | The object types of a compiled unit by name: the size of each in bytes, and whether it has |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 106 | `fn` | `note` | `pub` | Notes a complete type of `size` bytes; a size of zero stands for one that is not known. |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 120 | `fn` | `smaller` | `private` | The size of the type `text` names and whether it has virtual functions, when the type is |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 126 | `fn` | `by_value` | `private` | The most bytes a callee writes to an object of type `text` it got or returns by value. |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 133 | `fn` | `by_address` | `private` | Whether a callee gets or returns an object of type `text` by value as the address of |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 139 | `fn` | `behind_pointer` | `private` | The most bytes a callee writes through a pointer or reference to type `text`. |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 150 | `fn` | `one_object_by_address` | `pub` | Whether an object of the struct, class or union `name`, of `size` bytes, that a callee gets |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 156 | `fn` | `type_key` | `private` | A type's name as a declaration and a type record both spell it: without `class`, `struct`, |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 182 | `fn` | `pointee_stack_write_cap` | `pub` | Maximum bytes a stubbed callee should write through a stack-pointing argument of |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 186 | `fn` | `pointee_stack_write_cap_stripped` | `private` |  |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 203 | `fn` | `class_of` | `private` | The class a member function's qualified name `name` belongs to: what stands before its last |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 218 | `fn` | `classify` | `private` | How a value of a C++ type travels. |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 222 | `fn` | `classify_stripped` | `private` |  |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 271 | `fn` | `parse` | `pub` | Parses an undecorated declaration, or `None` when it is not a `__cdecl` function. |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 277 | `fn` | `parse_sized` | `pub` | The same, with the write through each slot bounded by the object its type names, where |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 370 | `fn` | `is_member` | `pub` | Whether slot 0 is the implicit `this` pointer of a non-static member function. |
| `crates/rebyte/src/engines/binary/signature/mod.rs` | 383 | `fn` | `param_labels` | `pub` | Human-readable role/type labels aligned 1-to-1 with [`Self::slots`]. |
