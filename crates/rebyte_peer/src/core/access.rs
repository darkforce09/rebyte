//! How the peer code reaches the local operation log, and the membership rules it applies.

use rebyte_storage::{Database, PeerId, VersionVector};

use crate::error::{Error, Result};

/// Runs a closure against the local `rebyte.db`. The daemon routes it through its writer thread;
/// a CLI process opens the database directly.
pub trait LogAccess: Clone + Send + Sync + 'static {
    fn run<T, F>(&self, f: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&Database) -> rebyte_storage::Result<T> + Send + 'static;
}

/// Runs `f` on a blocking thread.
pub(crate) async fn call<S, T, F>(log: &S, f: F) -> Result<T>
where
    S: LogAccess,
    T: Send + 'static,
    F: FnOnce(&Database) -> rebyte_storage::Result<T> + Send + 'static,
{
    let log = log.clone();
    tokio::task::spawn_blocking(move || log.run(f))
        .await
        .map_err(|e| Error::Access(e.to_string()))?
}

/// What a remote key may do on this machine, decided from the local log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rights {
    /// The remote may receive our operations.
    pub(crate) read: bool,
    /// We apply operations the remote sends.
    pub(crate) write: bool,
}

/// Active members may read and write. While the log has no members at all, the inviter named in
/// `peer.json` may write (the joining pull) but not read.
pub(crate) async fn rights<S: LogAccess>(
    log: &S,
    remote: PeerId,
    inviter: Option<PeerId>,
) -> Result<Rights> {
    let peers = call(log, |db| db.oplog().peers()).await?;
    let member = peers.iter().any(|p| p.peer == remote && p.active);
    let joining = peers.is_empty() && inviter == Some(remote);
    Ok(Rights {
        read: member,
        write: member || joining,
    })
}

/// Active members other than `me`.
pub(crate) async fn other_members<S: LogAccess>(log: &S, me: PeerId) -> Result<Vec<PeerId>> {
    let peers = call(log, |db| db.oplog().peers()).await?;
    Ok(peers
        .into_iter()
        .filter(|p| p.active && p.peer != me)
        .map(|p| p.peer)
        .collect())
}

pub(crate) async fn vector<S: LogAccess>(log: &S) -> Result<VersionVector> {
    call(log, |db| db.oplog().version_vector()).await
}
