//! CLI `setup` command dispatch.

use std::path::PathBuf;

use clap::Args;

use crate::Error;

/// Parsed CLI options for the `setup` command.
#[derive(Args)]
pub(crate) struct SetupArgs {
    /// Accept Microsoft's Visual Studio licence terms (needed to download MSVC).
    #[arg(long)]
    pub(super) accept_msvc_license: bool,
    /// Folder holding the pinned target executable.
    #[arg(long)]
    pub(super) engine: Option<PathBuf>,
    /// The Ghidra export folder of the target executable.
    #[arg(long)]
    pub(super) export: Option<PathBuf>,
    /// Contributor name stored in `.rebyte/config/config.json` (e.g. Sam or David).
    #[arg(long)]
    pub(super) owner: Option<String>,
    /// Force rebuilding `.rebyte/db/ghidra.db` even if it already matches its pin in the operation log.
    #[arg(long)]
    pub(super) rebuild_export_db: bool,
    /// Local Kuna repository path to build and stage under `.rebyte/tools/kuna/` (default: sibling checkout or clone).
    #[arg(long)]
    pub(super) kuna_src: Option<PathBuf>,
}

/// Runs workstation setup with the parsed CLI flags.
pub(super) fn run(args: SetupArgs) -> Result<i32, Error> {
    crate::systems::workstation_setup::run(&crate::systems::workstation_setup::SetupOptions {
        accept_msvc_license: args.accept_msvc_license,
        engine: args.engine,
        export: args.export,
        owner: args.owner,
        rebuild_export_db: args.rebuild_export_db,
        kuna_src: args.kuna_src,
    })
}
