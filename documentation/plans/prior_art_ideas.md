# Ideas From Other Projects

**Status:** live

Ideas worth taking from eleven outside projects, compared against this tool. Nothing here is scheduled. Each idea names its source, why it matters here, and the one small test to run before committing to it. Ideas that have since been built are listed under [Already Present Here](#already-present-here); the remaining ones keep their original numbers.

The first round covered five projects (ideas 1 to 9). The second round covered six more and is in [Second Round](#second-round).

## Projects Analysed

| Project | What it is | Analysed at |
|---|---|---|
| [reccmp](https://github.com/isledecomp/reccmp) | Comparison toolkit from the LEGO Island rebuild. Compares a rebuilt binary with the original, function by function. 32-bit and 16-bit only. | `2e66cc11` |
| [fnv_decomp](https://github.com/momusdigital/fnv_decomp) | Byte-identical rebuild of Fallout: New Vegas (32-bit, Visual C++ 2005/2008). | `2b07cb3e` |
| [rea](https://github.com/morluto/rea) | Tool that lets a coding agent investigate software without source, driving Ghidra, Hopper or IDA. | `46b73f5b8` |
| [TraceAnalysis](https://github.com/NationalSecurityAgency/TraceAnalysis) | NSA tools for recording a program's execution and analysing the recording. | `be98fca` |
| [ghidra-lisa](https://github.com/NationalSecurityAgency/ghidra-lisa) | NSA Ghidra extension that proves properties of values without running code. | `5138c71` |
| [botw](https://github.com/zeldaret/botw) | Rebuild of Zelda: Breath of the Wild (Switch, 64-bit ARM, Clang). 113,491 functions tracked, 32,538 matching. | `4b2694e2` |
| [decomp.me](https://github.com/decompme/decomp.me) | Website where people compile one function and see a scored diff against the original. | `b071de3c` |
| [decomp.anything](https://github.com/giveen/decomp.anything) | Agent-driven matching tool. Claims 64-bit Windows support; it was only tested with MinGW. | `a37f31b` |
| [scarface_decomp](https://github.com/scarface-decomp/scarface_decomp) | Rebuild of Scarface (2006, Visual C++ 7.1), built for coding agents. 10,326 functions verified. | `dd4e326d` |
| [CMR2Decomp](https://github.com/pablocpas/CMR2Decomp) | Rebuild of Colin McRae Rally 2.0 (2000, Visual C++ 6), verified with `reccmp`. 2,926 of 3,364 functions exact. | `47667cb` |
| [starcraft-match](https://github.com/nicodlz/starcraft-match) | Research rebuild of StarCraft: Brood War 1.16.1. 552 exact functions. | `f1a67a4` |

Local clones: `/run/media/system/Main_storage/Projects/decomp_compare/`.

## What Sets This Tool Apart

None of the eleven has all of these:

- **Behaviour as an acceptance level.** A function that is not byte-identical can still be accepted after about 5,000 seeded emulator runs agree, with instruction coverage tracked. Every other project accepts bytes only. `reccmp` adds a text heuristic over the assembly. `CMR2Decomp` and `starcraft-match` also run emulator tests, but written by hand per function and only as extra evidence.
- **64-bit Windows.** The Windows projects compare 32-bit code. `botw` is 64-bit ARM. `decomp.anything` handles some 64-bit Windows code but ignores unwind data and was never tested with a Microsoft compiler.
- **A state for every function.** All 68,013 functions are tracked, including unfinished ones.
- **A self-test of the checker** with planted bugs.
- **Source generation in the tool itself:** pattern generator, model loop, interactive agent.

## Ideas, Most Valuable First

### 3. Check more than function code

- **Source:** `reccmp` (vtables slot by slot, global data member by member, exports, stack layout) and `fnv_decomp` (exception-handling code).
- **Idea:** verify vtables, global data and the 64-bit unwind and exception data, in addition to function bytes.
- **Why:** the emulator fills memory with seeded values, so it never tests a global's real initial contents. A search of the analysis and checker code found no comparison of vtables, global data or unwind data.
- **Test first:** read the comparer fully to confirm the gap, then compare the vtables of one rebuilt class against the game's.

### 4. A check that needs no game binary

- **Source:** `fnv_decomp`, `tools/compare_builds.py`.
- **Idea:** build the main branch and the change, then compare a fingerprint of every compiled function. Rebuild only what the include graph says is affected.
- **Why:** it proves a rename or refactor changes no compiled code, in CI, without the executable. That makes the naming pass safe.
- **Test first:** fingerprint one unit before and after renaming one function.

### 5. Trace a difference back to its cause

- **Source:** `TraceAnalysis`, dynamic dataflow (`docs/src/dataflow.md`).
- **Idea:** when the original and the rebuild disagree, follow the wrong value backwards on the failing seed to the input or memory read that fed it.
- **Why:** today the model is told where the two runs split. This tells it why.
- **Half built:** the emulator already has a backward slicer (`engines/emulator/fast_vm/runtime/dataflow.rs`), used only by the switch-case coverage search. What is missing is running it on a failing seed and putting the result into the retry feedback.
- **Test first:** one function with a known difference.

### 6. Measure the accuracy of automated names

- **Source:** `fnv_decomp` (`PDB_NAMES.md`) measured 1,929 of 1,931 correct before applying 29,265 renames.
- **Built:** names as data, with six provenance tiers, shown in prompts as comments (`engines/ghidra_data/names_as_data.rs`).
- **Missing:** a held-out accuracy measurement per tier before any tier is trusted for the source rename.
- **Test first:** hand-check ten names from the least certain tier.

### 7. Borrow names from a build that has symbols

- **Source:** `fnv_decomp` linked 37,460 of 68,657 addresses to names from two Xbox 360 debug builds.
- **Idea:** find another build of the game that carries symbols and transfer names by shared strings, vtable shape and call graph.
- **Open question:** whether the Linux dedicated server binary carries symbols. Checking it with `nm` and `readelf` would settle that.

### 8. A report against a saved baseline

- **Source:** `reccmp`.
- **Idea:** compare each run with a saved earlier run and sort every function into New, Increased, Decreased or Dropped. Fail the build on Decreased; `reccmp` only prints it.
- **Why:** regressions become visible between any two commits.

### 9. Smaller ideas

| Idea | Source | Note |
|---|---|---|
| A cheap static filter before emulation: register rename, operand swap | `reccmp` "effective match" | Useful as feedback text for the model. Not a verdict. |
| A graded diff with names in place of addresses | `reccmp` | Check first what the instruction diff already shows. |
| Auto-detect compiler-made entities: exception data, import thunks, startup arrays | `reccmp` | So their addresses resolve to names. |
| Best result of several builds, to absorb compiler noise | `reccmp` | Only matters if build output varies. |
| Value-range analysis as evidence that a branch is never taken | `ghidra-lisa` | Could support waivers. Speculative; the extension is interactive only. |
| Lift machine code to Ghidra's intermediate form from Rust | `TraceAnalysis`, `ghidra-lifter` | Shows part of Ghidra can be linked into a Rust tool. Needs `unsafe` and a C++ build. No evidence it beats the emulator. |

## Second Round

Ideas from `botw`, `decomp.me`, `decomp.anything`, `scarface_decomp`, `CMR2Decomp` and `starcraft-match` that are not covered above. Most valuable first.

### 10. Run the compiler with wibo instead of Wine

- **Source:** `decomp.me` runs all its Microsoft compilers this way; `scarface_decomp` reports about 0.5 seconds per compile with it; `decomp.anything` pins it.
- **Idea:** wibo is a small loader that runs a Windows command-line program directly, with no Wine prefix and no `wineserver`.
- **Why:** the resource measurement found every compile queues through one single-threaded `wineserver`. Removing it attacks a measured bottleneck.
- **Unknown:** those projects run Visual C++ 4 to 8. Whether wibo can run the 14.43 compiler is not known.
- **Test first:** compile one unit both ways. The object file must be byte-identical; then compare wall time.

### 11. A catalogue of what this compiler does, mined from your own attempts

- **Source:** `CMR2Decomp` keeps about 150 lines of compiler behaviour in its agent file; `scarface_decomp` keeps about 20 facts, each confirmed by compiling variants.
- **Idea:** collect rules of the form "to get the compiler to emit X, write Y", harvested from pairs of a failed attempt and the accepted source for the same function, and feed them into every prompt.
- **Why:** nothing public exists for a current 64-bit Microsoft compiler, so this catalogue would be the first. Hints exist today only as hand-written cases in the pre-compile lint.
- **Test first:** mine ten accepted functions that needed several attempts and see whether a reusable rule falls out.

### 15. Rank open work by expected yield

- **Source:** `scarface_decomp` ranks by features such as number of field offsets, calls and branches; `decomp.anything` ranks by how many clones a function has; `botw` requires a class and most of its fields to be named first.
- **Idea:** order the work list by what a solved function unlocks and how likely it is to pass, not by size alone.
- **Why:** with the call graph, states and clone data in one database, this is a query.

### 16. Classify why a function does not match

- **Source:** `CMR2Decomp`, `classify_pending.py`: register-only, reordered, same length, longer, shorter.
- **Idea:** label each failed attempt and route it. Register-only and reordered go straight to the emulator. "Shorter" means the source is missing code and goes back to the model with that message.
- **Why:** cheaper routing and sharper feedback than a raw diff. `decomp.anything` adds source-level causes such as "a struct field is a different size".

### 17. Mark compiler-coaxing code so it can be stripped

- **Source:** `botw` fences such code in one macro (25 uses).
- **Idea:** wrap code that exists only to make the compiler emit the right instructions in a named marker.
- **Why:** the Rust port and human readers can remove it, and it can be counted.

### 18. Smaller ideas

| Idea | Source | Note |
|---|---|---|
| Patience that depends on function size, and a stuck flag when several agents fail on the same function | `decomp.anything` | Compare with the existing stop rules first. |
| A required note when giving up on a function, shown to the next attempt | `decomp.anything`, `scarface_decomp` | Check whether parked functions already carry one. |
| Reject model-written code that uses `goto`, inline assembly or a lookup table where a `switch` belongs | `botw` | A matching but unnatural source is a rewrite signal. |
| Function-order check against a saved baseline | `botw` | Address order reveals original file boundaries; could validate the unit split. |
| Delta patches that turn a newer game executable back into the pinned build | `botw` | Useful when Steam updates the game on another machine. |
| Bounded admission: workers plus a small queue, and a slot is freed even if the requester died | `decomp.me` | Check against the app's scheduler. |
| A one-function bundle: target object, current object, source, context, metadata | `decomp.me` | For handing one function to another person or agent. |
| Names from code shape and from log strings used by exactly one function | `scarface_decomp` | Belongs with ideas 6 and 7. |
| Library names from another product built with the same toolchain | `scarface_decomp` | Belongs with idea 7. |
| Compare the order of memory accesses and the registers a function must preserve | `starcraft-match` | Check what the emulator comparison already covers. |
| A source permuter that only makes behaviour-safe edits | `CMR2Decomp` | Low value here: register-only differences are accepted through the emulator. |
| CI fails when more tests are skipped than a named baseline, and also when fewer are | `decomp.anything` | Keeps skipped gates visible. |

## Facts About The Game Executable

Read from the executable's build-tool record (the Rich header) while reviewing the second round:

- **No link-time optimisation.** 1,325 objects come from compiler build 34808 (MSVC 14.43) as ordinary C++ objects. There are no link-time or profile-guided entries. `botw` avoided a newer game build and `scarface_decomp` cannot match some functions for exactly that reason, so this is good news for per-function matching. The product-ID meanings are from the standard table as remembered, not cross-checked.
- **Library code was built with other compiler versions.** Several hundred objects carry other build numbers (for example 27412, 31114 and 34321). Byte-identical matching of that code may need the matching compiler version per library. `fnv_decomp` records a compiler per unit for the same reason.

## Already Present Here

Other projects' reports listed these as top ideas; this tool already does them.

- **Relocation targets are verified, not masked.** Every relocation must resolve to the address the game uses. `botw` and `decomp.anything` both let some references through unchecked.
- **Clone propagation.** `scarface_decomp` ("look-alikes", about 4,600 functions) and `decomp.anything` ("twins") reuse a solved function's source for every function with the same code. The pattern generator's clone step already does this and verifies each result.
- **Class sizes and field offsets asserted at compile time** (25,246 static assertions in the engine headers).
- **The previous attempt and the reason it failed are given to the model.**
- **Verdicts are keyed to a hash of the checker's own source.**
- **Inputs and toolchain pinned by hash.**
- **Compiler flags recorded per function.**
- **Both sides decompiled** (was idea 1). Kuna decompiles our compiled `.obj` and the diff against the original's pseudo-C goes into the retry prompt (`engines/kuna/obj_diff.rs`).
- **Known types fed back into the decompiler** (was idea 2). Verified class fields and callee prototypes reach Kuna as `--assert` files, cached per assertion hash (`engines/kuna/assertions.rs`).
- **Dependents rebuilt on a shared-header edit** (was idea 12). A header edit is rejected if a dependent unit no longer compiles (`systems/model_loop/state/header_coordinator.rs`); it checks the build, not bytes or behaviour.
- **Retry after a generator or checker change** (was idea 13). Open, `review` and `parked` rows carry generator and checker digests and are flagged for retry when either changes (`systems/call_graph/queue.rs`, `rebyte graph requeue`).
- **Function boundaries cross-checked against `.pdata`** (was idea 14), shown as a warning in the prompt (`engines/binary/disasm/pdata_check.rs`).
- **Function names as data** (was idea 19). Names from vtables, script commands, strings and RTTI appear in prompts as comments; the code keeps `FUN_14…` names (Law 6).

## Vocabulary From The Field

Terms other tools and models already know, for the naming pass:

| Term | Meaning |
|---|---|
| orig / recomp | The original binary and the rebuilt one |
| entity | Any tracked item: function, global, vtable, string |
| match | An entity paired on both sides |
| effective match | Differs only in ways that do not change behaviour |
| stub | Not implemented yet, not compared |
| synthetic | Generated by the compiler |
| library | Third-party function |
| folded | Two functions merged at one address by the linker |

## Decided Against

- **Paid or cloud decompilers** (IDA Pro, Binary Ninja headless). The cheap IDA tiers run the decompiler in the vendor's cloud.
- **MCP as the integration layer.** Tools are driven as subprocesses or through the app's own socket.
- **Adopting `rea`, `TraceAnalysis` or `ghidra-lisa` as dependencies.** Only their ideas are taken.
