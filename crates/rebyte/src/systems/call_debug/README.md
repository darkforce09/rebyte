# call_debug

Reads back what the model calls recorded, so prompts and settings can be tuned from data instead of guesses.

- **Database inspection** (`inspect.rs`, `rebyte inspect stats|unit|fn|verdict|claims|waivers|worktrees|similar`): read-only SQLite and similarity queries routed from thin `cli/inspect.rs`.
- **Call list and one call** (`rebyte inspect calls`, `rebyte inspect call <id>`): the `calls` rows in `rebyte.db`, filtered by provider, model, effort, outcome, job, ladder or address; one call shows every stored column and which texts `trace.db` holds for it, and `--prompt`, `--reply`, `--feedback` or `--request` prints that text exactly as it was sent or received.
- **History** (`rebyte inspect history <0x14…>`): every attempt on one function in order, across jobs and worktrees.
- **Tuning** (`rebyte inspect tuning --by …`, `tuning.rs`): groups rows by provider, model, effort, size band, ladder step or profile hash and reports first-try pass rate, pass rate per step, attempts to accept, tokens and cost per accepted function, and error and truncation rates. Each figure is a plain count over the rows (the module docs state the SQL it equals), so a hand-written query can check it. `--checker current` keeps only rows judged by the checker of the newest cached verdict, so rates stay comparable after a checker change.
- **Job logs** (`rebyte logs <job>`, `logs.rs`): prints `.rebyte/logs/job-<id>.log`, which the daemon writes for every job (timestamped, levelled; provider internals at `DEBUG`, hidden unless `--debug`); `--follow` keeps printing until the job leaves `queued`/`running`.
- **Prune** (`rebyte debug prune --older-than DAYS`): deletes the `trace.db` texts of old calls and every text no remaining call refers to; the `calls` rows themselves are permanent.

Where the data comes from: `engines/llm/call_log` writes one `calls` row per model call (every best-of-N sample included) and its texts into `trace.db` in the same transaction.
