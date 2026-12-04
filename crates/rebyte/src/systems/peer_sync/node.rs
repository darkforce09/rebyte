//! Glue between a checkout and `rebyte_peer`: log access, the peer key, `peer.json`, the daemon's
//! node and the one-shot sync a CLI write does on exit when no daemon runs.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use rebyte_core::daemon_ipc::daemon_files as lock;
use rebyte_core::daemon_ipc::daemon_lock::is_app_lock_held;
use rebyte_core::{db_access as store, workspace};
use rebyte_peer::{FsCacheStore, LogAccess, Node, NodeOptions, OneShot, Outcome, PeerConfig};
use rebyte_storage::{Database, PeerKey};

use super::cache_commands::NodePeerBlobFetcher;
use crate::Error;
use crate::systems::verify::service::install_peer_blob_fetcher;

/// How long a CLI command waits for each peer when it syncs on exit.
const EXIT_SYNC_TIMEOUT: Duration = Duration::from_secs(5);

/// The checkout's `rebyte.db`, reached through the daemon's writer thread when one is installed,
/// or opened directly by a CLI process.
#[derive(Clone)]
pub struct CheckoutLog {
    db_path: PathBuf,
}

impl CheckoutLog {
    /// The log of the checkout at `root` (honours `--db`).
    pub fn for_root(root: &Path) -> Self {
        Self {
            db_path: store::db_path_for(root),
        }
    }
}

impl LogAccess for CheckoutLog {
    fn run<T, F>(&self, f: F) -> rebyte_peer::Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&Database) -> rebyte_storage::Result<T> + Send + 'static,
    {
        store::write_db_at(&self.db_path, move |db| f(db))
            .map_err(|e| rebyte_peer::Error::Access(e.to_string()))
    }
}

/// This machine's peer key and `peer.json`.
pub struct PeerSetup {
    pub key: PeerKey,
    pub config: PeerConfig,
    pub config_path: PathBuf,
}

impl PeerSetup {
    /// Loads the key (creating it when missing) and `peer.json` for the checkout at `root`.
    pub fn load(root: &Path) -> Result<Self, Error> {
        let config_path = workspace::peer_config_path_for(root);
        Ok(Self {
            key: PeerKey::load_or_create(&workspace::peer_key_path_for(root))?,
            config: PeerConfig::load(&config_path)?,
            config_path,
        })
    }

    /// Writes `peer.json` back.
    pub fn save(&self) -> Result<(), Error> {
        Ok(self.config.save(&self.config_path)?)
    }
}

/// True while a daemon holds this checkout's lock (it then owns the peer endpoint).
pub fn daemon_running(root: &Path) -> bool {
    let main = workspace::resolve_path(&workspace::main_checkout(root));
    is_app_lock_held(&lock::app_lock_path_for(&main))
}

/// Starts the daemon's peer node when `peer.json` names a relay or addresses, or asks for the relay.
pub async fn start_node(main_checkout: &Path) -> Option<Node> {
    let setup = match PeerSetup::load(main_checkout) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("rebyte daemon: peer sync off: {e}");
            return None;
        }
    };
    if !setup.config.is_networked() && setup.config.serve_relay.is_none() {
        return None;
    }
    let options = NodeOptions {
        seed: setup.key.seed(),
        config: setup.config,
        status_path: Some(workspace::peer_status_path_for(main_checkout)),
    };
    let log = CheckoutLog::for_root(main_checkout);
    let cache_store = FsCacheStore::new(
        log.clone(),
        workspace::peer_obj_cache_dir_for(main_checkout),
    );
    match Node::start_with_cache(log, cache_store, options).await {
        Ok(node) => {
            install_peer_blob_fetcher(Some(Arc::new(NodePeerBlobFetcher::new(
                node.cache_client(),
            ))));
            Some(node)
        }
        Err(e) => {
            eprintln!("rebyte daemon: peer sync off: {e}");
            None
        }
    }
}

/// Runs one sync with `targets` (default: every other member) from this process.
pub fn sync_now(
    root: &Path,
    setup: &PeerSetup,
    targets: Option<Vec<rebyte_storage::PeerId>>,
    what: OneShot,
    timeout: Duration,
) -> Result<Vec<Outcome>, Error> {
    Ok(rebyte_peer::run_blocking(
        CheckoutLog::for_root(root),
        setup.key.seed(),
        &setup.config,
        targets,
        what,
        timeout,
    )?)
}

/// Remembers the log's stamp before a command so the command's writes can be synced on exit.
pub struct ExitSync {
    root: PathBuf,
    before: String,
}

impl ExitSync {
    /// `None` unless this machine is networked; no network or database work happens otherwise.
    pub fn arm() -> Option<Self> {
        let root = workspace::root().ok()?;
        let config = PeerConfig::load(&workspace::peer_config_path_for(&root)).ok()?;
        if !config.is_networked() {
            return None;
        }
        let before = stamp(&root)?;
        Some(Self { root, before })
    }

    /// Syncs once when the command wrote operations and no daemon will push them.
    pub fn finish(self) {
        if stamp(&self.root).is_none_or(|now| now == self.before) || daemon_running(&self.root) {
            return;
        }
        let outcomes = PeerSetup::load(&self.root)
            .and_then(|setup| sync_now(&self.root, &setup, None, OneShot::Sync, EXIT_SYNC_TIMEOUT));
        match outcomes {
            Ok(outcomes) => {
                for o in outcomes {
                    let short = &o.peer.to_hex()[..16];
                    match o.result {
                        Ok(r) => eprintln!(
                            "rebyte peer: synced with {short}: {} sent, {} received",
                            r.sent, r.received
                        ),
                        Err(e) => eprintln!("rebyte peer: {short} offline ({e}); sync later"),
                    }
                }
            }
            Err(e) => eprintln!("rebyte peer: sync skipped: {e}"),
        }
    }
}

fn stamp(root: &Path) -> Option<String> {
    let path = store::db_path_for(root);
    let db = Database::open_ro(&path).ok()?;
    db.oplog().stamp().ok()
}
