//! Command-line parsing and thin top-level dispatch; one file per command.

mod agent;
mod arguments;
mod c2;
mod claim;
mod config;
mod daemon;
mod data;
mod diff;
mod doctor;
mod embed;
mod generate;
mod graph;
mod inspect;
mod job_show;
mod jobs;
mod library;
mod llm;
mod objdiff;
mod peer;
mod run;
mod setup;
mod split;
mod status;
mod subcommand_arguments;
mod submit_job;
mod sweep;
mod trial;
mod ui;
mod value_parsers;
mod verify;
mod waive;
mod watch;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use clap::Parser;
use rebyte_core::daemon_ipc::ControlAction;
use rebyte_core::db_access as store;

use crate::Error;
use arguments::{Cli, Command, DebugAction, JobsAction, PoolsAction};
use data::DataAction;
use peer::PeerAction;

use crate::systems::peer_sync::ExitSync;

pub use ui::launch_ui;

/// Shared global CLI flags passed to individual command dispatchers.
pub(super) struct RunContext {
    pub(super) standalone: bool,
    pub(super) detach: bool,
    pub(super) explicit_worktree: Option<String>,
    pub(super) compile_jobs: Option<usize>,
}

fn finish_code(code: i32) -> Result<(), Error> {
    if code == 0 {
        Ok(())
    } else {
        std::process::exit(code);
    }
}

/// Parses the command line and executes the selected subcommand.
pub fn run() -> Result<(), Error> {
    let cli = Cli::parse();
    let standalone = cli.db.is_some();
    let ctx = RunContext {
        standalone,
        detach: cli.detach,
        explicit_worktree: cli.worktree.clone(),
        compile_jobs: cli.compile_jobs,
    };

    store::init_overrides(store::StorageOverrides {
        db_path: cli.db,
        export_db_path: cli.export_db,
        worktree: cli.worktree,
        use_ipc_freshness: !standalone,
    });
    if standalone && ctx.compile_jobs.is_some() {
        crate::runtime::slot_scheduler::install_global(Arc::new(
            crate::runtime::slot_scheduler::Scheduler::with_compile_slots(ctx.compile_jobs),
        ));
    }

    let exit_sync = match &cli.command {
        Command::Daemon { .. }
        | Command::Relay { .. }
        | Command::C2 { .. }
        | Command::Ui { .. }
        | Command::Watch { .. }
        | Command::Trial(_)
        | Command::Diff { .. }
        | Command::Doctor(crate::systems::doctor::DoctorArgs {
            fix_stale: false, ..
        })
        | Command::Peer {
            action:
                PeerAction::Join { .. }
                | PeerAction::Sync
                | PeerAction::Status
                | PeerAction::Cache { .. },
        }
        | Command::Data {
            action: DataAction::Id | DataAction::At { .. } | DataAction::Export { .. },
        } => None,
        _ if standalone => None,
        _ => ExitSync::arm(),
    };

    let code = match cli.command {
        Command::Daemon {
            idle_timeout,
            auto_started,
            action,
        } => daemon::run_daemon_cmd(idle_timeout, auto_started, ctx.compile_jobs, action)?,
        Command::Ui { repo } => ui::launch_ui(repo.as_deref(), ctx.explicit_worktree)?,
        Command::Jobs {
            action: Some(JobsAction::Show { id, json }),
            ..
        } => job_show::run(id, json)?,
        Command::Jobs {
            action: None,
            state,
            json,
        } => jobs::run_jobs(ctx.explicit_worktree.as_deref(), state.as_deref(), json)?,
        Command::Stop { job, all, now } => jobs::run_control(
            ControlAction::Cancel,
            job,
            ctx.explicit_worktree.as_deref(),
            all,
            now,
        )?,
        Command::Pause { job, all, now } => jobs::run_control(
            ControlAction::Pause,
            job,
            ctx.explicit_worktree.as_deref(),
            all,
            now,
        )?,
        Command::Resume {
            job: Some(id),
            jobs: workers,
            ladder,
            ..
        } if workers.is_some() || ladder.is_some() => jobs::run_resume_job(id, workers, ladder)?,
        Command::Resume { job, all, .. } => jobs::run_control(
            ControlAction::Resume,
            job,
            ctx.explicit_worktree.as_deref(),
            all,
            false,
        )?,
        Command::Pools { action } => jobs::run_pools(action.unwrap_or(PoolsAction::List))?,
        Command::Worktree { action } => jobs::run_worktree(action, ctx.detach)?,
        Command::Setup(args) => setup::run(args)?,
        Command::Doctor(args) => doctor::run(args)?,
        Command::Status { name } => status::run(name)?,
        Command::Verify(args) => verify::run(args, &ctx)?,
        Command::Objdiff(args) => objdiff::run(args)?,
        Command::C2 { action } => c2::run(action, &ctx)?,
        Command::Diff { action } => diff::run(action, ctx.explicit_worktree.clone())?,
        Command::Trial(args) => trial::run(args)?,
        Command::Graph { action } => graph::run(action)?,
        Command::Run(args) => run::run(args, &ctx)?,
        Command::Sweep(args) => sweep::run(args, &ctx)?,
        Command::Claim(args) => claim::run(args, &ctx)?,
        Command::Config { action } => config::run(action)?,
        Command::Data { action } => data::run(action)?,
        Command::Peer { action } => peer::run(action)?,
        Command::Relay { bind } => peer::run_relay(bind)?,
        Command::Inspect { action } => inspect::run(action)?,
        Command::Logs { job, follow, debug } => {
            crate::systems::call_debug::show_job_log(job, follow, debug)?
        }
        Command::Debug {
            action: DebugAction::Prune { older_than },
        } => crate::systems::call_debug::prune(older_than)?,
        Command::Llm { action } => llm::run(action)?,
        Command::Embed { action } => embed::run(action, ctx.detach)?,
        Command::Library(args) => library::run(args, &ctx)?,
        Command::Generate(args) => generate::run(args, &ctx)?,
        Command::Agent(args) => agent::run(args, &ctx)?,
        Command::Waive { action } => waive::run(action, &ctx)?,
        Command::Split { names, dry_run } => split::run(names, dry_run, &ctx)?,
        Command::Watch { repo, once } => watch::run(repo, once, ctx.explicit_worktree)?,
    };
    if let Some(sync) = exit_sync {
        sync.finish();
    }
    finish_code(code)
}
