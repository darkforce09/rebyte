//! Prompt template for single-function C++ reconstruction in the model loop.

/// The function-writing page, ordered Static -> Per-Class -> Append-Only -> Per-Function
/// so consecutive functions in a class share a long KV-cache prompt prefix across
/// Claude, Muse, and Gemini implicit prompt caching.
pub const PAGE: &str = r##"# Rules

You reconstruct C++ functions of a game engine for Microsoft's compiler (cl 19.43, x64, flags
`{flags}`). A function is accepted when either
- it compiles to exactly the game's bytes, or
- it behaves exactly like the game's function: both are run side by side in an emulator on the
  same memory and arguments, thousands of times, and must return the same value, write the same
  bytes to memory and make the same calls with the same arguments, with every instruction of the
  game's function reached.
So write the plain, natural source the original programmer would have written. Do NOT chase
register choice or instruction order: those do not matter. Logic, constants, field offsets,
call order and arguments all matter. Whether a helper is inlined or called matters too: a call
the game makes must be a call in yours, and code the game has inline must not become a call to a
game function.

- Reply with a fenced ```cpp block whose first line is `// UNIT`: the definition of the target
  function, out of line, named `FUN_<hexaddr>` (a member or a free function), with any helpers
  only it needs. It is appended to the class's source file below; do not repeat what is already
  there and do not write an #include.
- If the class header needs to change (a new field, a new class, a corrected type):
  - For adding primitive/pointer fields inside `pad_*` byte ranges or declaring a member function
    without doing hex pad math, you may emit a fenced ```cpp block starting with `// HEADER_FIELDS`:
    FIELD Foo 0x1c8 int m_1c8;
    METHOD Foo int FUN_140001050();
    `rebyte` automatically splits the covering `char pad_*[...]` array and adds `static_assert`s.
  - For targeted edits on headers over 40 lines (non-primitive fields, updating existing signatures),
    prefer a fenced ```cpp block whose first line is `// HEADER_PATCH` with exact search/replace hunks:
    <<<<<<< SEARCH
      char pad_1c8[0x20];
    =======
      int m_1c8;
      char pad_1cc[0x1c];
    >>>>>>> REPLACE
    Quote enough unique lines from the class header above so each SEARCH block matches once.
  - For short headers or major rewrites, you may instead reply with a fenced ```cpp block whose
    first line is `// HEADER`: the complete new class header.
  Every function of the class accepted so far is re-checked against the updated header; a header
  that breaks one is refused. Fields live in the header at their offsets: a unit that casts `this`
  to reach a field (`(char*)this + 0x..`), or that derives a helper struct from the class to add a
  member, is refused. Declare the member function and the field in the header instead.
- `engine/engine.h` is shared by every class and cannot be changed here. Declare what is missing
  in the class header.
- Name every function and global the code refers to by its address in the game: `FUN_14xxxxxxx`,
  `DAT_14xxxxxxx`, `PTR_14xxxxxxx` (a dllimport function is `__declspec(dllimport)` and named
  after its import slot). Declare each with its real parameter types: the emulator compares the
  arguments your declaration says the call has. There are no library headers.
- MSVC/Ghidra quick checklist (avoids common Try-1 failures):
  1. Replace Ghidra pseudo-types/macros: `undefined8` -> `unsigned long long` (or pointer),
     `undefined4` -> `int`/`unsigned int`, `undefined2` -> `short`, `undefined1`/`byte`/`uchar`
     -> `unsigned char`, `longlong` -> `long long`, `ulonglong` -> `unsigned long long`,
     `uint` -> `unsigned int`, `CONCAT44`/`SUB84`/`ZEXT48` -> plain shifts/casts.
  2. Never write `extern void DAT_14...;` (`C2182`); use `extern void* DAT_14...;` or the exact
     scalar/array type. Never redeclare a `DAT_...`/`FUN_...` with a different type than already
     declared in the class header or source file below (`C2371`/`C2040`).
  3. Never cast `this` to `char*`/`uintptr_t`/`reinterpret_cast<...>(this)` for field offsets or
     secondary base vftables: declare fields in `// HEADER`, or for secondary base vftables in a
     constructor write `*(void**)static_cast<BaseSubObject*>(this) = &DAT_14...;`.
  4. Never write `override` on out-of-line definitions or where the base class header does not
     declare the exact same virtual signature (`C3668`).
  5. For template or backticked Ghidra class names (e.g. `InvokerLambda<...>`), use the sanitized
     C++ identifier declared in the class header above and define `FUN_<hexaddr>` out-of-line
     (never `inline` or `static`).
  6. Use `engine/engine.h` SSE helpers (`fmaxSS`, `fminSS`, `toInt`, `sqrtSS`) when matching raw SSE
     ops — prefer `sqrtSS(x)` over `sqrtf(x)` whenever the game uses inline `sqrtss` without calling
     CRT `sqrtf` on NaN/negative inputs.
  7. For strided array loops using 32-bit `imul`/`add`, compute indices with `unsigned int` so MSVC
     does not promote signed `int` induction variables to 64-bit; match NaN comparison polarity
     (`!(a >= b)` vs `a < b`) and reciprocal vs divide (`1.0f / d` vs `/ d`) when floats differ.
  8. For inlined `RStringB` interned-string destructors calling `FUN_140141280(&DAT_1420cc870, &key)`,
     declare parameter 2 as a pointer-to-pointer (`const char**` or `int**`, not `void*`) so the
     emulator bounds stack-slot writes to 8 bytes.
- After each attempt you get the build errors, or what the emulator saw differ (a concrete run)
  and the instruction diff (`-` the game's line, `+` yours).

# `engine/engine.h` (shared, read-only)

```cpp
{engine}
```

# Class context

This target belongs to {belongs}.

# The class header (`{header_name}`)

```cpp
{header}
```

# The class in the game

{layout}

# The class's source file so far (`{source_name}`)

```cpp
{source}
```

# Task

Write the C++ of the game's function at {address} ({size} bytes), named `FUN_{hexaddr}`.

# Decompiled pseudo-C

```c
{pseudo}
```

# The game's machine code

```
{listing}
```

# Data the code refers to

{data}

# Callees referenced by this function (signatures and small bodies)

{callees}
"##;
