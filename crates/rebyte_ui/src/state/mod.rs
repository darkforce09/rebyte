//! Dashboard state model, live-work projection, background data refresh, update transitions,
//! and daemon/timer subscriptions.

pub(crate) mod live_work;
mod model;
mod refresh;
mod subscription;
mod update;

pub(crate) use live_work::{Activity, Agent, Lane};
pub(crate) use model::{Data, Hit, Message, State, Tab, boot};
pub(crate) use subscription::subscription;
pub(crate) use update::update;
