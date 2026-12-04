# emulator

Safe (`#![forbid(unsafe_code)]`) hybrid x86-64 execution engine that runs one original ("orig") or recompiled ("recomp") function in isolation under deterministic seeded inputs.

## Architecture

- **fast_vm/**: Primary pure-Rust pre-decoded x86-64 + SSE/SSE2/SSSE3/SSE4.1 interpreter (~40 KiB baseline footprint, zero `mmap`/`munmap` syscalls). Functions are decoded once with `iced-x86` into dense straight-line `FastInsn` arrays with pre-resolved branch indices and QEMU-compatible basic-block spans, cached process-wide per `(orig_id, low, high)`. Uses dirty-masked hot stack, 64-byte `DirtyLine` overlays, and O(1) per-qword `ValueSource::slot_at`.
- **core/**: Hybrid `Emulator` lifecycle (`vm.rs`, lazily instantiating `UnicornBackend` only on unsupported opcodes, SMC, or explicit backend override), Unicorn setup/execution/cleanup (`run_setup.rs`, `run_one.rs`, `run_cleanup.rs`) using zero-syscall `UC_TLB_VIRTUAL` physical pools (`PHYS_LAZY_POOL`, `PHYS_STACK_POOL`) and single-FFI `Context` restore, compact sorted `DirtyLine` `WriteMap` (`fast_hash.rs`), `InlineVec` call storage (`run_result.rs`), address-space layout (`memory_map.rs`), register/translation helpers (`registers.rs`), per-run state (`run_state.rs`), and targeted input overrides (`overrides.rs`).
- **hooks/**: Unicorn `UC_TLB_VIRTUAL` miss handler (`lazy_pages.rs`), memory/block hooks (`access_hooks.rs`), and stand-in callee interception (`stand_in_calls.rs`). On both backends a call to a callee listed in `RunSpec::noreturn` is recorded and ends the run, since nothing follows such a call in the game. A stand-in call also changes, one time in four, one field of the object in the function's first argument (`RunSpec::field_offsets`, the offsets the game's code touches), so code that re-reads a field after a call is exercised.
- **seeded_values/**: Deterministic xorshift RNG and O(1) address-independent `ValueSource::slot_at` shared bit-for-bit across `FastVM` and Unicorn.
- **tests/**: Unit, isolation, differential `FastVM`-vs-Unicorn parity (`fast_vm_parity.rs`), and 100-concurrency stress tests.

## Backend Selection (`REBYTE_EMU_BACKEND`)

- `auto` (default): Execute natively on `FastVM`, falling back transparently to Unicorn (bounded by `MAX_UNICORN_SLOTS = 8`) on unsupported opcodes or self-modifying code.
- `fast`: Prefer `FastVM` with automatic Unicorn fallback on unsupported ops/SMC.
- `unicorn`: Force the zero-syscall `UC_TLB_VIRTUAL` Unicorn 2.1.5 backend.
- `verify`: Differential oracle mode running BOTH `FastVM` and Unicorn on every supported seed and asserting exact result parity.

## Rules when changing this folder

- Every non-test `.rs` file here feeds the verdict cache digest (`DIGEST_SOURCES`); any change invalidates cached verdicts on the next `rebyte verify`.
- Run `rebyte verify --selftest` (including under `REBYTE_EMU_BACKEND=verify`) after any edit and ensure all 30 planted bugs are rejected.
