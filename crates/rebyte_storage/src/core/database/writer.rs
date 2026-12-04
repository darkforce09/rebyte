//! Dedicated single-writer thread handle (`WriterHandle`) owning the read-write connection.
//!
//! Owns the sole read-write SQLite connection on a background OS thread, serializing all
//! queued write operations, isolating unwinding task panics, and running `PRAGMA optimize`
//! + `PRAGMA wal_checkpoint(TRUNCATE)` on graceful shutdown.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread::{self, JoinHandle};

use super::Database;
use crate::error::{Error, Result, io_err};

type BoxedTask = Box<dyn FnOnce(&mut Database) + Send + 'static>;

enum WriterCommand {
    Run(BoxedTask),
    Shutdown(mpsc::SyncSender<Result<()>>),
}

fn panic_payload_message(payload: Box<dyn Any + Send>) -> String {
    if let Some(msg) = payload.downcast_ref::<&str>() {
        (*msg).to_string()
    } else if let Some(msg) = payload.downcast_ref::<String>() {
        msg.clone()
    } else {
        "unknown panic payload".to_string()
    }
}

/// Cloneable handle to the dedicated single-writer thread owning `rebyte.db`.
#[derive(Clone)]
pub struct WriterHandle {
    tx: mpsc::Sender<WriterCommand>,
    join: Arc<Mutex<Option<JoinHandle<()>>>>,
}

impl WriterHandle {
    /// Spawns a named background thread (`db-writer`) opening `db_path` in WAL read-write
    /// mode, optionally attaching `ghidra_db_path` read-only and `trace_db_path` read-write.
    pub fn spawn(
        db_path: PathBuf,
        ghidra_db_path: Option<PathBuf>,
        trace_db_path: Option<PathBuf>,
    ) -> Result<Self> {
        let (cmd_tx, cmd_rx) = mpsc::channel::<WriterCommand>();
        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<()>>(1);

        let builder = thread::Builder::new().name("db-writer".to_string());
        let handle = builder
            .spawn(move || {
                let mut db = match Database::open_rw(&db_path) {
                    Ok(db) => db,
                    Err(err) => {
                        let _ = ready_tx.send(Err(err));
                        return;
                    }
                };
                if let Some(ref ghidra_path) = ghidra_db_path
                    && let Err(err) = db.attach_ghidra(ghidra_path)
                {
                    let _ = ready_tx.send(Err(err));
                    return;
                }
                if let Some(ref trace_path) = trace_db_path
                    && let Err(err) = db.attach_trace(trace_path)
                {
                    let _ = ready_tx.send(Err(err));
                    return;
                }
                let _ = ready_tx.send(Ok(()));

                while let Ok(cmd) = cmd_rx.recv() {
                    match cmd {
                        WriterCommand::Run(task) => task(&mut db),
                        WriterCommand::Shutdown(reply) => {
                            let _ = db.optimize();
                            let res = db.checkpoint_truncate();
                            let _ = reply.send(res);
                            return;
                        }
                    }
                }
                // Channel dropped without explicit `shutdown`: still optimize and checkpoint WAL.
                let _ = db.optimize();
                let _ = db.checkpoint_truncate();
            })
            .map_err(|e| io_err("db-writer", e))?;

        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                tx: cmd_tx,
                join: Arc::new(Mutex::new(Some(handle))),
            }),
            Ok(Err(err)) => {
                let _ = handle.join();
                Err(err)
            }
            Err(_) => {
                let _ = handle.join();
                Err(Error::WriterClosed)
            }
        }
    }

    /// Executes a closure serially on the sole writer connection and returns its result.
    ///
    /// Unwinding panics inside `f` are caught on the writer thread and returned as
    /// [`Error::InvalidArgument`] without terminating `db-writer`.
    pub fn write<T, F>(&self, f: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut Database) -> Result<T> + Send + 'static,
    {
        let (reply_tx, reply_rx) = mpsc::sync_channel::<Result<T>>(1);
        let task: BoxedTask = Box::new(move |db| {
            let result = match catch_unwind(AssertUnwindSafe(|| f(db))) {
                Ok(res) => res,
                Err(payload) => {
                    let msg = panic_payload_message(payload);
                    Err(Error::InvalidArgument(format!(
                        "db-writer task panicked: {msg}"
                    )))
                }
            };
            let _ = reply_tx.send(result);
        });
        self.tx
            .send(WriterCommand::Run(task))
            .map_err(|_| Error::WriterClosed)?;
        reply_rx.recv().map_err(|_| Error::WriterClosed)?
    }

    /// Executes a closure inside an `IMMEDIATE` SQLite transaction on the sole writer thread.
    pub fn write_tx<T, F>(&self, f: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut Database) -> Result<T> + Send + 'static,
    {
        self.write(move |db| db.with_transaction_mut(f))
    }

    /// Runs `PRAGMA wal_checkpoint(TRUNCATE)` on the writer connection without shutting down.
    pub fn checkpoint_truncate(&self) -> Result<()> {
        self.write(|db| db.checkpoint_truncate())
    }

    /// Gracefully optimizes, checkpoints the WAL (`TRUNCATE`), exits the writer thread, and joins it.
    ///
    /// Concurrent `shutdown` calls serialize behind the shutdown mutex so no caller returns before
    /// the writer thread has completely joined.
    pub fn shutdown(&self) -> Result<()> {
        let mut guard = self.join.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(handle) = guard.take() else {
            return Ok(());
        };
        let (reply_tx, reply_rx) = mpsc::sync_channel::<Result<()>>(1);
        let checkpoint_result = match self.tx.send(WriterCommand::Shutdown(reply_tx)) {
            Ok(()) => match reply_rx.recv() {
                Ok(res) => res,
                Err(_) => Err(Error::WriterClosed),
            },
            Err(_) => Ok(()),
        };
        let _ = handle.join();
        checkpoint_result
    }
}
