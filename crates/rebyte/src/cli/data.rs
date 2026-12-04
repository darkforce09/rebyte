//! Thin CLI dispatch for `rebyte data id|mark|at|export|import`.

use std::path::PathBuf;
use std::time::Duration;

use clap::Subcommand;

use crate::Error;
use crate::systems::peer_sync;

#[derive(Subcommand)]
pub(crate) enum DataAction {
    /// Print the id of the current data state (what a commit made now would carry).
    Id,
    /// Record the current data state so every peer can resolve it, and print its id.
    Mark,
    /// Load the data state `id`: print what it holds, or write it as a database file.
    At {
        /// A data state id from a `Rebyte-Data:` commit trailer.
        id: String,
        /// Write a new `rebyte.db` holding exactly that state (for `rebyte-report --db`).
        #[arg(long, value_name = "PATH")]
        out: Option<PathBuf>,
        /// Keep syncing with members for up to this many seconds while the state is unknown.
        #[arg(long, value_name = "SECS", default_value_t = 0)]
        wait: u64,
    },
    /// Write the operation log to a JSON file for a machine the network does not reach.
    Export {
        /// The file to write (`name.1.json`, `name.2.json`, ... with `--max-ops`).
        file: PathBuf,
        /// An export file from the other machine: leave out what that machine already holds.
        #[arg(long, value_name = "FILE")]
        have: Option<PathBuf>,
        /// Split the export into files of at most this many operations.
        #[arg(long, value_name = "N")]
        max_ops: Option<usize>,
    },
    /// Apply files written by `rebyte data export` on another machine.
    Import {
        /// The export files; the parts of one export may be given in any order.
        #[arg(required = true, value_name = "FILE")]
        files: Vec<PathBuf>,
    },
}

pub(super) fn run(action: DataAction) -> Result<i32, Error> {
    match action {
        DataAction::Id => peer_sync::data_id(),
        DataAction::Mark => peer_sync::data_mark(),
        DataAction::At { id, out, wait } => peer_sync::data_at(&id, out, Duration::from_secs(wait)),
        DataAction::Export {
            file,
            have,
            max_ops,
        } => peer_sync::data_export(&file, have.as_deref(), max_ops),
        DataAction::Import { files } => peer_sync::data_import(&files),
    }
}
