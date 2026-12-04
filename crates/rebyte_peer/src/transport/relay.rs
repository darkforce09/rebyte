//! The iroh relay server, run inside `rebyte` (`rebyte relay`, or the daemon's `serve_relay`).
//!
//! It serves plain HTTP: relayed traffic is already end-to-end encrypted by the peers' QUIC
//! connections, and the relay handshake proves each client's key, so no TLS certificate is needed.

use std::net::SocketAddr;

use iroh_relay::server::{RelayConfig, Server, ServerConfig};

use crate::error::{Error, Result, net};

/// A running relay server.
pub struct RelayServer {
    server: Server,
}

impl RelayServer {
    /// Starts the relay on `bind` (inside a Tokio runtime).
    pub async fn start(bind: SocketAddr) -> Result<Self> {
        let mut config = ServerConfig::default();
        config.relay = Some(RelayConfig::new(bind));
        let server = Server::spawn(config).await.map_err(net)?;
        Ok(Self { server })
    }

    /// The address the relay listens on.
    pub fn addr(&self) -> Option<SocketAddr> {
        self.server.http_addr()
    }

    /// Stops the relay and waits for its tasks.
    pub async fn shutdown(self) {
        let _ = self.server.shutdown().await;
    }
}

/// Runs the relay on `bind` until Ctrl-C (or SIGTERM on Unix); `ready` gets the bound address.
pub fn run_relay_blocking(bind: SocketAddr, ready: impl FnOnce(SocketAddr)) -> Result<()> {
    let rt = runtime()?;
    rt.block_on(async {
        let relay = RelayServer::start(bind).await?;
        let addr = relay
            .addr()
            .ok_or_else(|| Error::Net("relay has no HTTP address".to_string()))?;
        ready(addr);
        shutdown_signal().await;
        relay.shutdown().await;
        Ok(())
    })
}

pub(crate) fn runtime() -> Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(net)
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        if let Ok(mut term) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = term.recv() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}
