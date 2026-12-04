//! Concise Ghidra-to-MSVC translation checklist appended for smaller models.

/// Concise Ghidra-to-MSVC translation checklist for `gemini-api` (especially
/// Gemma 4 26B and 31B) so smaller models avoid undeclared Ghidra pseudo-types,
/// `(char*)this` casts in constructors, and duplicate function definitions.
pub const GEMMA_GUIDE: &str = r##"# Decompiler -> MSVC C++ Checklist
- Replace every Ghidra pseudo-type with standard C++: `undefined8` -> `unsigned long long` (or pointer), `undefined4` -> `int` (or `unsigned int`), `undefined2` -> `short` (or `unsigned short`), `undefined1` / `undefined` / `byte` / `uchar` -> `unsigned char`, `uint` -> `unsigned int`, `ushort` -> `unsigned short`, `ulonglong` -> `unsigned long long`, `longlong` -> `long long`.
- Replace Ghidra macros: `CONCAT44(hi, lo)` -> `(((unsigned long long)(unsigned int)(hi) << 32) | (unsigned int)(lo))`, `SUB84(x, 0)` -> `(int)(x)`, `ZEXT48(x)` -> `(unsigned long long)(unsigned int)(x)`.
- Constructors (`ctor: writes vftable`) named `FUN_14xxxxxxx`: declare each vftable symbol as `extern void* DAT_14xxxxxxx;`, write the primary vftable at `+0x0` via `*(void**)this = &DAT_14xxxxxxx;`, and write secondary base sub-object vftables (at `+0x18`, `+0x30`, etc.) by casting `this` to that base sub-object struct: `*(void**)static_cast<BaseSubObject*>(this) = &DAT_14xxxxxxx;` (or `*(void**)&static_cast<BaseSubObject&>(*this) = &DAT_14xxxxxxx;`). NEVER write `(char*)this + 0x18`!
- Use `engine/engine.h` helpers for SSE instructions: `fmaxSS(a, b)` for `maxss`, `fminSS(a, b)` for `minss`, `toInt(x)` for `cvtss2si`, `(int)x` for `cvttss2si`, `sqrtSS(x)` for inline `sqrtss` (avoid `sqrtf`, which emits a CRT call on NaN/negative).
- Inside `// UNIT`, define ONLY the requested `FUN_` function (plus any extern/forward declarations it needs). Never redefine functions already present in the class source file."##;
