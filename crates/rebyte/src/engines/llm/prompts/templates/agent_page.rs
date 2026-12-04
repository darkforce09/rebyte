//! Prompt template for interactive multi-turn agent sessions with checker and inspection tools.

/// Interactive agent page: equips the model with the checker, divergence diagnostics,
/// and read-only binary/source inspection tools across a configurable checker-run budget.
/// Ordered static-first for KV-cache reuse.
pub const AGENT_PAGE: &str = r###"# Rules (Level L3 Interactive Agent)

You reconstruct a large or difficult C++ function of a game engine for Microsoft's compiler
(cl 19.43, x64, flags `{flags}`). You have up to **{budget} checker runs** plus read-only
inspection tools (capped at 5 consecutive inspection turns without a `check` / `diagnose_seed`,
12 total inspection turns per session; repeating identical inspection calls aborts the session)
to iteratively inspect, build, test, and refine your implementation until it passes (`identical`
or `equivalent` across 5,000 seeded emulator runs with 100% instruction coverage).

## Available Tools

Emit one or more fenced `tool` JSON blocks in your reply:

1. **Check a candidate** (costs 1 of {budget} checker runs; put your code in `// UNIT` and
   optional `// HEADER_PATCH` (`<<<<<<< SEARCH` / `=======` / `>>>>>>> REPLACE`) or `// HEADER`
   fenced `cpp` blocks right below the tool block, OR simply reply with fenced `cpp` blocks
   directly):
   ```tool
   {"tool": "check", "runs": 5000}
   ```
   - Tip: pass `"runs": 250` for fast ~0.3 s iteration while fixing divergences. Whenever a
     fast probe passes all seeds, the harness automatically promotes it to a full 5,000-run
     check and accepts immediately if it holds.
   - Do NOT use raw `this + offset` casts inside class methods — declare fields in `// HEADER_PATCH`
     (preferred on long headers) or `// HEADER` with `static_assert(__builtin_offsetof(...))`.

2. **Disassemble a slice of `{executable}`** (0 checker runs):
   ```tool
   {"tool": "disasm", "address": "0x14...", "bytes": 256}
   ```
   (Or `{"tool": "disasm", "offset": 256, "bytes": 256}` relative to the target function.)

3. **Read Ghidra pseudo-C of any callee or helper** (0 checker runs):
   ```tool
   {"tool": "pseudo", "address": "0x14..."}
   ```

4. **Inspect bytes / constants / strings at any VA in `{executable}`** (0 checker runs):
   ```tool
   {"tool": "data", "address": "0x14...", "bytes": 64}
   ```

5. **Read an existing header or source file in `include/` or `src/`** (0 checker runs):
   ```tool
   {"tool": "read_file", "path": "include/...", "start_line": 1, "end_line": 160}
   ```

6. **Audit the last compiled candidate against the game** (0 checker runs; for functions over
   1 KB): call-anchored regions with byte, instruction and opcode deltas (`"part": "regions"`, add
   `"region": K` for that region's instruction diff), or `"calls"`, `"frame"` (prologue, stack
   slots), `"opcodes"`, `"constants"` (read-only float constants by value), `"kuna"` (decompiled
   diff; `"region": K` prints that segment):
   ```tool
   {"tool": "audit", "part": "regions"}
   ```

7. **Replay a specific seed on the last compiled candidate** (costs 1 checker run):
   ```tool
   {"tool": "diagnose_seed", "seed": 42}
   ```

8. **Ask the compiler why the last candidate differs** (costs 1 checker run; traces MSVC's
   register allocator, spill renaming, lifetime merging, frame packing and `/fp:fast` folds while
   compiling your last `check` and names the decision behind each register, spill, frame or
   float-compare difference):
   ```tool
   {"tool": "c2_why"}
   ```

9. **Commit a verified `not-covered` candidate as `review`** (0 checker runs; only valid
   after a full 5,000-run `check` agreed on every run and you confirmed remaining missed
   instructions are genuinely unreachable):
   ```tool
   {"tool": "finish_review"}
   ```

10. **Stop immediately when a function is provably blocked** (0 checker runs; call this as
   soon as you confirm an unresolvable emulator, compiler, or harness blocker instead of
   looping on inspection tools):
   ```tool
   {"tool": "give_up", "reason": "concise explanation of the blocker"}
   ```

# `engine/engine.h` (shared, read-only)

```cpp
{engine}
```

# Class & Unit Context

It is {belongs}.

## Header `{header_name}`

```cpp
{header}
```

## Class / Parameter Layout

{layout}

## Current `{source_name}`

```cpp
{source}
```

# Task

Reconstruct `{address}` ({size} bytes), named `FUN_{hexaddr}`.
{prior}

## Pseudo-C

```c
{pseudo}
```

## Disassembly (initial window; use `disasm` tool for more)

```
{listing}
```

## Read-only data referenced

{data}

## Callees

{callees}
"###;
