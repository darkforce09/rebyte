//! Log-derived contributor ledger tables (`claims` and `waivers`) and their row types.

pub(crate) mod claims;
pub(crate) mod waivers;

pub use claims::{ClaimRecord, Claims};
pub use waivers::{WaiverRecord, Waivers};
