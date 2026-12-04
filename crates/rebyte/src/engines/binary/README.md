# binary

Reads the original game executable and compiled MSVC object files, links rebuilt functions next to the original binary for emulation, compares code bytes, recovers Win64 ABI signatures, and disassembles x86-64 machine code.

## Why it exists

Every stage of verification and reconstruction needs a uniform, read-only model of both the original executable ("orig") and compiled C++ object code ("recomp") without executing either directly on the host OS. Separating binary parsing, relocation, signature recovery, and disassembly from the emulator and model loop keeps address calculations and ABI rules consistent across verification, library matching, and pattern generation.

## How it works

1. `orig_image/` parses the PE section table of `arma3_x64.exe` and serves read-only or writable bytes by virtual address.
2. `object_file/` parses COFF `.obj` files and `.lib` archive members into sections, symbols, relocations, and trimmed function byte slices.
3. `signature/` and `call_sites/` turn undecorated C++ declarations and CodeView `/Z7` debug records into Win64 argument and return slots.
4. `recomp_link/` places the sections of a compiled recomp function near the orig image, resolves named symbols, literals, and vftables (via injected `VftableLookup`), and applies COFF relocations.
5. `byte_compare/` patches relocation fields to match orig and reports whether a recomp function is byte-identical.
6. `disasm/` wraps Capstone to produce listings, control-flow graphs, seed constants, preserved leaf registers, jump steps, and normalised instruction diffs.

## The parts

- **orig_image/**: PE section table parser and process-wide cached reader for the orig executable at the fixed image base.
- **object_file/**: COFF parser for compiled `.obj` files and `.lib` members, extracting function code ranges, relocations, and inline jump tables.
- **recomp_link/**: Relocates recomp code and data sections next to orig, assigns stand-in addresses for unresolved externals, and resolves vftables via `VftableLookup`.
- **byte_compare/**: Normalises relocation slots against orig to decide byte identity and report mismatched references.
- **signature/**: Parses undecorated `__cdecl` declarations into Win64 register/stack argument slots and stack write caps.
- **call_sites/**: Extracts indirect call-site and procedure signatures from CodeView `.debug$S` and `.debug$T` sections.
- **disasm/**: Thread-local Capstone x86-64 engine powering disassembly listings, seed-constant extraction, CFG/leaf-register analysis, and instruction diffs.

## What it relies on, and what it does not do

- Relies on `rebyte_core::number_text` for Python-compatible float formatting and an injected `VftableLookup` (implemented by `engines/ghidra_data/vtable_index.rs`) for vftable resolution — never opens SQLite directly.
- Does not execute machine code, manage emulator state, or invoke the compiler; `engines/emulator/` and `engines/msvc/` own those responsibilities.

## Rules when changing this folder

- Every non-test file outside `byte_compare/` feeds the checker verdict digest; any edit invalidates cached verdicts on the next `rebyte verify` run.
- Keep printed diff headers (`--- game`, `+++ ours`) and call-site digest tags unchanged so model feedback and cache fingerprints remain stable.
- Update `DIGEST_SOURCES` in `systems/verify/emulation_check/runner/cache_key.rs` if you add or rename a non-test file here.
