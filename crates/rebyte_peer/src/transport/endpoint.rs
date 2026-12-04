//! The iroh endpoint: this machine's peer key, the project's relay, no n0 services.

use std::net::SocketAddr;

use iroh::endpoint::presets;
use iroh::{Endpoint, EndpointAddr, EndpointId, PublicKey, RelayMode, SecretKey};
use rebyte_storage::PeerId;

use crate::cache::CACHE_ALPN;
use crate::core::config::PeerConfig;
use crate::error::{Error, Result, net};
use crate::transport::wire::ALPN;

/// Binds an endpoint signed by `seed`. The `Minimal` preset adds no address lookup (no n0 DNS or
/// pkarr) and the relay map holds only the configured relay, so nothing contacts n0 servers.
pub(crate) async fn bind(seed: [u8; 32], config: &PeerConfig, port: u16) -> Result<Endpoint> {
    let relay_mode = match config.relay()? {
        Some(url) => RelayMode::custom([url]),
        None => RelayMode::Disabled,
    };
    let mut builder = Endpoint::builder(presets::Minimal)
        .secret_key(SecretKey::from_bytes(&seed))
        .relay_mode(relay_mode)
        .alpns(vec![ALPN.to_vec(), CACHE_ALPN.to_vec()]);
    if port != 0 {
        builder = builder
            .clear_ip_transports()
            .bind_addr(SocketAddr::from(([0, 0, 0, 0], port)))
            .map_err(net)?;
    }
    builder.bind().await.map_err(net)
}

/// How to dial `peer`: the configured relay plus any direct addresses learned from a ticket.
pub(crate) fn peer_addr(config: &PeerConfig, peer: PeerId) -> Result<EndpointAddr> {
    let key = PublicKey::from_bytes(&peer.0)
        .map_err(|e| Error::Net(format!("peer key {}: {e}", peer.to_hex())))?;
    let mut addr = EndpointAddr::new(key);
    if let Some(url) = config.relay()? {
        addr = addr.with_relay_url(url);
    }
    for ip in config.addresses_of(&peer) {
        addr = addr.with_ip_addr(*ip);
    }
    Ok(addr)
}

pub(crate) fn peer_id(id: EndpointId) -> PeerId {
    PeerId(*id.as_bytes())
}
