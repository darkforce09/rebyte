//! The daemon's long-lived peer node: accepts and dials members, pushes every new operation.

use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use iroh::Endpoint;
use iroh::endpoint::Incoming;
use rebyte_storage::{PeerId, VersionVector};
use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::cache::{
    CACHE_ALPN, CacheBlobPayload, CacheOffer, CacheStore, CacheSyncReport, NoopCacheStore,
    fetch_peer_blob, pull_cache_from_peer_async, query_peer_keys, serve_cache_connection,
};
use crate::core::access::{LogAccess, other_members, rights, vector};
use crate::core::config::PeerConfig;
use crate::error::{Result, net};
use crate::sync::session::{self, Mode, RemoteVector, Stream};
use crate::transport::endpoint::{bind, peer_addr, peer_id};
use crate::transport::relay::RelayServer;
use crate::transport::wire::ALPN;

/// How often the node looks for operations written by other processes.
const POLL: Duration = Duration::from_millis(500);
/// How often the node dials members it has no session with.
const REDIAL: Duration = Duration::from_secs(15);
/// How often the status file is rewritten.
const STATUS_EVERY: Duration = Duration::from_secs(2);

/// What `Node::start` needs from the caller.
pub struct NodeOptions {
    /// The peer key's 32-byte seed; the endpoint id is its public key.
    pub seed: [u8; 32],
    pub config: PeerConfig,
    /// Where the node writes its `NodeStatus` for `rebyte peer status`.
    pub status_path: Option<PathBuf>,
}

/// Snapshot the daemon writes for `rebyte peer status`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeStatus {
    pub id: String,
    pub relay_url: Option<String>,
    pub relay_served: Option<SocketAddr>,
    pub addrs: Vec<SocketAddr>,
    pub links: Vec<PeerLink>,
}

/// One connected peer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerLink {
    pub peer: String,
    pub sessions: usize,
    pub remote_vector: Vec<(String, u64)>,
}

type LinksMap = Arc<Mutex<BTreeMap<PeerId, (usize, RemoteVector)>>>;

struct Shared<S, C> {
    log: S,
    cache: C,
    endpoint: Endpoint,
    me: PeerId,
    config: PeerConfig,
    inviter: Option<PeerId>,
    links: LinksMap,
    dialing: Mutex<BTreeSet<PeerId>>,
    changes: watch::Sender<u64>,
    stop: watch::Receiver<bool>,
}

/// Clonable handle exposing live P2P cache fetches over the running daemon's `iroh::Endpoint`
/// without leaking `iroh` types outside `rebyte_peer`.
#[derive(Clone)]
pub struct PeerCacheClient {
    endpoint: Endpoint,
    config: PeerConfig,
    links: LinksMap,
    runtime: tokio::runtime::Handle,
}

impl PeerCacheClient {
    /// Returns the peers currently connected on the operation-log sync transport.
    pub fn connected_peers(&self) -> Vec<PeerId> {
        lock(&self.links).keys().copied().collect()
    }

    /// Queries currently connected peers over `CACHE_ALPN` for which keys in `keys` they hold.
    pub fn query_keys_blocking(
        &self,
        keys: &[String],
        timeout: Duration,
    ) -> Vec<(PeerId, Vec<CacheOffer>)> {
        let peers = self.connected_peers();
        if peers.is_empty() || keys.is_empty() {
            return Vec::new();
        }
        let endpoint = self.endpoint.clone();
        let config = self.config.clone();
        let keys = keys.to_vec();
        self.runtime.block_on(async move {
            let mut out = Vec::new();
            for peer in peers {
                if let Ok(offers) = query_peer_keys(&endpoint, &config, peer, &keys, timeout).await
                    && !offers.is_empty()
                {
                    out.push((peer, offers));
                }
            }
            out
        })
    }

    /// Queries currently connected peers over `CACHE_ALPN` for `portable_key`, returning the
    /// first SHA-256-verified `.obj` payload found within `timeout`, or `None` when offline/miss.
    pub fn fetch_blob_blocking(
        &self,
        portable_key: &str,
        timeout: Duration,
    ) -> Option<(PeerId, CacheBlobPayload)> {
        let peers = self.connected_peers();
        if peers.is_empty() {
            return None;
        }
        let endpoint = self.endpoint.clone();
        let config = self.config.clone();
        let key = portable_key.to_string();
        self.runtime.block_on(async move {
            for peer in peers {
                if let Ok(Some(payload)) =
                    fetch_peer_blob(&endpoint, &config, peer, &key, timeout).await
                {
                    return Some((peer, payload));
                }
            }
            None
        })
    }

    /// Pulls missing portable cache entries from `peer` into `store` over `CACHE_ALPN`.
    pub async fn pull_cache_from_peer<C: CacheStore>(
        &self,
        store: &C,
        peer: PeerId,
        wanted_keys: Option<&[String]>,
        limit: usize,
        timeout: Duration,
    ) -> Result<CacheSyncReport> {
        pull_cache_from_peer_async(
            &self.endpoint,
            &self.config,
            store,
            peer,
            wanted_keys,
            limit,
            timeout,
        )
        .await
    }
}

/// The running node; `shutdown` stops it.
pub struct Node {
    stop: watch::Sender<bool>,
    tasks: Vec<JoinHandle<()>>,
    endpoint: Endpoint,
    relay: Option<RelayServer>,
    status_path: Option<PathBuf>,
    cache_client: PeerCacheClient,
}

impl Node {
    /// Binds the endpoint (and the relay when `serve_relay` is set) and starts the node's tasks
    /// with a no-op cache responder.
    pub async fn start<S: LogAccess>(log: S, opts: NodeOptions) -> Result<Self> {
        Self::start_with_cache(log, NoopCacheStore, opts).await
    }

    /// Binds the endpoint (and the relay when `serve_relay` is set) and starts both the
    /// operation-log sync protocol (`ALPN`) and the portable `.obj` cache responder (`CACHE_ALPN`).
    pub async fn start_with_cache<S: LogAccess, C: CacheStore>(
        log: S,
        cache: C,
        opts: NodeOptions,
    ) -> Result<Self> {
        let relay = match opts.config.serve_relay {
            Some(bind_addr) => Some(RelayServer::start(bind_addr).await?),
            None => None,
        };
        let endpoint = bind(opts.seed, &opts.config, opts.config.port).await?;
        let (stop_tx, stop_rx) = watch::channel(false);
        let links: LinksMap = Arc::new(Mutex::new(BTreeMap::new()));
        let cache_client = PeerCacheClient {
            endpoint: endpoint.clone(),
            config: opts.config.clone(),
            links: Arc::clone(&links),
            runtime: tokio::runtime::Handle::current(),
        };
        let shared = Arc::new(Shared {
            log,
            cache,
            me: peer_id(endpoint.id()),
            endpoint: endpoint.clone(),
            inviter: opts.config.inviter_id()?,
            config: opts.config,
            links,
            dialing: Mutex::new(BTreeSet::new()),
            changes: watch::channel(0).0,
            stop: stop_rx,
        });
        let relay_served = relay.as_ref().and_then(RelayServer::addr);
        let tasks = vec![
            tokio::spawn(poll_changes(Arc::clone(&shared))),
            tokio::spawn(accept_loop(Arc::clone(&shared))),
            tokio::spawn(dial_loop(Arc::clone(&shared))),
            tokio::spawn(status_loop(
                Arc::clone(&shared),
                opts.status_path.clone(),
                relay_served,
            )),
        ];
        Ok(Self {
            stop: stop_tx,
            tasks,
            endpoint,
            relay,
            status_path: opts.status_path,
            cache_client,
        })
    }

    /// Returns a clonable cache client bound to this node's live `iroh::Endpoint`.
    pub fn cache_client(&self) -> PeerCacheClient {
        self.cache_client.clone()
    }

    /// Pulls missing portable `.obj` / verdict cache entries from `peer` into `store`.
    pub async fn pull_cache_from_peer<C: CacheStore>(
        &self,
        store: &C,
        peer: PeerId,
        wanted_keys: Option<&[String]>,
        limit: usize,
        timeout: Duration,
    ) -> Result<CacheSyncReport> {
        self.cache_client
            .pull_cache_from_peer(store, peer, wanted_keys, limit, timeout)
            .await
    }

    /// Ends every session (each finishes its current batch first) and closes the endpoint.
    pub async fn shutdown(self) {
        let _ = self.stop.send(true);
        for task in self.tasks {
            let _ = tokio::time::timeout(Duration::from_secs(5), task).await;
        }
        self.endpoint.close().await;
        if let Some(relay) = self.relay {
            relay.shutdown().await;
        }
        if let Some(path) = self.status_path {
            let _ = std::fs::remove_file(path);
        }
    }
}

async fn poll_changes<S: LogAccess, C: CacheStore>(shared: Arc<Shared<S, C>>) {
    let mut stop = shared.stop.clone();
    let mut last: Option<VersionVector> = None;
    loop {
        match vector(&shared.log).await {
            Ok(now) if last.as_ref() != Some(&now) => {
                last = Some(now);
                shared.changes.send_modify(|g| *g += 1);
            }
            Ok(_) => {}
            Err(e) => eprintln!("rebyte peer: reading the log: {e}"),
        }
        tokio::select! {
            _ = stop.wait_for(|s| *s) => return,
            _ = tokio::time::sleep(POLL) => {}
        }
    }
}

async fn accept_loop<S: LogAccess, C: CacheStore>(shared: Arc<Shared<S, C>>) {
    let mut stop = shared.stop.clone();
    loop {
        tokio::select! {
            _ = stop.wait_for(|s| *s) => return,
            incoming = shared.endpoint.accept() => {
                let Some(incoming) = incoming else { return };
                tokio::spawn(serve_incoming(Arc::clone(&shared), incoming));
            }
        }
    }
}

async fn serve_incoming<S: LogAccess, C: CacheStore>(
    shared: Arc<Shared<S, C>>,
    incoming: Incoming,
) {
    let conn = match incoming.await {
        Ok(conn) => conn,
        Err(e) => return eprintln!("rebyte peer: incoming connection failed: {e}"),
    };
    let remote = peer_id(conn.remote_id());
    let granted = match rights(&shared.log, remote, shared.inviter).await {
        Ok(r) => r,
        Err(e) => return eprintln!("rebyte peer: {e}"),
    };
    if !granted.read && !granted.write {
        eprintln!(
            "rebyte peer: refused {}: not a member",
            &remote.to_hex()[..16]
        );
        conn.close(1u32.into(), b"not a member");
        return;
    }
    if conn.alpn() == CACHE_ALPN {
        if !granted.read {
            conn.close(2u32.into(), b"cache read denied");
            return;
        }
        if let Err(e) = serve_cache_connection(&shared.cache, &conn).await {
            eprintln!(
                "rebyte peer: cache session with {} ended: {e}",
                &remote.to_hex()[..16]
            );
        }
        return;
    }
    let stream = match conn.accept_bi().await {
        Ok((send, recv)) => Stream { send, recv },
        Err(e) => return eprintln!("rebyte peer: {e}"),
    };
    live_session(&shared, &conn, stream, remote, granted).await;
}

async fn dial_loop<S: LogAccess, C: CacheStore>(shared: Arc<Shared<S, C>>) {
    let mut stop = shared.stop.clone();
    loop {
        match targets(&shared).await {
            Ok(peers) => {
                for peer in peers {
                    let busy = lock(&shared.links).contains_key(&peer)
                        || !lock(&shared.dialing).insert(peer);
                    if !busy {
                        tokio::spawn(dial(Arc::clone(&shared), peer));
                    }
                }
            }
            Err(e) => eprintln!("rebyte peer: {e}"),
        }
        tokio::select! {
            _ = stop.wait_for(|s| *s) => return,
            _ = tokio::time::sleep(REDIAL) => {}
        }
    }
}

/// Members to dial; a machine that joined but holds no members yet dials its inviter.
async fn targets<S: LogAccess, C: CacheStore>(shared: &Shared<S, C>) -> Result<Vec<PeerId>> {
    let members = other_members(&shared.log, shared.me).await?;
    if members.is_empty()
        && let Some(inviter) = shared.inviter
    {
        return Ok(vec![inviter]);
    }
    Ok(members)
}

async fn dial<S: LogAccess, C: CacheStore>(shared: Arc<Shared<S, C>>, peer: PeerId) {
    let attempt = async {
        let addr = peer_addr(&shared.config, peer)?;
        let conn = tokio::time::timeout(REDIAL, shared.endpoint.connect(addr, ALPN))
            .await
            .map_err(net)?
            .map_err(net)?;
        let (send, recv) = conn.open_bi().await.map_err(net)?;
        let granted = rights(&shared.log, peer, shared.inviter).await?;
        Ok::<_, crate::Error>((conn, Stream { send, recv }, granted))
    };
    let result = attempt.await;
    lock(&shared.dialing).remove(&peer);
    match result {
        Ok((conn, stream, granted)) => {
            live_session(&shared, &conn, stream, peer, granted).await;
            conn.close(0u32.into(), b"done");
        }
        Err(e) => eprintln!("rebyte peer: dialing {}: {e}", &peer.to_hex()[..16]),
    }
}

async fn live_session<S: LogAccess, C: CacheStore>(
    shared: &Shared<S, C>,
    conn: &iroh::endpoint::Connection,
    stream: Stream,
    remote: PeerId,
    granted: crate::core::access::Rights,
) {
    let remote_vector: RemoteVector = Arc::default();
    {
        let mut links = lock(&shared.links);
        let entry = links
            .entry(remote)
            .or_insert_with(|| (0, Arc::clone(&remote_vector)));
        entry.0 += 1;
        entry.1 = Arc::clone(&remote_vector);
    }
    let mode = Mode::Live {
        changes: shared.changes.subscribe(),
        stop: shared.stop.clone(),
    };
    let short = &remote.to_hex()[..16];
    match session::run(
        shared.log.clone(),
        conn,
        stream,
        granted,
        mode,
        remote_vector,
    )
    .await
    {
        Ok(r) => eprintln!(
            "rebyte peer: session with {short} ended: {} received, {} sent, {} ignored",
            r.received, r.sent, r.ignored
        ),
        Err(e) => eprintln!("rebyte peer: session with {short} failed: {e}"),
    }
    let mut links = lock(&shared.links);
    if let Some(entry) = links.get_mut(&remote) {
        entry.0 -= 1;
        if entry.0 == 0 {
            links.remove(&remote);
        }
    }
}

async fn status_loop<S: LogAccess, C: CacheStore>(
    shared: Arc<Shared<S, C>>,
    path: Option<PathBuf>,
    relay_served: Option<SocketAddr>,
) {
    let Some(path) = path else { return };
    let mut stop = shared.stop.clone();
    loop {
        let status = NodeStatus {
            id: shared.me.to_hex(),
            relay_url: shared.config.relay_url.clone(),
            relay_served,
            addrs: shared.endpoint.addr().ip_addrs().copied().collect(),
            links: lock(&shared.links)
                .iter()
                .map(|(peer, (sessions, vector))| PeerLink {
                    peer: peer.to_hex(),
                    sessions: *sessions,
                    remote_vector: session::lock(vector)
                        .iter()
                        .map(|(author, seq)| (author.to_hex(), *seq))
                        .collect(),
                })
                .collect(),
        };
        if let Ok(text) = serde_json::to_string_pretty(&status) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, text).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
        tokio::select! {
            _ = stop.wait_for(|s| *s) => return,
            _ = tokio::time::sleep(STATUS_EVERY) => {}
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
