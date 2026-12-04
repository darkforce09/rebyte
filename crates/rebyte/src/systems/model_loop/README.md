# model_loop

Escalating write-compile-check-retry pipeline (`rebyte run`) that drives candidate generation for open functions across serial and intra-unit parallel runners and hands unresolved functions off to `systems/agent_session/`.

## Structure

- **state/**: Run and worker job options (`options.rs`), and warm intra-unit session state (`resumed_session.rs`).
- **stages/**: Prompt-page assembly (`function_page.rs`), serial candidate compilation/check/noinline retry (`function_check.rs`), bounded timeout retry (`timeout_retry.rs`), try logging/reporting (`try_report.rs`), and one-way escalation to `systems/agent_session/` (`agent_escalation.rs`).
- **fixers/**: Re-export facade over pure reply/guard fixers (`engines/llm/model_reply/`), opt-in diff-aimed near-miss micro-rewriter (`nmrewrite.rs`), MSVC error hints (`engines/msvc/error_hints.rs`), and attempt feedback (`systems/verify/unit_check/attempt_feedback.rs`).
- **on_accepted/**: Shared post-acceptance persistence and clone/embedding indexing wrapper.
- **runners/**: Top-level batch driver (`run.rs`), per-unit orchestration (`unit_run.rs`), serial and parallel function loops (`function_serial.rs`, `function_parallel.rs`), dependency layering and three-way header merge/rebase (`parallel_functions.rs`), and area git commits (`commit_area.rs`).
- **tests/**: Unit tests for escalation presets, fixers, compaction, header edits, and fake-caller runs.
