//! Postcard-framed wire protocol and integrity checks for `b"rebyte/cache-blobs/1"`.

use iroh::endpoint::{ReadExactError, RecvStream, SendStream};
pub use rebyte_storage::sha256_hex;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result, net};

/// ALPN of the portable `.obj` and verdict cache sync protocol.
pub const CACHE_ALPN: &[u8] = b"rebyte/cache-blobs/1";

/// Maximum `.obj` blob payload accepted over `CACHE_ALPN` (16 MiB).
pub const MAX_CACHE_BLOB_BYTES: usize = 16 << 20;

/// Maximum number of keys accepted in one `HaveKeys` query.
pub const MAX_HAVE_KEYS: usize = 4096;

/// Maximum encoded postcard frame size (blob cap + metadata overhead).
const MAX_CACHE_FRAME_BYTES: usize = MAX_CACHE_BLOB_BYTES + (256 << 10);

/// AMD64 COFF machine magic (`IMAGE_FILE_MACHINE_AMD64 = 0x8664`).
const IMAGE_FILE_MACHINE_AMD64: u16 = 0x8664;

/// Metadata advertised by a peer for one cached portable `.obj` entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheOffer {
    /// Cross-OS deterministic portable `.obj` cache key.
    pub portable_key: String,
    /// Lowercase hex SHA-256 of the `.obj` bytes.
    pub obj_sha256: String,
    /// Byte length of the `.obj` file.
    pub size_bytes: u64,
    /// Checker digest that produced the optional cached verdict.
    pub checker_digest: String,
    /// `true` when this entry also carries serialized verdict metadata.
    pub has_verdict: bool,
}

/// Complete `.obj` blob + optional verdict metadata sent in response to `FetchBlob`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheBlobPayload {
    /// Cross-OS deterministic portable `.obj` cache key.
    pub portable_key: String,
    /// Lowercase hex SHA-256 of `obj_bytes`.
    pub obj_sha256: String,
    /// Checker digest that produced `verdict_json` (empty if no verdict attached).
    pub checker_digest: String,
    /// Optional serialized verdict payload produced under `checker_digest`.
    pub verdict_json: Option<String>,
    /// Raw `.obj` file bytes (capped at [`MAX_CACHE_BLOB_BYTES`]).
    pub obj_bytes: Vec<u8>,
}

/// Request message sent by a cache client over `CACHE_ALPN`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CacheRequest {
    /// Queries which of the specified portable keys the responder currently holds.
    HaveKeys(Vec<String>),
    /// Requests up to `limit` most recently indexed portable cache offers.
    ListRecent { limit: u32 },
    /// Requests the `.obj` bytes and optional verdict JSON for `portable_key`.
    FetchBlob(String),
}

/// Response message returned by a cache responder over `CACHE_ALPN`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CacheResponse {
    /// Offers available on the responder for `HaveKeys` or `ListRecent`.
    AvailableKeys(Vec<CacheOffer>),
    /// Full `.obj` blob payload for `FetchBlob`, or `None` if unavailable.
    BlobBytes(Option<CacheBlobPayload>),
    /// Request rejected by the responder (oversized query, policy refusal, etc.).
    Rejected(String),
}

/// Returns `true` when `bytes` begins with a valid 20-byte Win64 AMD64 COFF header (`0x8664`).
pub fn is_amd64_coff(bytes: &[u8]) -> bool {
    bytes.len() >= 20 && u16::from_le_bytes([bytes[0], bytes[1]]) == IMAGE_FILE_MACHINE_AMD64
}

/// Validates key identity, maximum size cap ([`MAX_CACHE_BLOB_BYTES`]), non-emptiness, and
/// exact SHA-256 digest of a received [`CacheBlobPayload`].
pub fn verify_blob_payload(expected_key: &str, payload: &CacheBlobPayload) -> Result<()> {
    if payload.portable_key != expected_key {
        return Err(Error::Net(format!(
            "cache blob key mismatch: expected `{expected_key}`, got `{}`",
            payload.portable_key
        )));
    }
    if payload.obj_bytes.is_empty() {
        return Err(Error::Net(format!("cache blob `{expected_key}` is empty")));
    }
    if payload.obj_bytes.len() > MAX_CACHE_BLOB_BYTES {
        return Err(Error::Net(format!(
            "cache blob `{expected_key}` of {} bytes exceeds {MAX_CACHE_BLOB_BYTES}-byte limit",
            payload.obj_bytes.len()
        )));
    }
    let actual = sha256_hex(&payload.obj_bytes);
    if !actual.eq_ignore_ascii_case(payload.obj_sha256.trim()) {
        return Err(Error::Net(format!(
            "cache blob `{expected_key}` SHA-256 mismatch: expected {}, got {actual}",
            payload.obj_sha256
        )));
    }
    Ok(())
}

async fn send_frame<T: Serialize>(stream: &mut SendStream, value: &T) -> Result<()> {
    let body = postcard::to_stdvec(value).map_err(net)?;
    if body.len() > MAX_CACHE_FRAME_BYTES {
        return Err(Error::Net(format!(
            "cache frame of {} bytes exceeds {MAX_CACHE_FRAME_BYTES}-byte limit",
            body.len()
        )));
    }
    let len = u32::try_from(body.len()).map_err(net)?;
    stream.write_all(&len.to_le_bytes()).await.map_err(net)?;
    stream.write_all(&body).await.map_err(net)
}

async fn recv_frame<T: for<'de> Deserialize<'de>>(stream: &mut RecvStream) -> Result<Option<T>> {
    let mut len_buf = [0u8; 4];
    match stream.read_exact(&mut len_buf).await {
        Ok(()) => {}
        Err(ReadExactError::FinishedEarly(0)) => return Ok(None),
        Err(e) => return Err(net(e)),
    }
    let len = u32::from_le_bytes(len_buf) as usize;
    if len > MAX_CACHE_FRAME_BYTES {
        return Err(Error::Net(format!(
            "cache frame of {len} bytes exceeds {MAX_CACHE_FRAME_BYTES}-byte limit"
        )));
    }
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body).await.map_err(net)?;
    postcard::from_bytes(&body).map(Some).map_err(net)
}

pub(crate) async fn send_request(stream: &mut SendStream, req: &CacheRequest) -> Result<()> {
    send_frame(stream, req).await
}

pub(crate) async fn recv_request(stream: &mut RecvStream) -> Result<Option<CacheRequest>> {
    recv_frame(stream).await
}

pub(crate) async fn send_response(stream: &mut SendStream, resp: &CacheResponse) -> Result<()> {
    send_frame(stream, resp).await
}

pub(crate) async fn recv_response(stream: &mut RecvStream) -> Result<Option<CacheResponse>> {
    recv_frame(stream).await
}
