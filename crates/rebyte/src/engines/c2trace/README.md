# c2trace

Watches the MSVC 14.43 back end (`c2.dll`) make its decisions while it compiles one real function. The scheduler, register allocator, spill renaming, lifetime merging, frame packing and `/fp:fast` folds explain differences that the object code alone cannot. The in-process hook engine is native code in [/native/](/native/README.md). This engine is everything around it, in safe Rust.

## How a traced compile works

1. **Staged toolchain.** A private copy of the pinned `HostX64/x64` folder lives under `.rebyte/tools/c2trace/<id>/bin/`, where `<id>` is the first 16 hex digits of the `c2.dll` hash.
   - In that copy, Microsoft's DLL is renamed `c2_real.dll` and the proxy built from `/native/c2trace/` is installed as `c2.dll`.
   - Staging refuses any `c2.dll` other than the one the layout was verified on.
   - The pinned toolset itself is never touched.
2. **Symbols.** `c2.pdb` comes from Microsoft's public symbol server and must match the GUID and age recorded in `c2_real.dll`. Its 37,448 public symbols are kept in `cache.db` (`c2_symbols`). Display names are demangled with the pinned `undname.exe` and cached by the `msvc` engine.
3. **Hooks.** A hook names a site (symbol, decorated name or RVA, plus an optional `+0xOFF`) and the values to log.
   - Values are typed specs: a register, saved argument, stack slot, global or TLS offset; then loads, adds and table lookups; then a print format.
   - Specs are always written to the config with `0x` offsets. The proxy reads bare numbers as decimal, which once caused wrong reads.
   - The planner decodes the containing function with iced-x86 and refuses sites that are not instruction boundaries, that would displace a `ret`, `int`, `loop`, `jrcxz` or indirect branch, that run past the function, or that any branch lands inside.
   - Each displaced instruction gets a relocation descriptor: copy, re-targeted `jcc`/`jmp`/`call`, or RIP-relative with a patched displacement.
4. **Run.** `cl.exe` runs from the staged folder through the `msvc` launcher: Wine on Linux (environment passed through the `distrobox-host-exec` prefix), native on Windows.
   - `C2TRACE_CFG` and `C2TRACE_LOG` name the config and log under `.rebyte/tmp/c2trace/`, and `/cgthreads1` is always added.
   - The proxy writes one line per event. The log decoder turns them into typed events, keeping the compiler thread for each.
5. **Identity.** Every traced object is compared with a stock compile: every non-debug section's name, flags, bytes and relocations, with relocation symbols compared by name.
   - Only `.debug$*` and `.chks64` are skipped, because they embed the path of the `cl.exe` that ran.
   - A difference fails the run. Tracing that changes the code would invalidate everything it reports.

## Layout constants

The `layout` part holds every RVA, TLS offset, structure offset, table address and model rule the reports rely on, as typed Rust constants for exactly one `c2.dll` build. Some functions the public PDB leaves unnamed. They carry the role names live traces confirmed.

`rebyte c2 setup` and `rebyte c2 doctor` check the constants against the binary:
- every named entry point must carry its `c2.pdb` public name;
- every unnamed one must start a `.pdata` function;
- the TLS index must match the PE TLS directory.

## Boundaries

- No report logic lives here. Reports (scheduler, allocator, frame packer, float folds, IL, diagnosis) are in [systems/c2_tools](/crates/rebyte/src/systems/c2_tools/README.md).
- The engine never writes into the pinned toolset or the repository. Its state is the staged folder in `.rebyte/tools/`, run files in `.rebyte/tmp/`, and the `c2_*` tables in `cache.db`.
- A new compiler build needs a new verified layout. The layout cannot be adapted by guessing.
