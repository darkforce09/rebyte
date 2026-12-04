//! Machine-local peer settings in `.rebyte/config/peer.json` (never tracked).

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::Path;

use iroh::RelayUrl;
use rebyte_storage::PeerId;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Port `rebyte relay` binds when no `--bind` is given.
pub const DEFAULT_RELAY_PORT: u16 = 3340;

/// How this machine reaches the other peers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeerConfig {
    /// The relay every peer of the project uses, e.g. `http://home.example.net:3340`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay_url: Option<String>,
    /// UDP port the daemon's endpoint binds; 0 picks a free port.
    #[serde(default)]
    pub port: u16,
    /// When set, the daemon also runs the relay server on this address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serve_relay: Option<SocketAddr>,
    /// The owner whose ticket this machine joined with. While the local log has no members yet,
    /// operations from this key are accepted; afterwards membership in the log decides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inviter: Option<String>,
    /// Direct addresses learned from tickets, per peer id (hex).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub addresses: BTreeMap<String, Vec<SocketAddr>>,
}

impl PeerConfig {
    /// Reads `path`; a missing file is the empty configuration.
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| config_err(path, e)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(config_err(path, e)),
        }
    }

    /// Writes `path`, creating its folder.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| config_err(path, e))?;
        }
        let mut text = serde_json::to_string_pretty(self).map_err(|e| config_err(path, e))?;
        text.push('\n');
        std::fs::write(path, text).map_err(|e| config_err(path, e))
    }

    /// True when this machine knows any way to reach another peer.
    pub fn is_networked(&self) -> bool {
        self.relay_url.is_some() || !self.addresses.is_empty()
    }

    /// The parsed relay URL.
    pub fn relay(&self) -> Result<Option<RelayUrl>> {
        self.relay_url
            .as_deref()
            .map(|text| {
                text.parse::<RelayUrl>()
                    .map_err(|e| Error::Ticket(format!("relay url `{text}`: {e}")))
            })
            .transpose()
    }

    /// The inviter key, if this machine joined through a ticket.
    pub fn inviter_id(&self) -> Result<Option<PeerId>> {
        self.inviter
            .as_deref()
            .map(PeerId::from_hex)
            .transpose()
            .map_err(Error::from)
    }

    /// Direct addresses known for `peer`.
    pub fn addresses_of(&self, peer: &PeerId) -> &[SocketAddr] {
        self.addresses
            .get(&peer.to_hex())
            .map_or(&[], |v| v.as_slice())
    }
}

fn config_err(path: &Path, e: impl std::fmt::Display) -> Error {
    Error::Config {
        path: path.display().to_string(),
        message: e.to_string(),
    }
}
