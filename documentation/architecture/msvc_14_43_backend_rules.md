# MSVC 14.43 Back-End Rules

**Status:** live

How the pinned MSVC 14.43.34808 back end (`c2.dll`) decides instruction order, registers, spills, the stack frame and float-compare folds. Every rule here was observed in a trace of a real compile by [`rebyte c2`](/crates/rebyte/src/systems/c2_tools/README.md), and each names the command that shows it. Addresses are `c2.dll` RVAs. These rules hold for this build only; the tracer refuses any other.

## Instruction scheduling

- Each block gets one dependence DAG (`DagBuildGraph`). A node's static priority (`SchComputeStaticPriority`) is `(flags bit 1) << 23 + height << 5 + successors << 10 + (flags bit 0) << 1 + (flags bit 2) << 15`, with shifts from the weight table `[23, 5, 10, 1, 25, 15, 0]`. A memory-write term exists with weight 0.
- A ready node whose decoder class pairs with another ready node gets `+1 << 25` dynamic priority. Ready nodes issue in descending dynamic priority, ties going to the lower original order index, with one store per cycle.
- Memory edges: a store through one sub-object pointer is ordered after every store through a different pointer (kind `0x80`). The other kinds are store→load `0x20` and load→store `0x40`; the low bits are register dependences. A base class at a non-zero offset, a member object with its own constructor, or a separate base each counts as a different pointer.
- Evidence: `rebyte c2 sched 0x14109f5d0 <prototype.cpp> --cl /EHsc --func RLightReflector --graph 2`. Every node satisfies the formula, and the report flags any node that does not.

## Register allocation (`NColor`)

- Candidates (lifetimes) are colored in priority order. Long-lived globals compete for callee-saved registers after the single-block candidates have taken theirs.
- `NColMdGetPrefRegOrder` (`0x12cdc0`) prefers callee-saved registers already in use, then volatiles, then unused callee-saved registers in table order: `rbx, rdi, rsi, rbp` (`0x8b8a20`), then `r14, r15, r12, r13` (`0x8b8a40`). This comes from disassembly; the allocations in `rebyte c2 regs` agree with it.
- Evidence: `rebyte c2 regs <target> --grep xmm15` lists who took a register, with priority, span and defs/uses.

## Lifetime subsumption (`NColSubsumption`, `0x27450`)

- For each copy between lifetimes `A` and `B`:
  1. Both lifetimes' `+0xe8` words must be equal.
  2. `0x2d8750(A, B, tuple, 1)` must report no interference.
  3. `0x2d8750(B, A, 0, 1)` must report none either, unless `B` has no uses.
- Then `0x2a2140` merges them; some paths swap `A` and `B` first.
- A merged lifetime carries every def and use of both, so its priority changes. In `FUN_1406aa1a0`, `bankOverride$1` and `bankWanted$1` merge into one 8-def lifetime, and that lifetime takes `xmm15`.
- A constant load copied into a variable stops being a separate constant candidate. `40.0f` merged into `denom$1` is spilled as `denom$1`, and it no longer takes a duplicate-spill slot (next section).
- `GrgAvoidFpConstantLoads` (`0x2e6180`) also acts on float-constant loads; its role has not been traced yet.
- Evidence: `rebyte c2 subsume <target> --grep denom`.

## Duplicate-spill renaming (`NColDetectDuplicateSpills`, `0x2ac8a8`)

- After allocation, spilled constants that still have their `.rdata` source are renamed back to it: the spill store is deleted and every use reloads from `.rdata`.
- Candidates are collected in tuple order onto a LIFO list. Each gets one bit of a `uint32` mask (`0x2acb0b`). When the mask overflows, `0x469a45` drops the rest of the list, and those candidates keep their stack spill.
- So whether a constant is rematerialized or kept spilled depends on how many other constant candidates sit ahead of it. One candidate more or fewer (for example a constant merged into a variable) moves the 32nd slot.
- Evidence: `rebyte c2 dds <target>` lists bits 0 to 31, the truncated tail and every rename.

## Stack frame (`StackPack`, `MdmCalculateFrameInfo`)

- Frame size `F` = `allotemp` total + outgoing argument area + callee-save area (pushed GPRs saved by `mov`, plus XMM saves).
- `StackPack::colorElemental` lets an element share a color when the element is at most twice the color's size (or both exceed `0x80`), and their liveness does not interfere. This comes from disassembly of `0x1c6788`; the joins and interference rejections in `rebyte c2 slots` show it applied.
- Colors after the parameter colors are sorted by integer density `(uses * 1000) / size`, descending. On `FUN_1406aa1a0` all 92 packed colors are in non-increasing key order.
- Alignment code `c` maps to `min(1 << (c - 1), maxAlign)`. `allotemp(size, align)` rounds both the offset and the size up to the alignment, so a 12-byte `Vector3` with code 4 (8 bytes) takes 16 bytes and one with code 3 (4 bytes) takes 12.
- In `FUN_1406aa1a0`, most anonymous 12-byte `Vector3` temporaries carry code 3 (a few carry 5), and named `Vector3` locals carry code 4.
- Evidence: `rebyte c2 slots <target>` (the `sz=a->b` column shows the rounding).

## `/fp:fast` compare-negation fold (`SSAOptimizer::SimplifyFloatCmp`, `0x356024`)

- `-x CMP c` becomes `x CMP' -c` only when the constant is the right-hand operand. The check at `0x4b2964` tests the right operand's kind and never the mirrored `c CMP -x`. Writing `200.0f > dist` therefore keeps the negation (`xorps` with the sign mask, then `comiss` with `+200.0f`).
- A negation with several users folds only if every user folds (`SimplifyMultiUserInstruction`, `0x39388`). A store of the negated value, a compare against a non-constant, or a phi blocks the fold for all users.
- Evidence: `rebyte c2 fpfast <target> --repro`, which runs eight reproducer cases showing each rule.

## Emission

- With `/FA`, `LiPrintInstr` (`0x507430`) receives every emitted tuple in order with its code offset. Tuples form one forward chain linked at `+0x0` across all blocks. The opcode index at `+0x8` names the instruction through the opcode-name table (`0x8d34b0`), with `_jcc` for conditional jumps.
- Not yet established: which `FUNC` field heads the chain before emission, so tuples at earlier passes cannot be dumped yet.
- Evidence: `rebyte c2 il <target>` checks every tuple against the instruction at its offset.
