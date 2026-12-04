//! Connects a checkout to `rebyte_peer` and implements the `rebyte peer`, `rebyte relay`,
//! and `rebyte data` workflows.

mod cache_commands;
mod data_commands;
mod data_file;
mod node;
mod peer_commands;
#[cfg(test)]
mod tests;

pub use cache_commands::{peer_cache_status, peer_cache_sync};
pub use data_commands::{data_at, data_export, data_id, data_import, data_mark};
pub use node::{CheckoutLog, ExitSync, PeerSetup, daemon_running, start_node, sync_now};
pub use peer_commands::{
    peer_id, peer_init, peer_invite, peer_join, peer_list, peer_remove, peer_set, peer_set_role,
    peer_status, peer_sync, run_relay,
};
