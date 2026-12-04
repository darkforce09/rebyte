//! Native Windows and sharded Linux Wine execution layer for pinned MSVC tools.

pub(in crate::engines::msvc) mod install_cleanup;
pub(in crate::engines::msvc) mod run_tool;
pub(in crate::engines::msvc) mod wine_launcher;
pub(in crate::engines::msvc) mod wine_shards;

pub use install_cleanup::neutralize_vctip;
pub use run_tool::{run_tool, run_tool_in, run_tool_with, run_tool_with_timeout};
pub use wine_launcher::{
    Launcher, ensure_wineserver_warm_with, launcher, launcher_for, warm_wineserver,
};
pub use wine_shards::{warm_all_wine_shards, wine_shard_count};
