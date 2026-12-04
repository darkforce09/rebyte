//! Sync without a daemon: dial the members once, exchange what is missing, and exit.

use std::sync::Arc;
use std::time::Duration;

use rebyte_storage::PeerId;

use crate::core::access::{LogAccess, other_members, rights};
use crate::core::config::PeerConfig;
use crate::error::{Result, net};
use crate::sync::session::{self, Mode, SessionReport, Stream};
use crate::transport::endpoint::{bind, peer_addr, peer_id};
use crate::transport::relay::runtime;
use crate::transport::wire::ALPN;

/// What a one-shot run does with each reachable member.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OneShot {
    /// Exchange missing operations both ways.
    Sync,
    /// Only swap version vectors (for `rebyte peer status`).
    Probe,
}

/// Result for one target peer.
#[derive(Debug, Clone)]
pub struct Outcome {
    pub peer: PeerId,
    pub result: std::result::Result<SessionReport, String>,
}

/// Dials `targets` (default: every other active member, or the inviter while the log has no
/// members) and runs one session with each, giving up on a peer after `timeout`.
pub fn run_blocking<S: LogAccess>(
    log: S,
    seed: [u8; 32],
    config: &PeerConfig,
    targets: Option<Vec<PeerId>>,
    what: OneShot,
    timeout: Duration,
) -> Result<Vec<Outcome>> {
    let rt = runtime()?;
    rt.block_on(run(log, seed, config, targets, what, timeout))
}

async fn run<S: LogAccess>(
    log: S,
    seed: [u8; 32],
    config: &PeerConfig,
    targets: Option<Vec<PeerId>>,
    what: OneShot,
    timeout: Duration,
) -> Result<Vec<Outcome>> {
    let endpoint = bind(seed, config, 0).await?;
    let me = peer_id(endpoint.id());
    let inviter = config.inviter_id()?;
    let targets = match targets {
        Some(t) => t,
        None => {
            let members = other_members(&log, me).await?;
            match (members.is_empty(), inviter) {
                (true, Some(inviter)) => vec![inviter],
                _ => members,
            }
        }
    };
    let config = Arc::new(config.clone());
    let mut handles = Vec::new();
    for peer in targets {
        let (log, endpoint, config) = (log.clone(), endpoint.clone(), Arc::clone(&config));
        handles.push(tokio::spawn(async move {
            let attempt = async {
                let conn = endpoint
                    .connect(peer_addr(&config, peer)?, ALPN)
                    .await
                    .map_err(net)?;
                let (send, recv) = conn.open_bi().await.map_err(net)?;
                let granted = rights(&log, peer, inviter).await?;
                let mode = match what {
                    OneShot::Sync => Mode::OneShot,
                    OneShot::Probe => Mode::Probe,
                };
                let report = session::run(
                    log,
                    &conn,
                    Stream { send, recv },
                    granted,
                    mode,
                    Arc::default(),
                )
                .await;
                conn.close(0u32.into(), b"done");
                report
            };
            let result = match tokio::time::timeout(timeout, attempt).await {
                Ok(Ok(report)) => Ok(report),
                Ok(Err(e)) => Err(e.to_string()),
                Err(_) => Err(format!("no answer within {}s", timeout.as_secs())),
            };
            Outcome { peer, result }
        }));
    }
    let mut out = Vec::new();
    for handle in handles {
        out.push(handle.await.map_err(net)?);
    }
    endpoint.close().await;
    Ok(out)
}
