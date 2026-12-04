//! Top-level CLI argument definitions and subcommand enum.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

use super::llm::LlmAction;
pub(crate) use super::subcommand_arguments::{
    ConfigAction, DaemonAction, DebugAction, EmbedAction, InspectAction, JobsAction, PoolsAction,
    WaiveAction, WorktreeAction,
};
use super::value_parsers::parse_positive_usize;
use super::{c2, claim, diff, generate, graph, library, objdiff, peer, setup, verify};
use crate::systems::agent_session::AgentArgs;
use crate::systems::band_sweep::SweepArgs;
use crate::systems::doctor::DoctorArgs;
use crate::systems::model_loop::RunArgs;
use crate::systems::trial::TrialArgs;

/// Reconstruct the engine's C++ and check every function against the game.
#[derive(Parser)]
#[command(name = "rebyte", version, about, args_override_self = true)]
pub(crate) struct Cli {
    /// Concurrent `cl.exe` processes (for `rebyte daemon` or `--db` standalone; default 6 on Linux).
    #[arg(long, global = true)]
    pub(crate) compile_jobs: Option<usize>,
    /// Override the `rebyte.db` SQLite path (runs isolated in-process without touching shared state).
    #[arg(long = "db", global = true, value_name = "PATH")]
    pub(crate) db: Option<PathBuf>,
    /// Override the read-only `ghidra.db` SQLite path.
    #[arg(long = "export-db", global = true, value_name = "PATH")]
    pub(crate) export_db: Option<PathBuf>,
    /// Override the active worktree session name in `rebyte.db` (default: `"main"` or worktree dir).
    #[arg(long, global = true, value_name = "NAME")]
    pub(crate) worktree: Option<String>,
    /// Submit mutating/heavy work to `rebyte daemon`, print the job id, and exit without waiting.
    #[arg(long, global = true)]
    pub(crate) detach: bool,
    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Prepare this clone (compiler presence/pins, game paths, ghidra.db, owner).
    Setup(setup::SetupArgs),
    /// Run workstation diagnostics (Kuna, MSVC, 4-DB split, daemon build ID, stale reviews).
    Doctor(DoctorArgs),
    /// Functions and bytes per state, per area.
    Status {
        /// An area or a class.
        name: Option<String>,
    },
    /// Re-check reconstructed functions against the game.
    Verify(verify::VerifyArgs),
    /// Export standalone Win64 COFF `.obj` pairs and `objdiff.json` for one function.
    Objdiff(objdiff::ObjdiffArgs),
    /// Trace the MSVC back end (scheduler, register allocator, frame packer) on one function.
    C2 {
        #[command(subcommand)]
        action: c2::C2Action,
    },
    /// Diff one rebuilt function against the game: bytes, regions, structural audit, Kuna.
    Diff {
        #[command(subcommand)]
        action: diff::DiffAction,
    },
    /// Run a read-only fixed-dataset A/B benchmark across context/model variants.
    Trial(TrialArgs),
    /// Inspect global call-graph readiness, SCC cycles, and topological levels.
    Graph {
        #[command(subcommand)]
        action: graph::GraphAction,
    },
    /// Work on the open functions of a class or an area.
    Run(RunArgs),
    /// Run phased byte-size sweeps or list band progress.
    Sweep(SweepArgs),
    /// List, find free, add, or drop area + byte-size claims.
    Claim(claim::ClaimArgs),
    /// Project members, invitations and peer-to-peer sync of the operation log.
    Peer {
        #[command(subcommand)]
        action: peer::PeerAction,
    },
    /// Run the relay peers connect through (plain HTTP over TCP; forward this port).
    Relay {
        /// Address and TCP port to listen on.
        #[arg(long, default_value = "0.0.0.0:3340")]
        bind: std::net::SocketAddr,
    },
    /// Data states: the ids commit trailers (`Rebyte-Data:`) carry, and loading one.
    Data {
        #[command(subcommand)]
        action: super::data::DataAction,
    },
    /// Show or change the project configuration held in the operation log.
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    /// Query `rebyte.db` and `ghidra.db` (stats, units, functions, verdicts, calls, similar examples).
    Inspect {
        #[command(subcommand)]
        action: InspectAction,
    },
    /// Print a job's log file (`.rebyte/logs/job-<id>.log`).
    Logs {
        /// Job id.
        job: i64,
        /// Keep printing new lines until the job is no longer queued or running.
        #[arg(long)]
        follow: bool,
        /// Include `DEBUG` lines (provider pacing waits, transport retries, pool trips).
        #[arg(long)]
        debug: bool,
    },
    /// Maintain the call record (`trace.db`).
    Debug {
        #[command(subcommand)]
        action: DebugAction,
    },
    /// Dry-run model calls: print the exact prompt and request, or the resolved escalation ladder.
    Llm {
        #[command(subcommand)]
        action: LlmAction,
    },
    /// Backfill full-corpus semantic function embeddings in `rebyte.db`.
    Embed {
        #[command(subcommand)]
        action: EmbedAction,
    },
    /// Match open library functions against pinned MSVC `.lib` archives or
    /// compiled vendor sources, marking verified matches as `library`.
    Library(library::LibraryArgs),
    /// Run deterministic pattern function generators with 0 LLM tokens.
    Generate(generate::GenerateArgs),
    /// Run the interactive agent session with checker and inspection tools.
    Agent(AgentArgs),
    /// Inspect, sign, list, or revoke waivers for unreachable instructions.
    Waive {
        #[command(subcommand)]
        action: WaiveAction,
    },
    /// Give a recipe row of its own to a block of code that a function jumps to and the
    /// export counted into that function (the function's bytes then reach past the next row).
    Split {
        /// Areas or classes.
        #[arg(required = true)]
        names: Vec<String>,
        /// Show what would be split without recording anything.
        #[arg(long)]
        dry_run: bool,
    },
    /// Run or control the headless `rebyte daemon` engine host (sole `rebyte.db` writer + scheduler).
    Daemon {
        /// Idle exit timeout in seconds when running headless (`0` disables idle exit).
        #[arg(long, value_name = "SECS")]
        idle_timeout: Option<u64>,
        /// Internal flag set when clients auto-start `rebyte daemon` (enables `rebyte.db` idle timeout).
        #[arg(long, hide = true)]
        auto_started: bool,
        #[command(subcommand)]
        action: Option<DaemonAction>,
    },
    /// Open the native GUI client (connects to `rebyte daemon` via `subscribe`, reads `rebyte.db` RO).
    Ui {
        /// Repository checkout (default: auto-discover from current directory).
        #[arg(long, value_name = "PATH")]
        repo: Option<PathBuf>,
    },
    /// List persistent jobs from `rebyte.db` (`queued`, `running`, `paused`, `cancelled`, `done`),
    /// or show one job's parameters, progress and workers.
    Jobs {
        #[command(subcommand)]
        action: Option<JobsAction>,
        /// Filter jobs by state (`queued`, `running`, `paused`, `cancelled`, `done`).
        #[arg(long, value_parser = ["queued", "running", "paused", "cancelled", "done"])]
        state: Option<String>,
        /// Output machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Cancel running or queued jobs (`--job ID`, `--worktree NAME`, or `--all`; default: current worktree).
    Stop {
        /// Cancel one specific job by ID.
        #[arg(long, value_name = "ID", conflicts_with = "all")]
        job: Option<i64>,
        /// Cancel jobs across every worktree.
        #[arg(long, conflicts_with = "job")]
        all: bool,
        /// Kill running child process groups immediately (default stops gracefully after the current step/unit).
        #[arg(long)]
        now: bool,
    },
    /// Pause running or queued jobs (resumable via `rebyte resume`).
    Pause {
        /// Pause one specific job by ID.
        #[arg(long, value_name = "ID", conflicts_with = "all")]
        job: Option<i64>,
        /// Pause jobs across every worktree.
        #[arg(long, conflicts_with = "job")]
        all: bool,
        /// Kill running child process groups immediately and park the job as `paused` (default pauses gracefully).
        #[arg(long)]
        now: bool,
    },
    /// Resume paused jobs; one job can resume with another worker count or ladder.
    Resume {
        /// Resume one specific paused job by ID.
        #[arg(long, value_name = "ID", conflicts_with = "all")]
        job: Option<i64>,
        /// Resume paused jobs across every worktree.
        #[arg(long, conflicts_with = "job")]
        all: bool,
        /// Units worked at the same time from now on.
        #[arg(long, value_name = "N", requires = "job", conflicts_with = "all", value_parser = parse_positive_usize)]
        jobs: Option<usize>,
        /// Ladder from now on (replaces a `--model` selection).
        #[arg(long, value_name = "NAME", requires = "job", conflicts_with = "all")]
        ladder: Option<String>,
    },
    /// List quota groups paused after failing calls, or clear one.
    Pools {
        #[command(subcommand)]
        action: Option<PoolsAction>,
    },
    /// List or clean up worktree sessions stored in `rebyte.db`.
    Worktree {
        #[command(subcommand)]
        action: WorktreeAction,
    },
    /// Sync recipe telemetry in-process and print JSON progress snapshots.
    Watch {
        /// Repository checkout (default: auto-discover from current directory).
        #[arg(long, value_name = "PATH")]
        repo: Option<PathBuf>,
        /// Sync once and print one formatted snapshot instead of watching continuously.
        #[arg(long)]
        once: bool,
    },
}
