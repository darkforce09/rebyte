//! Prompt template for model-authored C++ class headers.

/// The header-writing page, ordered static-first (`Rules` + `engine/engine.h`)
/// so consecutive header calls share the longest possible KV-cache prompt prefix.
pub const HEADER_PAGE: &str = r##"# Rules

Write a C++ class header for Microsoft's compiler (cl 19.43, x64). The class's functions are
reconstructed next, one by one, against this header, and each is checked against the game, so
offsets must be exact; names and types are your best reading.

- Reply with one fenced ```cpp block whose first line is `// HEADER`: the complete header. It
  starts with `#pragma once` and `#include "engine/engine.h"`.
- Declare the class with its base classes (declare each base here with the virtual functions
  and fields it needs, unless `engine/engine.h` already has it), its virtual functions in slot
  order, and every field at its offset. Name a virtual function of this class by its address in
  the game (`FUN_14xxxxxxx`); name a field `m_<hex offset>` unless its use makes a better name
  obvious. Fill gaps with `char pad_<hex offset>[n];`.
- After the class, pin every field with `static_assert(__builtin_offsetof(<Class>, m_<off>) == 0x<off>, "");`
- Declare every member function of the class listed below (virtual or not), named by its
  address, with your best reading of its parameters and return type from the pseudo-C.
- No #include other than `engine/engine.h`; there are no library headers. `engine/engine.h` cannot
  be changed.
- Replace Ghidra pseudo-types with standard MSVC C++ (`undefined8` -> `unsigned long long`/ptr,
  `undefined4` -> `int`/`unsigned int`, `undefined2` -> `short`, `undefined1`/`byte`/`uchar` ->
  `unsigned char`, `longlong` -> `long long`, `ulonglong` -> `unsigned long long`, `uint` ->
  `unsigned int`). Never declare `extern void DAT_14...;` (use `extern void* DAT_14...;` or the
  actual type), and do not write `override` unless the base declares the exact same signature.

# `engine/engine.h` (shared, read-only)

```cpp
{engine}
```

# Task

Write the C++ header of the engine class `{cls}` (identifier `{ident}`).
Pin every field after the class, e.g. `static_assert(__builtin_offsetof({ident}, m_18) == 0x18, "");`.

# The class in the game

{layout}

# Fields the class's functions touch (offset from `this`, the types Ghidra saw, how often)

{fields}

# The class's functions (address, size)

{functions}

# Pseudo-C of its constructors and destructor

```c
{constructors}
```

# Callees referenced by this class

{callees}
"##;
