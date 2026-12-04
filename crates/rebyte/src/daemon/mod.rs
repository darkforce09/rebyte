//! Background daemon process owning the local IPC socket, persistent job queue, database writer, and scheduler.

pub mod job_kinds;
pub mod jobs;
pub mod server;

pub use server::{DaemonOptions, run_daemon};
