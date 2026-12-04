//! Operation record, its typed body, hybrid logical clock and signing bytes.

use serde::{Deserialize, Serialize};

use super::keys::{PeerId, PeerKey};
use crate::error::{Error, Result};

const SIGNING_DOMAIN: &[u8] = b"rebyte-op-v1";

/// Hybrid logical clock value: wall-clock milliseconds in the high 48 bits, a counter in the low 16.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Hlc(pub u64);

impl Hlc {
    /// Next clock value after `last`, never behind the wall clock `now_ms`.
    pub fn next(now_ms: u64, last: Hlc) -> Hlc {
        Hlc((now_ms << 16).max(last.0.saturating_add(1)))
    }

    /// Wall-clock milliseconds since the Unix epoch encoded in this value.
    pub fn millis(self) -> u64 {
        self.0 >> 16
    }
}

/// Permission level of a peer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    /// May change membership, project configuration and pins.
    Owner,
    /// May claim, waive and record verdicts.
    Member,
}

impl Role {
    /// Stored lowercase name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Member => "member",
        }
    }

    /// Role from its stored lowercase name.
    pub fn parse(text: &str) -> Result<Self> {
        match text {
            "owner" => Ok(Self::Owner),
            "member" => Ok(Self::Member),
            other => Err(Error::OpLog(format!("unknown role `{other}`"))),
        }
    }
}

/// Typed content of one operation. Every change to shared project data is one of these.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpBody {
    /// First operation of a project; its author becomes the first owner.
    PeerGenesis {
        name: String,
    },
    PeerAdd {
        peer: PeerId,
        name: String,
        role: Role,
    },
    PeerRemove {
        peer: PeerId,
    },
    PeerRole {
        peer: PeerId,
        role: Role,
    },
    /// Claims `[min_bytes, max_bytes)` of `area` for `owner`; only an owner may claim for someone else.
    ClaimAdd {
        owner: String,
        area: String,
        min_bytes: u64,
        max_bytes: u64,
        status: String,
        note: String,
    },
    ClaimDrop {
        owner: String,
        area: String,
        min_bytes: u64,
        max_bytes: u64,
    },
    WaiverSign {
        address: u64,
        unit: String,
        instructions: Vec<u64>,
        reason: String,
    },
    WaiverRevoke {
        address: u64,
    },
    /// Declares a class (or renames it): `stem` names its source file, `class` is the class name.
    UnitCreate {
        area: String,
        stem: String,
        class: String,
    },
    UnitRemove {
        area: String,
        stem: String,
    },
    /// Places a function in a declared class and records its verdict for one source hash.
    UnitState {
        address: u64,
        area: String,
        stem: String,
        bytes: u64,
        state: String,
        source: String,
        symbol: String,
        flags: String,
        source_hash: [u8; 32],
    },
    /// Sets one project configuration key; `value` is encoded by the key's owner type.
    ConfigSet {
        key: String,
        value: Vec<u8>,
    },
    PinSet {
        name: String,
        digest: String,
    },
    BugAdd(PlantedBug),
    BugRemove(PlantedBug),
    /// Names a data state so a commit trailer can refer to it.
    StateMark {
        vector: Vec<(PeerId, u64)>,
    },
}

impl OpBody {
    /// Short stable name stored in `ops.kind` for queries and logs.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::PeerGenesis { .. } => "peer.genesis",
            Self::PeerAdd { .. } => "peer.add",
            Self::PeerRemove { .. } => "peer.remove",
            Self::PeerRole { .. } => "peer.role",
            Self::ClaimAdd { .. } => "claim.add",
            Self::ClaimDrop { .. } => "claim.drop",
            Self::WaiverSign { .. } => "waiver.sign",
            Self::WaiverRevoke { .. } => "waiver.revoke",
            Self::UnitCreate { .. } => "unit.create",
            Self::UnitRemove { .. } => "unit.remove",
            Self::UnitState { .. } => "unit.state",
            Self::ConfigSet { .. } => "config.set",
            Self::PinSet { .. } => "pin.set",
            Self::BugAdd(_) => "bug.add",
            Self::BugRemove(_) => "bug.remove",
            Self::StateMark { .. } => "state.mark",
        }
    }
}

/// One self-test mutation: replace `old` with `new` in `class`'s source of `address`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlantedBug {
    pub class: String,
    pub address: u64,
    pub old: String,
    pub new: String,
}

/// A signed operation as stored in `ops` and sent between peers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Op {
    pub author: PeerId,
    pub seq: u64,
    pub hlc: Hlc,
    pub body: OpBody,
    #[serde(with = "signature_bytes")]
    pub signature: [u8; 64],
}

mod signature_bytes {
    use serde::{Deserialize, Deserializer, Serializer, de::Error as _};

    pub(super) fn serialize<S: Serializer>(sig: &[u8; 64], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_bytes(sig)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; 64], D::Error> {
        let bytes: Vec<u8> = Deserialize::deserialize(d)?;
        bytes
            .try_into()
            .map_err(|_| D::Error::custom("signature is not 64 bytes"))
    }
}

impl Op {
    /// Signs a new operation with `key`.
    pub fn sign(key: &PeerKey, seq: u64, hlc: Hlc, body: OpBody) -> Result<Self> {
        let author = key.id();
        let message = signing_bytes(&author, seq, hlc, &body)?;
        Ok(Self {
            author,
            seq,
            hlc,
            signature: key.sign(&message),
            body,
        })
    }

    /// True when `signature` is the author's signature over the other fields.
    pub fn verify(&self) -> bool {
        signing_bytes(&self.author, self.seq, self.hlc, &self.body)
            .is_ok_and(|message| self.author.verify(&message, &self.signature))
    }

    /// Total apply order shared by every peer.
    pub fn order_key(&self) -> (Hlc, PeerId, u64) {
        (self.hlc, self.author, self.seq)
    }

    /// Wire encoding of the whole operation.
    pub fn encode(&self) -> Result<Vec<u8>> {
        encode(self)
    }

    /// Decodes [`Op::encode`] output.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        decode(bytes)
    }
}

fn signing_bytes(author: &PeerId, seq: u64, hlc: Hlc, body: &OpBody) -> Result<Vec<u8>> {
    let mut message = SIGNING_DOMAIN.to_vec();
    message.extend(encode(&(author, seq, hlc, body))?);
    Ok(message)
}

pub(crate) fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>> {
    postcard::to_stdvec(value).map_err(|e| Error::OpLog(format!("encode: {e}")))
}

pub(crate) fn decode<T: for<'de> Deserialize<'de>>(bytes: &[u8]) -> Result<T> {
    postcard::from_bytes(bytes).map_err(|e| Error::OpLog(format!("decode: {e}")))
}
