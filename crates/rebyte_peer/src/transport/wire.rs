//! Frames on a sync stream: a little-endian `u32` length, then one postcard-encoded `Msg`.

use iroh::endpoint::{ReadExactError, RecvStream, SendStream};
use rebyte_storage::PeerId;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result, net};

/// ALPN of the operation-log sync protocol.
pub(crate) const ALPN: &[u8] = b"rebyte/oplog-sync/1";

/// Largest frame accepted; one `Ops` batch stays far below it.
const MAX_FRAME: usize = 64 << 20;

#[derive(Debug, Serialize, Deserialize)]
pub(crate) enum Msg {
    /// First message from each side: the operations it holds. A probe only wants this message.
    Hello {
        vector: Vec<(PeerId, u64)>,
        probe: bool,
    },
    /// Operations (each `Op::encode`d) the receiver lacks, in apply order.
    Ops(Vec<Vec<u8>>),
    /// The sender has sent everything the receiver lacked when the batch started.
    Idle,
}

pub(crate) async fn send(stream: &mut SendStream, msg: &Msg) -> Result<()> {
    let body = postcard::to_stdvec(msg).map_err(net)?;
    let len = u32::try_from(body.len()).map_err(net)?;
    stream.write_all(&len.to_le_bytes()).await.map_err(net)?;
    stream.write_all(&body).await.map_err(net)
}

/// The next message, or `None` when the other side finished its stream.
pub(crate) async fn recv(stream: &mut RecvStream) -> Result<Option<Msg>> {
    let mut len = [0u8; 4];
    match stream.read_exact(&mut len).await {
        Ok(()) => {}
        Err(ReadExactError::FinishedEarly(0)) => return Ok(None),
        Err(e) => return Err(net(e)),
    }
    let len = u32::from_le_bytes(len) as usize;
    if len > MAX_FRAME {
        return Err(Error::Net(format!("frame of {len} bytes is too large")));
    }
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body).await.map_err(net)?;
    postcard::from_bytes(&body).map(Some).map_err(net)
}
