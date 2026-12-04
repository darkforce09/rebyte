# Glossary

**Status:** live

Core terms, harness stages, and stored function states used across `rebyte` and `/documentation/`.

## Terms

| Term | Meaning | Where it lives |
|---|---|---|
| orig | The original game executable, `arma3_x64.exe`. | `binary/orig_image/` |
| recomp | The object code compiled from the rebuilt C++ under `/engine/`. | `binary/object_file/`, `binary/recomp_link/` |
| entity | Any tracked item of the executable: function, global, vtable, string. Today only functions are tracked. | - |
| match | An entity whose recomp bytes equal orig. Stored state `identical`. | `binary/byte_compare/` |
| effective match | An entity that differs in bytes and is proven to behave the same. Stored state `equivalent`. | `checker/emulation_check/` |
| stub | A function that is not implemented yet and so is not compared. Part of the stored state `open`. | - |
| synthetic | Code the compiler generated (thunks, compiler helpers); never compared. Table `skipped_addrs`. | `ghidra_data/synthetic_functions.rs` |
| library | A third-party function, matched against compiler archives or vendor source. Stored state `library`. | `checker/library_match/` |
| folded | Two functions the linker merged at one address. | `checker/library_match/match_passes.rs` |
| unit | One class, or one group of adjacent functions that belong to no class. | `unit.create` operations in the log |
| area | A named group of units; the folder level under `/engine/src/`. | `rebyte_core/src/domain/units/areas.rs` |
| claim | A contributor's reservation of an area. | `claims/` |
| function state | One of `open`, `identical`, `equivalent`, `generated`, `library`, `review`, `parked` (see [Stored Function States](#stored-function-states)). | `rebyte_storage/src/records/units.rs` |
| verdict | The checker's result for one function: `identical`, `equivalent`, `differs`, `not-covered`, `no-function`, `no-build`. | `checker/emulation_check/verdict_record.rs` |
| emulation check | Running orig and recomp on the same seeded inputs and comparing registers, memory writes, calls and results. | `checker/emulation_check/` |
| seed | One number that fixes every random input of a run. | `checker/seeded_values/` |
| seed batch | A group of seeds run in parallel. | `checker/emulation_check/seed_loop.rs` |
| coverage search | Looking for inputs that reach instructions the plain seeds missed. | `checker/coverage_search/` |
| stand-in call | The emulator's answer to a call it does not follow: a seeded return value in place of running the callee. | `checker/emulator/stand_in_calls.rs` |
| divergence | The first difference between an orig run and a recomp run, as shown to a person or a model. | `checker/emulation_check/divergence/` |
| unit check | Compile one unit and give each function a verdict and a state. | `checker/unit_check/` |
| waiver | A signed entry saying named instructions are unreachable, so a `review` function may become `equivalent`. | `checker/waiver/`, `waiver.sign` operations |
| row split | Cutting a function row whose bytes include a foreign block of code. | `checker/row_split/` |
| selftest | Planting known bugs and proving the checker reports every one. | `checker/selftest/`, `bug.add` operations |
| checker digest | A hash of the checker's own source files, part of every verdict cache key. | `checker/emulation_check/cache_key.rs` |
| verdict cache | Stored verdicts keyed by function bytes and checker digest. Table `verdicts`. | `rebyte_storage/src/verdicts.rs` |
| harness | The program around the models: it builds prompts, calls models, parses replies and runs the write-compile-check loop. | `harness/` |
| stage | Which part of the harness produced a function or made a model call (see [Stages](#stages)). | `rebyte_storage/src/records/calls.rs` |
| pattern | A machine-code shape a recogniser can turn into C++ without a model. | `harness/pattern_generator/patterns/` |
| pattern generation | The stage that tries every pattern on a function. | `harness/pattern_generator/` |
| clone propagation | The stage that copies the C++ of an accepted function with the same instruction skeleton. | `harness/pattern_generator/clones/` |
| header synthesis | Building a class header from Ghidra data without a model. | `harness/header_synthesis/` |
| header writing | The stage in which a model writes or patches the class header. | `harness/model_loop/header/` |
| model loop | For one function: write, compile, check, retry, moving up the ladder steps. | `harness/model_loop/` |
| ladder | The ordered steps of models a function is tried on by size, plus the header and agent models and stage switches; named in `.rebyte/config/pipeline.json` or one `--model`. | `engines/llm/catalog/ladder.rs` |
| model step n | One step of a ladder, stored under its `calls.level` label. | same |
| attempt (try) | One model reply for one function at one step. | `harness/model_loop/` |
| attempt step | Where an attempt is right now: preparing, calling the model, writing, building. | `rebyte_core/src/ui_data/work_activity/` |
| agent session | The last stage: a multi-turn model with check and inspect tools and a budget of checker runs. | `harness/agent_session/` |
| provider | A model backend (`claude`, `agy`, `muse`, `muse-api`, `gemini-api`) with its adapter and model table. | `engines/llm/providers/` |
| quota group | Models that share one usage quota, set per provider or model in the catalog. One consecutive-failure count per group, shared by all jobs, pauses the group at the profile's `outage_after_failures`; `max_concurrent` caps its calls in flight; `rebyte pools` lists and clears paused groups. | `engines/llm/catalog/`, `engines/llm/stop_rules/`, `runtime/slot_scheduler/` |
| selection | The functions a command works on: names or `--fn` addresses, narrowed by `--state`, `--band` or byte range, and `--limit`; shared by `run`, `agent` and `llm prompt` and stored unchanged in the job's parameters. | `systems/selection/` |
| staged waves | A ladder switch: the first step runs across every selected unit, then a clone pass, then the later steps. | `systems/model_loop/runners/staged_waves.rs` |
| samples (best-of-N) | A step's 2 to 4 models whose first tries run in parallel; the best draft is kept. | `systems/model_loop/runners/best_of_n.rs` |
| page | The rendered prompt for one function. | `harness/prompts/` |
| model reply | What a model sent back: code blocks, header edits, tool calls. | `harness/model_reply/` |
| feedback | What the next prompt says about the failed attempt. | `harness/model_loop/feedback/` |
| example retrieval | Finding similar verified functions to show the model. | `harness/example_retrieval/` |
| size band | A named range of function sizes in bytes. | `rebyte_core/src/size_bands/` |
| band sweep | Running the model loop over the size bands in order. | `band_sweep/` |
| daemon | The one background process per main checkout that owns the job queue, the scheduler and the database writer. | `daemon/` |
| job | One unit of work the daemon runs for a command. Table `jobs`. | `daemon/jobs/` |
| job kind | The stored word that says which work a job does. | `daemon/job_kinds/` |
| slot | Permission to run one compile or one emulation; the scheduler hands slots out fairly across jobs. | `slot_scheduler/` |
| memory gate | The check that holds new work back while memory pressure is high. | `slot_scheduler/memory_gate.rs` |
| workspace | Where things are on disk: the repository root, checkouts, tracked data, machine state. | `rebyte_core/src/workspace/` |
| checkout | A working copy: the main checkout or a worktree under `.worktrees/`. | `rebyte_core/src/workspace/checkouts.rs` |
| workstation | The machine-local `.rebyte/` runtime directory and `.workstation/` (`reference/`, `scratch/`) folder (never tracked), plus the setup that prepares them. | `workstation_setup/` |
| Ghidra database | The Ghidra analysis of orig as SQLite: functions, pseudo-C, call graph, vtables, RTTI. File `analysis.db`. | `rebyte_storage/src/ghidra_db/` |
| Ghidra data | The same data shaped for prompts and generators. | `ghidra_data/` |
| history tables | `jobs` and `calls`: never dropped, never rebuilt. | `rebyte_storage/src/schema/` |
| rebuildable tables | Every other table: rebuilt from the operation log or recomputed. | same |
| call log | The `calls` table: one row per model call with stage, model, tokens, cost and outcome. | `harness/call_log.rs`, `rebyte_storage/src/calls.rs` |
| operation log | The signed, ordered record of every change to the shared project data; the `log_*` tables derive from it. | `rebyte_storage/src/oplog/` |
| UI | The desktop window. | `rebyte_ui` |
| UI data | The data model the UI and the watch command read. | `rebyte_core/src/ui_data/` |
| status table, status images | The output of the status command, and the four images under `/documentation/status/`. | `status/` |
| law | A repository rule with a checker that runs in CI. | `tools/xtask/src/laws/` |

## Stages

Identifiers, documentation, and on-screen labels use the stage name. The stored string in `calls.level` never changes; `CallStage` translates on read and write.

| Stage | What it does | Stored string |
|---|---|---|
| pattern generation | Deterministic recognisers try fixed machine-code patterns before any model call | never stored |
| clone propagation | Copies the C++ of an accepted function with the same instruction skeleton | never stored |
| header writing (`CallStage::Header`) | A model writes the class header, up to three tries | `H` |
| model step 1 (`CallStage::ModelStep(1)`) | Escalation step 1: cheapest model, small functions only | `L1` |
| model step 2 | Escalation step 2 | `L2` |
| model step 3 | Escalation step 3 | `L2h` |
| model step 4 | Escalation step 4 | `L2p` |
| model step 5 | Escalation step 5 of the built-in Claude preset | `L2x` |
| model step 6 | Escalation step 6 of the built-in Claude preset | `L2f` |
| model step n | Step n (5 or more) of a custom step list | `L2s<n>` (no rows yet) |
| agent session (`CallStage::Agent`) | Multi-turn agent with check and inspect tools and a budget of checker runs | `L3` |

`CallStage` in `rebyte_storage/src/records/calls.rs` is the single mapping between stored strings and stage values (`parse`, `as_stored`, `display_name`, ordering, and an `Other(String)` variant for unknown values). Step 5 is stored as `L2x` in the built-in Claude preset or `L2s5` in a custom step list; `CallStage::parse` accepts both.

## Stored Function States

The stored state words in unit files and `state.db` stay fixed. Documentation uses the field term where one exists.

| Stored state | Field term | Note |
|---|---|---|
| `identical` | match | rebuilt bytes equal orig |
| `equivalent` | effective match | differs, proven to behave the same |
| `generated` | none | written by the pattern generator, without a model. It is not "synthetic". |
| `library` | library | third-party function |
| `open` | none | not accepted yet; covers stubs (never tried) and failed tries |
| `review`, `parked` | none | needs a person; set aside |
| table `skipped_addrs` | synthetic | compiler-generated functions and thunks that are not compared |
