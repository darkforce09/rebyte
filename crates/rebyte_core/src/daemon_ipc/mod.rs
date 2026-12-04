//! Cross-platform NDJSON local IPC protocol, transport, lock/discovery, and thin client
//! for communicating with headless `rebyte daemon`.

pub mod client;
pub mod wire;

pub use wire::protocol::{
    ClientMsg, ControlAction, ControlScope, ControlSpeed, JobSummary, LiveAgent, LiveCompile,
    LiveEmu, PROTOCOL_VERSION, PausedPool, SchedulerSnapshot, ServerMsg,
};
pub use wire::{daemon_files, daemon_lock, protocol, transport};
