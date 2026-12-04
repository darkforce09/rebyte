//! Invitation tickets: who invites whom, and how to reach the inviter.

use std::net::SocketAddr;

use rebyte_storage::PeerId;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

const PREFIX: &str = "rebyte-ticket-";

/// Printed by `rebyte peer invite`, consumed by `rebyte peer join`.
///
/// The ticket carries no secret: the owner has already added `invitee` as a member, so only the
/// holder of the invitee's private key can use it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ticket {
    pub inviter: PeerId,
    pub invitee: PeerId,
    pub relay_url: Option<String>,
    pub addrs: Vec<SocketAddr>,
}

impl Ticket {
    /// `rebyte-ticket-` followed by the hex of the postcard encoding.
    pub fn encode(&self) -> Result<String> {
        let bytes = postcard::to_stdvec(self).map_err(|e| Error::Ticket(e.to_string()))?;
        let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        Ok(format!("{PREFIX}{hex}"))
    }

    /// Parses the text `encode` produced.
    pub fn decode(text: &str) -> Result<Self> {
        let hex = text
            .trim()
            .strip_prefix(PREFIX)
            .ok_or_else(|| Error::Ticket(format!("a ticket starts with `{PREFIX}`")))?;
        if !hex.len().is_multiple_of(2) {
            return Err(Error::Ticket("odd number of hex digits".to_string()));
        }
        let bytes = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
            .collect::<std::result::Result<Vec<u8>, _>>()
            .map_err(|_| Error::Ticket("not hex".to_string()))?;
        postcard::from_bytes(&bytes).map_err(|e| Error::Ticket(e.to_string()))
    }
}
