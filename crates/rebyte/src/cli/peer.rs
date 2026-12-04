//! Thin CLI dispatch for `rebyte peer ...` and `rebyte relay`.

use std::net::SocketAddr;

use clap::Subcommand;

use crate::Error;
use crate::systems::peer_sync;

#[derive(Subcommand)]
pub(crate) enum PeerAction {
    /// Start the member list with this machine's key as the first owner (refused once one exists).
    Init {
        /// Display name (default: the owner in `config.json`).
        #[arg(long)]
        name: Option<String>,
    },
    /// Print this machine's peer id; send it to an owner to be invited.
    Id,
    /// Add a member (owner only) and print the ticket that member joins with.
    Invite {
        /// The invitee's peer id (`rebyte peer id` on their machine).
        id: String,
        /// The invitee's display name.
        #[arg(long)]
        name: String,
        /// `member` or `owner`.
        #[arg(long, default_value = "member")]
        role: String,
        /// Relay URL written into the ticket (default: this machine's `relay_url`), e.g. the
        /// public address when this machine reaches the relay over the LAN.
        #[arg(long)]
        relay: Option<String>,
    },
    /// Join with an owner's ticket: saves the relay and pulls the whole log once.
    Join { ticket: String },
    /// Every member ever added, with role and whether still active.
    List,
    /// Remove a member (owner only), by name or peer id.
    Remove { peer: String },
    /// Change a member's role (owner only): `owner` or `member`.
    Role { peer: String, role: String },
    /// Connected members, operations ahead or behind each, and rejected operations.
    Status,
    /// Exchange missing operations with every reachable member now (only without a daemon).
    Sync,
    /// Set a machine-local setting in `peer.json`: `relay-url URL`, `port N`,
    /// `serve-relay ADDR` (the daemon then also runs the relay); `none` clears a value.
    Set { key: String, value: String },
    /// Inspect or synchronize portable `.obj` / verdict caches over `rebyte/cache-blobs/1`.
    Cache {
        #[command(subcommand)]
        action: PeerCacheAction,
    },
}

/// Subcommands of `rebyte peer cache`.
#[derive(Subcommand)]
pub(crate) enum PeerCacheAction {
    /// Print portable `.obj` / verdict cache statistics.
    Status {
        /// Output machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Pull missing portable `.obj` / verdict cache entries from reachable peers (or one peer).
    Sync {
        /// Optional target peer (display name or 64-hex peer id); defaults to all active members.
        peer: Option<String>,
        /// Maximum recent cache entries to query per peer.
        #[arg(long, default_value_t = 256)]
        limit: usize,
    },
}

pub(super) fn run(action: PeerAction) -> Result<i32, Error> {
    match action {
        PeerAction::Init { name } => peer_sync::peer_init(name),
        PeerAction::Id => peer_sync::peer_id(),
        PeerAction::Invite {
            id,
            name,
            role,
            relay,
        } => peer_sync::peer_invite(&id, name, &role, relay),
        PeerAction::Join { ticket } => peer_sync::peer_join(&ticket),
        PeerAction::List => peer_sync::peer_list(),
        PeerAction::Remove { peer } => peer_sync::peer_remove(&peer),
        PeerAction::Role { peer, role } => peer_sync::peer_set_role(&peer, &role),
        PeerAction::Status => peer_sync::peer_status(),
        PeerAction::Sync => peer_sync::peer_sync(),
        PeerAction::Set { key, value } => peer_sync::peer_set(&key, &value),
        PeerAction::Cache { action } => match action {
            PeerCacheAction::Status { json } => peer_sync::peer_cache_status(json),
            PeerCacheAction::Sync { peer, limit } => {
                peer_sync::peer_cache_sync(peer.as_deref(), limit)
            }
        },
    }
}

/// `rebyte relay`: runs the relay server in the foreground.
pub(super) fn run_relay(bind: SocketAddr) -> Result<i32, Error> {
    peer_sync::run_relay(bind)
}
