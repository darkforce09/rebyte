//! Signed operation log: the shared project data as a sequence of operations every peer applies
//! in the same order.

pub(crate) mod apply;
mod keys;
mod op;
pub(crate) mod schema;
mod state;
mod store;

pub use keys::{PeerId, PeerKey};
pub use op::{Hlc, Op, OpBody, PlantedBug, Role};
pub(crate) use op::{decode as decode_value, encode as encode_value};
pub use state::{LogClaim, LogClass, LogFunction, LogVerdict, LogWaiver, PeerRecord};
pub use store::{OpLog, RejectedOp, RemoteSummary, VersionVector};
