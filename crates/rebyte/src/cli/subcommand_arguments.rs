//! Nested subcommand action enums (`daemon`, `waive`, `sync`, `inspect`, `embed`, `worktree`,
//! `debug`).

use clap::Subcommand;

use super::value_parsers::{parse_address, parse_positive_usize};

#[derive(Subcommand)]
pub(crate) enum DaemonAction {
    /// Print status of an already-running `rebyte daemon` (never auto-starts one).
    Status {
        /// Output machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Shut down the running `rebyte daemon` (`--now` kills active child process groups immediately).
    Stop {
        /// Kill running job child process groups immediately instead of finishing gracefully.
        #[arg(long)]
        now: bool,
    },
    /// Read or persist headless `rebyte daemon` configuration stored in `rebyte.db`.
    Config {
        /// Set auto-started idle exit timeout in seconds (`0` disables idle exit; default 300).
        #[arg(long, value_name = "SECS")]
        idle_timeout: Option<u64>,
        /// Output machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub(crate) enum WorktreeAction {
    /// List registered worktree sessions in `rebyte.db`.
    List {
        /// Output machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Delete branch-scoped state for a worktree session in `rebyte.db` (preserving `jobs` and `calls`).
    Remove {
        /// Worktree name under `.worktrees/<NAME>` (cannot be `"main"`).
        name: String,
    },
}

#[derive(Subcommand)]
pub(crate) enum WaiveAction {
    /// Show missed instructions and disassembly context for `review` functions.
    Inspect {
        /// Areas or classes (default: every `review` function in the tree).
        names: Vec<String>,
        /// Inspect only these function addresses (hex).
        #[arg(long = "only", num_args = 1.., value_name = "ADDRESS", value_parser = parse_address)]
        only: Vec<u64>,
    },
    /// Sign a waiver for unreachable instructions (`waiver.sign`) and update the unit.
    Sign {
        /// Area or class containing the function.
        unit: String,
        /// Function address (hex, e.g. `0x1413ac8e0`).
        #[arg(value_parser = parse_address)]
        address: u64,
        /// Explanation of why the missed instructions are unreachable.
        #[arg(long)]
        reason: String,
        /// Contributor signing the waiver (default: `.rebyte/config/config.json`).
        #[arg(long)]
        signer: Option<String>,
        /// Explicit instruction addresses to waive (default: all missed instructions from checker).
        #[arg(long, value_delimiter = ',', value_name = "ADDR", value_parser = parse_address)]
        instructions: Vec<u64>,
        /// Record the waiver and `row.waiver` without settling `review -> equivalent`.
        #[arg(long)]
        no_update: bool,
    },
    /// List signed waivers and audit the units for unsigned waiver entries.
    List {
        /// Output machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Revoke a signed waiver (`waiver.revoke`) and clear the unit row.
    Revoke {
        /// Area or class containing the function.
        unit: String,
        /// Function address (hex).
        #[arg(value_parser = parse_address)]
        address: u64,
    },
}

#[derive(Subcommand)]
pub(crate) enum ConfigAction {
    /// Print every project configuration key, or one key's value.
    Show {
        /// A key such as `target.image_base`.
        key: Option<String>,
    },
    /// Set one key (owner only). Lists are given as JSON arrays.
    Set { key: String, value: String },
}

#[derive(Subcommand)]
pub(crate) enum InspectAction {
    /// Summary counts of units, functions, bytes per state, calls, verdicts, and embeddings.
    Stats {
        #[arg(long)]
        json: bool,
    },
    /// Inspect one unit or area's rows from `rebyte.db`.
    Unit {
        name: String,
        #[arg(long)]
        json: bool,
    },
    /// Inspect one function across `rebyte.db` and `ghidra.db`.
    Fn {
        #[arg(value_parser = parse_address)]
        address: u64,
        #[arg(long)]
        json: bool,
    },
    /// List cached emulator verdicts for one function address.
    Verdict {
        #[arg(value_parser = parse_address)]
        address: u64,
        #[arg(long)]
        json: bool,
    },
    /// List the newest model calls from `rebyte.db`, oldest first, filtered.
    Calls {
        #[arg(long, default_value_t = 20, value_parser = parse_positive_usize)]
        limit: usize,
        #[arg(long, value_parser = parse_address)]
        address: Option<u64>,
        /// Provider id (`claude`, `agy`, `muse`, `muse-api`, `gemini-api`).
        #[arg(long)]
        provider: Option<String>,
        /// Model as stored in `calls.model`.
        #[arg(long)]
        model: Option<String>,
        #[arg(long)]
        effort: Option<String>,
        /// Outcome (`identical`, `differs`, `no-build`, `call-error`, ...).
        #[arg(long)]
        outcome: Option<String>,
        #[arg(long, value_name = "ID")]
        job: Option<i64>,
        #[arg(long)]
        ladder: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Show one model call: its row and stored texts, or one text exactly as sent or received.
    Call {
        id: i64,
        /// Print the prompt text sent.
        #[arg(long, group = "part")]
        prompt: bool,
        /// Print the reply text received.
        #[arg(long, group = "part")]
        reply: bool,
        /// Print the feedback sent back after the try.
        #[arg(long, group = "part")]
        feedback: bool,
        /// Print the request (model, profile, transport; secrets removed).
        #[arg(long, group = "part")]
        request: bool,
        #[arg(long)]
        json: bool,
    },
    /// List every model call on one function, in order.
    History {
        #[arg(value_parser = parse_address)]
        address: u64,
        #[arg(long)]
        json: bool,
    },
    /// Pass rates, attempts, tokens, cost, error and truncation rates per group of calls.
    Tuning {
        /// Comma-separated grouping: provider, model, effort, band, step, profile.
        #[arg(long, default_value = "provider,model,effort")]
        by: String,
        #[arg(long, value_name = "ID")]
        job: Option<i64>,
        /// Only calls logged on or after this UTC date (`YYYY-MM-DD`).
        #[arg(long, value_name = "DATE")]
        since: Option<String>,
        /// Only calls judged by this checker: `current` or a checker digest.
        #[arg(long, value_name = "DIGEST")]
        checker: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// List contributor claims from `rebyte.db`.
    Claims {
        #[arg(long)]
        json: bool,
    },
    /// List signed waivers from `rebyte.db`.
    Waivers {
        #[arg(long)]
        json: bool,
    },
    /// List registered worktrees in `rebyte.db`.
    Worktrees {
        #[arg(long)]
        json: bool,
    },
    /// Show top similar verified functions for an address (optionally comparing ranking modes).
    Similar {
        #[arg(value_parser = parse_address)]
        address: u64,
        /// Compare baseline top-16 prefilter (0.75/0.25) vs full-corpus 0.75/0.25 vs 0.65/0.35.
        #[arg(long)]
        compare_ranking: bool,
        #[arg(long)]
        json: bool,
    },
    /// Show or re-mine recurring MSVC 14.43 compiler insights from local telemetry (`cache.db`).
    Insights {
        /// Re-mine `(failed -> accepted)` call transitions from `telemetry.db` into `cache.db`.
        #[arg(long)]
        mine: bool,
        /// Maximum number of insights to display.
        #[arg(long, value_parser = parse_positive_usize)]
        limit: Option<usize>,
        /// Output machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub(crate) enum EmbedAction {
    /// Backfill missing/stale verified-function embeddings into `rebyte.db` (resumable).
    Backfill {
        /// Explicit Gemini embedding model (default: `rebyte.db` meta or `gemini-embedding-2` fallback).
        #[arg(long)]
        model: Option<String>,
        /// Output vector dimension (default: `rebyte.db` meta `embedding_dim`, initially 256).
        #[arg(long, value_parser = parse_positive_usize)]
        dim: Option<usize>,
        /// Embed at most this many pending functions (for smoke tests).
        #[arg(long, value_parser = parse_positive_usize)]
        limit: Option<usize>,
        /// Count eligible/cached/pending functions without calling the API.
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
pub(crate) enum DebugAction {
    /// Delete the stored texts of calls older than DAYS and every text no call refers to.
    Prune {
        #[arg(long, value_name = "DAYS")]
        older_than: u64,
    },
}

#[derive(Subcommand)]
pub(crate) enum JobsAction {
    /// Parameters, progress and what each worker is on for one job.
    Show {
        /// Job id.
        id: i64,
        /// Output machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub(crate) enum PoolsAction {
    /// Paused quota groups and why (the default).
    List,
    /// Unpause one quota group and reset its failure count.
    Clear {
        /// Quota group (`claude`, `agy-gemini`, ...).
        group: String,
    },
}
