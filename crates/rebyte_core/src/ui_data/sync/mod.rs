//! Checkout path resolution, persistent read-only SQLite index sync, and live daemon subscription.

pub mod checkout_paths;
pub mod index_sync;
pub mod live_subscription;

pub use checkout_paths::{CheckoutPaths, resolve, resolve_for_worktree};
pub use index_sync::{IndexSync, SyncReport};
pub use live_subscription::{WatchUpdate, subscribe_watch};
