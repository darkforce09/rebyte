# Native code

Source code that runs inside Microsoft's tools rather than inside `rebyte`. It is plain C and MASM, not a Cargo crate. The Rust workspace forbids unsafe code, and patching a running compiler cannot be done without it.

## `c2trace/`: the compiler back-end tracer

`c2.dll` is the back end of the pinned MSVC 14.43.34808 compiler: optimisation, register allocation, instruction scheduling and stack-frame layout. `c2trace/` builds a stand-in `c2.dll` that lets `rebyte c2` watch those decisions for one function of one unit.

**How it works.**
- `rebyte c2 setup` copies the pinned `HostX64/x64` folder into `.rebyte/tools/c2trace/`. In that copy, Microsoft's DLL is renamed `c2_real.dll`, and the stand-in built from this folder takes the name `c2.dll`.
- The stand-in imports `c2_real.dll` statically, so Windows (or Wine) loads Microsoft's DLL first. The OS loader sets up `c2_real.dll`'s thread-local storage before the stand-in runs.
- Its five exports are single `jmp` instructions to the real ones (`c2_proxy.asm`).
- When `C2TRACE_CFG` names a config file, `DllMain` installs hooks into `c2_real.dll`.
  - Each hook replaces at least 5 bytes at a function entry or inside a function with a `jmp` to a trampoline. The trampoline saves every general register, every XMM register and the flags.
  - It logs the values the config asks for, then runs the displaced instructions and jumps back.
  - Displaced instructions are moved as the host planned them: copied as-is, re-targeted branches and calls, or RIP-relative operands with a patched displacement.
  - Entry hooks can also log on return, through a 4096-slot shadow stack of exit stubs.
- Memory reads in the logger are guarded with SEH. A bad pointer prints `?` instead of crashing the compiler.
- The log is buffered in 64 KiB blocks and written to `C2TRACE_LOG`. With no config, the stand-in only forwards calls.
- The C file's header comment documents the config grammar: `hook`, `i`, `e`, `x`, `set`, `curfunc`, `func`, `max` and `flush`. `rebyte` writes this config. Nobody edits it by hand.

**What `rebyte` does around it.** The Rust engine lives in [engines/c2trace](/crates/rebyte/src/engines/c2trace/README.md). It finds hook addresses from Microsoft's public `c2.pdb` and checks that every hook site is safe to patch. It builds this folder with the pinned `lib.exe`, `ml64.exe`, `cl.exe` and `link.exe`, with no C runtime: `/NODEFAULTLIB` plus import libraries generated from the `.def` files. Its self-test proves that tracing never changes the compiled output.

**Boundaries.**
- This is a local analysis tool. Microsoft's binaries, the downloaded `c2.pdb` and every built DLL stay under `.rebyte/` and are never committed.
- The hook addresses are valid only for `c2.dll` with SHA-256 `40511f82…c2f2`, which rebyte checks before every run.
- The design follows [c2scope](https://github.com/NoahBPeterson/c2scope) (MIT), a tracer for older 32-bit-hosted MSVC versions. This folder is a 64-bit rewrite for the 14.43 back end.
