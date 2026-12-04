#![forbid(unsafe_code)]
//! Standalone repository status SVG report generator (`rebyte-report`).

mod report;
mod svg;

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use rebyte_core::db_access as store;

#[derive(Parser)]
#[command(
    name = "rebyte-report",
    version,
    about = "Generate documentation/status/status-*.svg from the operation log in rebyte.db"
)]
struct Cli {
    /// Repository root override (default: discover from cwd/exe via `.repository_root`).
    #[arg(long, value_name = "DIR")]
    root: Option<PathBuf>,

    /// Override the `rebyte.db` SQLite path (runs isolated without touching shared state).
    #[arg(long = "db", value_name = "PATH")]
    db: Option<PathBuf>,

    /// Override the active worktree session name in `rebyte.db` (default: `"main"` or worktree dir).
    #[arg(long, value_name = "NAME")]
    worktree: Option<String>,

    /// Output directory for `status-*.svg` (default: `documentation/status`).
    #[arg(value_name = "DIR", default_value = "documentation/status")]
    out_dir: PathBuf,
}

fn main() -> ExitCode {
    match run() {
        Ok(0) => ExitCode::SUCCESS,
        Ok(code) => ExitCode::from(code as u8),
        Err(err) => {
            eprintln!("rebyte-report: {err}");
            ExitCode::FAILURE
        }
    }
}

fn resolve_root(override_root: Option<PathBuf>) -> Result<PathBuf, String> {
    match override_root {
        Some(path) => Ok(path),
        None => rebyte_core::workspace::root().map_err(|e| e.to_string()),
    }
}

fn run() -> Result<i32, String> {
    let cli = Cli::parse();
    store::init_overrides(store::StorageOverrides {
        db_path: cli.db,
        export_db_path: None,
        worktree: cli.worktree,
        use_ipc_freshness: false,
    });
    let root = resolve_root(cli.root)?;
    report::run(&root, &cli.out_dir)
}
