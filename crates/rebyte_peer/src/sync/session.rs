//! One sync session: both sides swap version vectors, then each streams what the other lacks.
//!
//! A live session (between daemons) keeps pushing whenever the local log changes. A one-shot
//! session (a CLI process) sends its batch, finishes its stream and reads until the other side
//! has finished too. A probe only swaps version vectors.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use iroh::endpoint::{Connection, RecvStream, SendStream};
use rebyte_storage::{Op, PeerId, VersionVector};
use tokio::sync::watch;

use crate::core::access::{LogAccess, Rights, call, vector};
use crate::error::{Error, Result, net};
use crate::transport::wire::{self, Msg};

/// Operations per `Ops` frame.
const BATCH: usize = 2000;

/// How long a finished side waits for the other side to read its last frames.
const LINGER: Duration = Duration::from_secs(10);

pub(crate) enum Mode {
    /// Push on every change of the generation counter until `stop` turns true.
    Live {
        changes: watch::Receiver<u64>,
        stop: watch::Receiver<bool>,
    },
    OneShot,
    Probe,
}

/// What one session did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionReport {
    /// Operations the remote sent that were new here.
    pub received: usize,
    /// Operations sent to the remote.
    pub sent: usize,
    /// Operations the remote sent while it had no right to write here.
    pub ignored: usize,
    /// The remote's version vector as this side last knew it.
    pub remote_vector: VersionVector,
}

/// The remote's version vector, shared with the node's status view.
pub(crate) type RemoteVector = Arc<Mutex<VersionVector>>;

pub(crate) struct Stream {
    pub(crate) send: SendStream,
    pub(crate) recv: RecvStream,
}

pub(crate) async fn run<S: LogAccess>(
    log: S,
    conn: &Connection,
    mut stream: Stream,
    rights: Rights,
    mode: Mode,
    remote_vector: RemoteVector,
) -> Result<SessionReport> {
    let ours = vector(&log).await?;
    let probe = matches!(mode, Mode::Probe);
    wire::send(
        &mut stream.send,
        &Msg::Hello {
            vector: ours.into_iter().collect(),
            probe,
        },
    )
    .await?;
    let remote_probe = match wire::recv(&mut stream.recv).await? {
        Some(Msg::Hello { vector, probe }) => {
            *lock(&remote_vector) = vector.into_iter().collect();
            probe
        }
        other => return Err(Error::Net(format!("expected hello, got {other:?}"))),
    };
    if probe || remote_probe {
        stream.send.finish().map_err(net)?;
        if remote_probe {
            linger(conn).await;
        }
        return Ok(report(0, 0, 0, &remote_vector));
    }

    match mode {
        Mode::OneShot => {
            let sent = push(&log, &mut stream.send, &remote_vector, rights.read, None).await?;
            stream.send.finish().map_err(net)?;
            let (received, ignored) =
                pull(&log, &mut stream.recv, &remote_vector, rights.write).await?;
            Ok(report(received, sent, ignored, &remote_vector))
        }
        Mode::Live { changes, stop } => {
            let Stream { mut send, mut recv } = stream;
            let (stop_tx, stop_rx) = watch::channel(false);
            let pusher = {
                let log = log.clone();
                let remote_vector = Arc::clone(&remote_vector);
                async move {
                    let sent = push(
                        &log,
                        &mut send,
                        &remote_vector,
                        rights.read,
                        Some((changes, stop, stop_rx)),
                    )
                    .await;
                    let _ = send.finish();
                    sent
                }
            };
            let puller = async {
                let pulled = pull(&log, &mut recv, &remote_vector, rights.write).await;
                let _ = stop_tx.send(true);
                pulled
            };
            let (sent, pulled) = tokio::join!(pusher, puller);
            let (received, ignored) = pulled?;
            linger(conn).await;
            Ok(report(received, sent?, ignored, &remote_vector))
        }
        Mode::Probe => unreachable!("probe returned above"),
    }
}

type LiveSignals = (
    watch::Receiver<u64>,
    watch::Receiver<bool>,
    watch::Receiver<bool>,
);

/// Sends what the remote lacks, then `Idle`; in live mode repeats on every local change until
/// either stop signal turns true.
async fn push<S: LogAccess>(
    log: &S,
    send: &mut SendStream,
    remote_vector: &RemoteVector,
    may_read: bool,
    mut live: Option<LiveSignals>,
) -> Result<usize> {
    let mut sent = 0;
    loop {
        if may_read {
            let known = lock(remote_vector).clone();
            let mut ops = call(log, move |db| db.oplog().ops_after(&known)).await?;
            ops.sort_by_key(Op::order_key);
            for chunk in ops.chunks(BATCH) {
                let frames = chunk
                    .iter()
                    .map(Op::encode)
                    .collect::<rebyte_storage::Result<Vec<_>>>()?;
                wire::send(send, &Msg::Ops(frames)).await?;
                note_ops(remote_vector, chunk);
                sent += chunk.len();
            }
        }
        wire::send(send, &Msg::Idle).await?;
        let Some((changes, stop, ended)) = live.as_mut() else {
            return Ok(sent);
        };
        tokio::select! {
            changed = changes.changed() => if changed.is_err() { return Ok(sent) },
            _ = stop.wait_for(|s| *s) => return Ok(sent),
            _ = ended.wait_for(|s| *s) => return Ok(sent),
        }
    }
}

/// Applies the remote's batches until it finishes its stream.
async fn pull<S: LogAccess>(
    log: &S,
    recv: &mut RecvStream,
    remote_vector: &RemoteVector,
    may_write: bool,
) -> Result<(usize, usize)> {
    let (mut received, mut ignored) = (0, 0);
    while let Some(msg) = wire::recv(recv).await? {
        match msg {
            Msg::Idle => {}
            Msg::Hello { .. } => return Err(Error::Net("second hello".to_string())),
            Msg::Ops(frames) => {
                let ops = frames
                    .iter()
                    .map(|bytes| Op::decode(bytes))
                    .collect::<rebyte_storage::Result<Vec<_>>>()?;
                note_ops(remote_vector, &ops);
                if may_write {
                    let summary = call(log, move |db| db.oplog().insert_remote(&ops)).await?;
                    received += summary.inserted;
                } else {
                    ignored += ops.len();
                }
            }
        }
    }
    Ok((received, ignored))
}

/// Records that the remote holds `ops`.
fn note_ops(remote_vector: &RemoteVector, ops: &[Op]) {
    let mut highest: BTreeMap<PeerId, u64> = BTreeMap::new();
    for op in ops {
        let entry = highest.entry(op.author).or_default();
        *entry = (*entry).max(op.seq);
    }
    let mut vector = lock(remote_vector);
    for (author, seq) in highest {
        let entry = vector.entry(author).or_default();
        *entry = (*entry).max(seq);
    }
}

/// Lets the remote read the last frames before the connection goes away.
async fn linger(conn: &Connection) {
    let _ = tokio::time::timeout(LINGER, conn.closed()).await;
}

fn report(received: usize, sent: usize, ignored: usize, remote: &RemoteVector) -> SessionReport {
    SessionReport {
        received,
        sent,
        ignored,
        remote_vector: lock(remote).clone(),
    }
}

pub(crate) fn lock(vector: &RemoteVector) -> std::sync::MutexGuard<'_, VersionVector> {
    vector.lock().unwrap_or_else(PoisonError::into_inner)
}
