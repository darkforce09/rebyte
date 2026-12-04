# fast_vm

Pure-Rust, zero-syscall x86-64 virtual machine with one-time `iced-x86` pre-decoding and zero Unicorn dependency.

## Pipeline

- **decode/**: Compact pre-decoded instruction IR (`ir.rs`) and one-time `iced-x86` instruction/SSE compilers (`decoder.rs`, `decode_sse.rs`).
- **exec/**: Lazy x86-64 RFLAGS engine (`flags.rs`) and instruction executors (`exec_int.rs`, `exec_mul_div.rs`, `exec_bit.rs`, `exec_sse.rs`, `exec_sse_int.rs`, `exec_sse_cvt.rs`).
- **runtime/**: L1-resident CPU register file (`cpu.rs`), zero-syscall dirty-line memory model (`memory.rs`, `memory_slow.rs`), shared-logic Win64 setup and stand-in adapters (`setup.rs`, `stand_in.rs`), monomorphized run loop (`run.rs`), and backward dataflow slicer (`dataflow.rs`).
