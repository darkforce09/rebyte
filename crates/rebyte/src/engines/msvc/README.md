# msvc

Runs the pinned Microsoft C/C++ compiler (`cl.exe`) and demangler (`undname.exe`) natively on Windows or through sharded Wine prefixes on Linux, with content-addressed `.obj` and PCH caching.

## Subfolders

- **toolset/**: Pinned toolset lookup (`mod.rs`), `cl.exe` argument & Windows/Wine path formatting (`compile_arguments.rs`), version banner parsing (`version.rs`), cached `undname.exe` demangling (`demangle.rs`), and compiler diagnostic hints (`error_hints.rs`).
- **wine/**: Native/Wine command launcher and warm `wineserver` (`wine_launcher.rs`), sharded Linux Wine prefix pool (`wine_shards.rs`), `vctip.exe` telemetry neutralization (`install_cleanup.rs`), and bounded child process execution (`run_tool.rs`).
- **compile/**: Single-unit and batched `/MP` compilation (`batch_compile.rs`), micro-batch coalescing (`compile_coalescer.rs`), content-addressed `.obj` cache and transitive `#include` scanning (`object_cache.rs`), and content-addressed PCH cache (`pch.rs`).
- **tests/**: Unit tests for argument formatting, version parsing, demangling cache, and object cache keys.
