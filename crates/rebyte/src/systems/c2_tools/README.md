# c2_tools

`rebyte c2`: reports that explain why MSVC compiled a function the way it did. Each report is a set of hooks (a probe), a decoder that turns the hooks' events into a model, and a text renderer; `--json` prints the model instead. The probes run on the [c2trace engine](/crates/rebyte/src/engines/c2trace/README.md).

## Commands

| Command | Shows |
|---|---|
| `rebyte c2 setup` | Stages the traced toolchain, fetches and indexes `c2.pdb`, builds the proxy, runs the self-test |
| `rebyte c2 doctor` | The same checks without changing anything (`--quick` skips the three-compile self-test) |
| `rebyte c2 symbols` | `c2.dll` public symbols matching a regex |
| `rebyte c2 dis` | `c2.dll` disassembly at a symbol or RVA |
| `rebyte c2 trace` | An ad-hoc trace with hooks given as `-H NAME[+0xOFF][=spec,…][/xspec,…]` |
| `rebyte c2 sched` | The list scheduler: per block, each node's order, static and dynamic priority, earliest and issue cycle, the instruction it became, and its register (`r`) and memory (`m`) predecessors |
| `rebyte c2 regs` | `NColor` candidates in allocation order: priority, span, defs/uses, the registers each region got or why it folded or spilled, plus every spill and reload |
| `rebyte c2 dds` | Duplicate-spill renaming: the 32-bit candidate mask, the candidates past the cap that keep their spill, and each rename |
| `rebyte c2 subsume` | Lifetime merging: every copy considered, the check that kept a pair apart, and which lifetimes absorbed others |
| `rebyte c2 slots` | The frame: `MdmCalculateFrameInfo`, every `allotemp` reservation, the packed colors with `[rbp±]`/`[rsp+]` offsets and sort keys, and the visit order with joins and interference |
| `rebyte c2 fpfast` | `/fp:fast` compare-negation folds; `--repro` adds an eight-case reproducer and what each case compiled to |
| `rebyte c2 il` | The final IL tuples (compiler opcode names) beside the instructions they became, checked offset by offset |
| `rebyte c2 why` | A near miss explained: each difference from the game (frame, callee-saved registers, constant loads, register use, negations) with the traced decision behind it |

**Targets.** A target is a `0x14…` address, which takes the unit, flags, include folders and symbol from the recipe. An optional second argument names another source to compile, such as a scratch prototype.
- `--func` replaces the function-name filter, which is a substring of the decorated name.
- `--cl` adds a compiler flag.
- The global `--worktree NAME` compiles that linked worktree's sources.
- A bare `.cpp` file also works with `--func`.

**Caching.** Traces are cached in `cache.db` (`c2_traces`), keyed by source and header hashes, flags, toolchain, function filter and hook config. A repeat run decodes the stored log instantly, and `--fresh` traces again. Rendered reports and models are stored beside their trace (`c2_reports`).

**Trust.** Every fresh trace is compared with a stock compile and fails if the object differs; `--no-verify` skips that compile. `why` tags each line FACT (measured in both binaries), CONFIRMED (seen in the trace of our build) or INFERRED (deduced for the game build, which cannot be traced).

## Where the results go

- **Agent sessions** have a `c2_why` tool. It costs one checker run and traces the last compiled candidate.
- **Retry prompts** get the same compiler-decision summary only when the ladder's context sets `c2_hints`, the attempt `differs` with no call or target differences, and it matches at least 85% of the game's instructions. The summary is capped at 2,400 characters.

## Parts

- `tracer`: the shared session. It opens the staged toolchain and symbols, plans the hooks of several probes into one config, and runs one traced compile with the identity check. It also owns caching.
- `target`: resolves the address or file.
- `setup`: setup, doctor and the self-test. The self-test compiles one unit stock, through the pass-through proxy, and with every probe hooked, and requires all three objects to be identical. A deliberately bad pointer in the smoke probe must log `?`.
- One folder per report, each with its probe, decoder, renderer and tests. `regs` also holds `dds` and `subsume`. `why` holds the static game-versus-ours comparison and the diagnosis.

The verified compiler rules these reports rest on are collected in [MSVC 14.43 Back-End Rules](/documentation/architecture/msvc_14_43_backend_rules.md).
