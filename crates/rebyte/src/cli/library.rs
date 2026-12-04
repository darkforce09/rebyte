//! CLI `library` command dispatch (third-party archive and vendor-source matching).

use std::path::PathBuf;

use clap::Args;
use serde_json::json;

use super::RunContext;
use super::submit_job::submit_client_job;
use super::value_parsers::parse_positive_usize;
use crate::Error;

/// Parsed CLI options for the `library` command.
#[derive(Args)]
pub(crate) struct LibraryArgs {
    /// Areas or classes to match (e.g. `cpp-runtime`, `zlib`).
    #[arg(required = true)]
    pub(super) names: Vec<String>,
    /// Scan pinned MSVC 14.43 x64 runtime `.lib` archives under `.rebyte/tools/msvc/`.
    #[arg(long)]
    pub(super) msvc: bool,
    /// Additional `.lib` archives to scan (e.g. Windows SDK `libucrt.lib`).
    #[arg(long = "lib", value_name = "FILE")]
    pub(super) libs: Vec<PathBuf>,
    /// Compile `.c`/`.cpp` files under this directory with `cl.exe` and match them.
    #[arg(long, value_name = "DIR")]
    pub(super) source_dir: Option<PathBuf>,
    /// Extra `#include` search directories for `--source-dir`.
    #[arg(long = "include", value_name = "DIR")]
    pub(super) includes: Vec<PathBuf>,
    /// Custom compiler flags for `--source-dir` (default: `/O2 /GS- /fp:fast`).
    #[arg(long)]
    pub(super) flags: Option<String>,
    /// Minimum non-relocation code bytes for Pass-1 seed matches (default 16).
    #[arg(long, default_value_t = crate::systems::library_match::DEFAULT_MIN_BYTES)]
    pub(super) min_bytes: usize,
    /// Pass 4: prove non-byte-identical vendor functions via the emulator.
    #[arg(long)]
    pub(super) emulate: bool,
    /// Per-candidate emulator time budget in seconds for `--emulate` (default 15).
    #[arg(long, default_value_t = 15.0)]
    pub(super) emulate_seconds: f64,
    /// Maximum target function size in bytes considered by `--emulate` (default 4096).
    #[arg(long, default_value_t = 4096)]
    pub(super) emulate_max_bytes: u64,
    /// Show match counts without recording any unit state.
    #[arg(long)]
    pub(super) dry_run: bool,
    /// Parallel threads for archive scanning / compilation.
    #[arg(long, default_value_t = 8, value_parser = parse_positive_usize)]
    pub(super) jobs: usize,
}

/// Dispatches `library` either to the daemon or in-process in standalone mode.
pub(super) fn run(args: LibraryArgs, ctx: &RunContext) -> Result<i32, Error> {
    if !ctx.standalone {
        submit_client_job(
            "library",
            json!({
                "names": args.names,
                "msvc": args.msvc,
                "libs": args.libs,
                "source_dir": args.source_dir,
                "includes": args.includes,
                "flags": args.flags,
                "min_bytes": args.min_bytes,
                "emulate": args.emulate,
                "emulate_seconds": args.emulate_seconds,
                "emulate_max_bytes": args.emulate_max_bytes,
                "dry_run": args.dry_run,
                "jobs": args.jobs,
            }),
            ctx.detach,
        )
    } else {
        crate::systems::library_match::run_match(
            &args.names,
            &crate::systems::library_match::MatchOptions {
                msvc_archive: args.msvc,
                libs: args.libs,
                vendor_source: args.source_dir,
                includes: args.includes,
                flags: args.flags,
                min_bytes: args.min_bytes,
                emulate: args.emulate,
                emulate_seconds: args.emulate_seconds,
                emulate_max_bytes: args.emulate_max_bytes,
                dry_run: args.dry_run,
                jobs: args.jobs,
            },
        )?;
        Ok(0)
    }
}
