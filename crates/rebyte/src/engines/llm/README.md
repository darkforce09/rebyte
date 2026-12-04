# llm

Reusable LLM engine primitives shared by `systems/pattern_generator/`, `systems/agent_session/`, and `systems/model_loop/`: the compiled model catalog, model provider adapters, prompt templates and compaction, reply parsing and C++ fixups, deterministic/LLM header synthesis, few-shot example retrieval, call logging, stop rules, and trial file persistence.

## Structure

- **catalog/**: The compiled model catalog. `ProviderId` (`claude`, `agy`, `muse`, `muse-api`, `gemini-api`), `Effort`, `Model`, and `ModelRef`, which parses and prints `provider/model[:effort]` (`claude/sonnet:low`) and rejects an unknown provider, model or effort with the valid choices. `Tuning` holds one layer's overrides (every field optional, `Tuning::INHERIT` sets none); `Profile` holds the resolved settings (no field optional). The compiled default ladders live here too. Each machine runs its own ladders from `.rebyte/config/pipeline.json` (gitignored, written by `rebyte setup`; the compiled default when missing); they are turned into typed `Ladder`s here, every model checked against the catalog.
- **providers/**: The `Provider` trait and one folder per provider (`claude/`, `agy/`, `muse/`, `muse_api/`, `gemini_api/`), each with the same files: `mod.rs` (transport and trait impl), `models.rs` (defaults and model table), `reply.rs` (reply parser) and `tests.rs`; `agy/` adds its persistent process pool and `gemini_api/` its request builder, quota pacer and call loop. `shared/` holds the request and reply types, the subprocess runner, the HTTPS POST helper, session ids and replayed history, and the `REBYTE_FAKE_CALLS` test double.
- **prompts/**: Static templates, the reply guards appended for `agy` and `muse`, and cache-prefix rendering (`templates/`), header/layout/source/retry compaction (`compaction/`), and `tests/`.
- **model_reply/**: Parses `// UNIT`, `// HEADER`, and `// HEADER_PATCH` blocks, applies header edits/patches, guards against raw `this`-offset casts, and strips/decorates unit C++ code (`unit_code_fixups.rs`).
- **header_synthesis/**: Deterministic C++ class header synthesis from Ghidra RTTI, vtables, and field accesses plus model-driven fallback (`llm_fallback.rs`).
- **example_retrieval/**: Verified-function structural and embedding index for few-shot prompt examples.
- **call_log/**: Records every model call (each best-of-N sample included) as one `calls` row in `rebyte.db`: tokens, cost, timing, outcome, and the tuning columns (provider, effort, ladder, 1-based `step_index`, `run_seq` within the run, `session_kind` cold/warm/stateless, `error_kind`/`error_text`, `profile_hash` = SHA-256 of the serialized `Profile`, `prompt_hash`, `checker_digest`, `divergence_kind`, `sample_index`, `accepted`). In the same transaction it writes the call's texts to `trace.db` (`.rebyte/db/trace.db`, attached to the writer connection): the request (model, profile, argv or URL and body, secrets replaced by `<redacted>`), system text, the prompt exactly as sent in that turn, raw and parsed reply, the feedback sent back, and the candidate source and header. Each distinct text is stored once. `providers::call` captures what was sent (`SentCall` on the reply). Read it back with `rebyte inspect calls|call|history|tuning` (`systems/call_debug/`).
- **stop_rules/**: Run-level stop checks, output-token budget enforcement, and the consecutive-failure count: one per quota group, shared by every job of the process, pausing the group at the profile's `outage_after_failures` and reset by a good reply or `rebyte pools clear <group>`.
- **work_files/**: Trial directory management and shared accepted-function persistence.
- **tests/**: Unit tests for call logging, stop rules, and trial work files.

Provider internals (pacing waits, transport retries, failed-call counts and pool trips) go to the job's log file at `DEBUG` level through `job_context::emit_debug`; `rebyte logs <job> --debug` shows them.

## How settings resolve

A profile is built in four layers, a later layer winning field by field:

1. `catalog::GLOBAL`: the tool-wide default of every field. It is a full `Profile`, so a new field without a default does not compile.
2. The provider's `DEFAULTS` (`providers/<provider>/models.rs`).
3. The model's `tuning` in that table.
4. The `Tuning` of the requested effort in the model's `efforts` list.

Prompt fields are handles to the constants in `prompts/templates/`; a profile serialises each as its name plus the SHA-256 of its text, so the profile hash changes whenever a referenced prompt changes. `rebyte llm show <provider/model[:effort]>` prints the resolved profile, the layer each value came from, and the hash; `rebyte llm list` prints the catalog and the ladder names.

## How a call is made

A caller builds a `CallRequest` (`ModelRef`, its resolved `Profile`, the profile's system prompt for the mode, the user text, the mode and an optional session) and hands it to `providers::call`. The provider's `prepare` turns it into a `PreparedCall` without I/O: the system text, the user text after the provider's transformations, and the transport (argv, environment and stdin, or URL, headers and body), with placeholders for what only a real call knows (`<call-cwd>`, `<session-id>`, `<out>/reply-01.json`, `<redacted>` keys). `execute` sends it and maps the reply onto `ModelReply`. `rebyte llm prompt` prints a `PreparedCall` (the dry run); `rebyte llm ping provider/model[:effort]` makes one tiny real call through both steps and prints the reply, tokens, latency and cost without writing to the database.

Everything that differs between providers is a value in the provider's table, not a branch on its name: timeout, output cap, transport backoff, where the system prompt travels, appended reply guards, the cache split, prompt-cache lifetime, page fragments put in front (`prepend`), header compaction, examples, the retry style of steps and of the header call (`retry`, `header_retry`), session mode and history length, warm-session reuse, live child processes kept between turns (`child_pool`, used by `agy`), quota group, calls in flight (`max_concurrent`, enforced across all jobs by `runtime/slot_scheduler` before `prepare`), the longest pacing wait of one call (`max_pacing_wait_secs`, used by `gemini-api`), and price. Pages and system prompts are chosen through the profile's prompt handles. Nothing in a profile is read from the environment.

## Adding a model

Add one `Model` entry to the provider's `MODELS` table in `providers/<provider>/models.rs`: its catalog name, the id the backend is sent, any model-wide overrides, and the efforts it accepts with their overrides. Rebuild. Nothing else changes; a ladder in `.rebyte/config/pipeline.json` can then name it, and the test that resolves every compiled default ladder fails if a ladder names a model or effort the catalog lacks.

## Adding a provider

A provider table is `providers/<provider>/models.rs` with a `DEFAULTS: Tuning` (only the fields where the provider differs from `catalog::GLOBAL`) and a `MODELS: &[Model]` list. A new provider is a copy of the smallest provider folder: a `ProviderId` variant, a unit struct implementing `Provider` in its `mod.rs`, and one line in `providers::provider`. `Provider::backend_model` places the effort the way the backend expects (`agy` joins it with `-`, the others with `:` by default).

## Adding a ladder

A ladder is one entry under `ladders` in `.rebyte/config/pipeline.json`: `steps` (each a `provider/model[:effort]`, its `tries`, and optional `min_bytes` / `max_bytes`), the `header` model and tries, the `agent` model, budget and `park_on_exhaust`, the `pattern` and `checks` switches, and `staged_waves` (first step across every unit, a clone pass, then the later steps). A step may list `samples`: 2 to 4 models whose first tries run in parallel (best-of-N). `rebyte run`, `rebyte agent` and `rebyte sweep` pick it with `--ladder NAME` (default: `default_ladder`), or run one model at every size with `--model provider/model[:effort] [--tries N]`, which takes the switches, header tries and agent budget of the default ladder. A function gets every step whose size range holds its byte size, in order. Each step is stored under a `calls.level` label (`L1`, `L2`, `L2h`, ...) by rung: a step whose size range does not overlap the previous step's shares that step's label. `rebyte llm ladder [show] --ladder NAME --size N` prints what a function of N bytes gets; `rebyte llm ladder set FILE` (or `set --default NAME`) replaces this machine's ladders after checking every model against the catalog, and `rebyte llm ladder reset` writes the compiled default back. A test resolves every compiled default ladder against the catalog.

## What it relies on, and what it does not do

- Relies only on `runtime/`, `engines/{msvc,binary,ghidra_data}/`, `rebyte_core`, and `rebyte_storage` — never on `systems/`, `daemon/`, or `cli/`.
- Never accepts code on a model's word; verification decisions live in `systems/verify/`.
- Some settings exist in the tables but nothing reads them yet, so changing them has no effect: `Tuning.rate_limits` (gemini-api paces from its own per-model table in `gemini_api/`), the ladder's `checks.shadow_tu` (shadow-TU compiles are switched only by `REBYTE_NO_SHADOW_TU`, read in `systems/verify/unit_check/shadow_tu.rs`), and `system_placement` for `claude` (it always sends the system field). `max_concurrent` is enforced across all jobs (`agy` caps at `12` by default; other providers default to `Unbounded`).
- A call's `checker_digest` is the digest of the newest cached verdict for its address, not one computed from the checker itself (that function is private to `systems/verify/`).
- The open items are tracked under Track S in [the roadmap](/documentation/roadmap.md#track-s-scale-and-tooling).
