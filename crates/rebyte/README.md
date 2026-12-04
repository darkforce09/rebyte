# rebyte

Unified Arma 3 reconstruction engine library and single `rebyte` CLI binary (`zone = "crates"`, `role = "app"`), organized in pure-Rust ECS layers (`shells -> systems -> engines -> runtime`):

- **`runtime/`**: Process-wide concurrency and safety primitives (`slot_scheduler/`, `worker_pool/`, `quota_outage/`, `git/`).
- **`engines/`**: Reusable domain engines — pinned MSVC 14.43 compilation & diagnostics (`msvc/`), MSVC back-end (`c2.dll`) tracing with a staged proxy toolchain (`c2trace/`), PE/COFF binary analysis & relocation linking (`binary/`), safe Unicorn x86-64 emulation (`emulator/`), read-only Ghidra SQLite queries & vtable indexing (`ghidra_data/`), and LLM model catalog/transport/prompts/reply/retrieval primitives (`llm/`).
- **`systems/`**: Workflow systems — equivalence verification & waivers (`verify/`), compiler back-end reports for `rebyte c2` (`c2_tools/`), MSVC/vendor library matching (`library_match/`), row splitting (`row_split/`), zero-token pattern & clone generation (`pattern_generator/`), multi-turn tool-using agent (`agent_session/`), escalating model loop (`model_loop/`), phased size-band sweeps (`band_sweep/`), ownership claims (`claims/`), CLI progress tables (`status/`), and local clone setup (`workstation_setup/`).
- **`daemon/`**: Background local-IPC daemon owning the persistent job queue, worktree serializer, and single database writer.
- **`cli/`**: Single `rebyte` binary dispatch (`setup`, `daemon`, `ui`, `status`, `verify`, `run`, `sweep`, `claim`, `library`, `generate`, `agent`, `waive`, `split`, `sync`, `inspect`, `embed`, `jobs`, `stop`, `pause`, `resume`, `worktree`, `watch`, `llm`).

The native Iced GUI (`rebyte_ui`) is linked behind the default `ui` feature; build headless with `cargo check --locked -p rebyte --no-default-features`.
