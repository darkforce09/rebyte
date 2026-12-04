//! Iroh networking transport: length-prefixed postcard wire framing, endpoint setup, and embedded relay.

pub(crate) mod endpoint;
pub(crate) mod relay;
pub(crate) mod wire;

pub use relay::{RelayServer, run_relay_blocking};
