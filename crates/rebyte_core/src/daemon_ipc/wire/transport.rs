//! Cross-platform local IPC stream and listener abstraction:
//! - Linux / Unix: Unix domain socket `<main>/.rebyte/run/daemon.sock` (`0600`)
//! - Windows: named pipe `\\.\pipe\rebyte-daemon-<sha256_16_of_main_checkout>`
//!
//! Zero `unsafe` code; built strictly on Tokio's safe platform IPC primitives.

use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;

use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};

use super::daemon_files;
use crate::Error;

/// Maximum NDJSON frame length (16 MiB safety bound against malformed frames).
pub const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;

/// Capacity ceiling retained by [`FrameReader`]'s scratch buffer between frames.
const RETAINED_BUF_CAP: usize = 64 * 1024;

/// Local endpoint address for one main checkout.
#[derive(Debug, Clone)]
pub enum IpcEndpoint {
    #[cfg(unix)]
    Unix(PathBuf),
    #[cfg(windows)]
    NamedPipe(String),
}

impl IpcEndpoint {
    /// Builds the local IPC endpoint path or pipe name for `main_checkout`.
    pub fn for_main_checkout(main_checkout: &Path) -> Self {
        #[cfg(unix)]
        {
            Self::Unix(daemon_files::app_sock_path_for(main_checkout))
        }
        #[cfg(windows)]
        {
            Self::NamedPipe(daemon_files::app_pipe_name_for(main_checkout))
        }
    }

    /// Formats the endpoint as a human-readable socket path or named-pipe string.
    pub fn display_label(&self) -> String {
        match self {
            #[cfg(unix)]
            Self::Unix(path) => path.display().to_string(),
            #[cfg(windows)]
            Self::NamedPipe(name) => name.clone(),
        }
    }
}

/// Platform IPC listener owned by headless `rebyte daemon`.
pub struct IpcListener {
    #[cfg(unix)]
    inner: tokio::net::UnixListener,
    #[cfg(unix)]
    path: PathBuf,
    #[cfg(windows)]
    pipe_name: String,
    #[cfg(windows)]
    next_server: tokio::net::windows::named_pipe::NamedPipeServer,
}

impl IpcListener {
    /// Binds a local IPC listener at `endpoint`.
    pub fn bind(endpoint: &IpcEndpoint) -> Result<Self, Error> {
        #[cfg(unix)]
        {
            let IpcEndpoint::Unix(path) = endpoint;
            let path_bytes = path.as_os_str().as_encoded_bytes().len();
            if path_bytes >= daemon_files::MAX_UNIX_SOCK_PATH_BYTES {
                return Err(Error::Message(format!(
                    "IPC socket path {} is {path_bytes} bytes (limit {} for Unix SUN_LEN); move the checkout to a shorter directory path",
                    path.display(),
                    daemon_files::MAX_UNIX_SOCK_PATH_BYTES - 1
                )));
            }
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let listener = tokio::net::UnixListener::bind(path).map_err(|source| {
                Error::Message(format!("binding IPC socket {}: {source}", path.display()))
            })?;
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
            Ok(Self {
                inner: listener,
                path: path.clone(),
            })
        }
        #[cfg(windows)]
        {
            let IpcEndpoint::NamedPipe(name) = endpoint;
            let server = tokio::net::windows::named_pipe::ServerOptions::new()
                .first_pipe_instance(true)
                .create(name)
                .map_err(|source| {
                    Error::Message(format!("creating named pipe {name}: {source}"))
                })?;
            Ok(Self {
                pipe_name: name.clone(),
                next_server: server,
            })
        }
    }

    /// Accepts the next incoming client connection.
    pub async fn accept(&mut self) -> Result<IpcStream, Error> {
        #[cfg(unix)]
        {
            let (stream, _) = self.inner.accept().await?;
            Ok(IpcStream::Unix(stream))
        }
        #[cfg(windows)]
        {
            self.next_server.connect().await?;
            let connected = std::mem::replace(
                &mut self.next_server,
                tokio::net::windows::named_pipe::ServerOptions::new().create(&self.pipe_name)?,
            );
            Ok(IpcStream::PipeServer(connected))
        }
    }

    /// Removes the socket path on Unix when shutting down cleanly.
    pub fn cleanup(&self) {
        #[cfg(unix)]
        {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// Connected bidirectional IPC byte stream.
pub enum IpcStream {
    #[cfg(unix)]
    Unix(tokio::net::UnixStream),
    #[cfg(windows)]
    PipeServer(tokio::net::windows::named_pipe::NamedPipeServer),
    #[cfg(windows)]
    PipeClient(tokio::net::windows::named_pipe::NamedPipeClient),
}

impl IpcStream {
    /// Connects to an active daemon IPC endpoint.
    pub async fn connect(endpoint: &IpcEndpoint) -> std::io::Result<Self> {
        #[cfg(unix)]
        {
            let IpcEndpoint::Unix(path) = endpoint;
            let stream = tokio::net::UnixStream::connect(path).await?;
            Ok(Self::Unix(stream))
        }
        #[cfg(windows)]
        {
            let IpcEndpoint::NamedPipe(name) = endpoint;
            const ERROR_PIPE_BUSY: i32 = 231;
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            loop {
                match tokio::net::windows::named_pipe::ClientOptions::new().open(name) {
                    Ok(client) => return Ok(Self::PipeClient(client)),
                    Err(err) if err.raw_os_error() == Some(ERROR_PIPE_BUSY) => {
                        if std::time::Instant::now() >= deadline {
                            return Err(err);
                        }
                        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
                    }
                    Err(err) => return Err(err),
                }
            }
        }
    }

    /// Splits the stream into boxed line-oriented NDJSON reader and writer halves.
    pub fn split_framed(self) -> (FrameReader, FrameWriter) {
        match self {
            #[cfg(unix)]
            Self::Unix(s) => {
                let (r, w) = tokio::io::split(s);
                (
                    FrameReader {
                        inner: BufReader::new(Box::new(r)),
                        buf: Vec::new(),
                    },
                    FrameWriter { inner: Box::new(w) },
                )
            }
            #[cfg(windows)]
            Self::PipeServer(s) => {
                let (r, w) = tokio::io::split(s);
                (
                    FrameReader {
                        inner: BufReader::new(Box::new(r)),
                        buf: Vec::new(),
                    },
                    FrameWriter { inner: Box::new(w) },
                )
            }
            #[cfg(windows)]
            Self::PipeClient(s) => {
                let (r, w) = tokio::io::split(s);
                (
                    FrameReader {
                        inner: BufReader::new(Box::new(r)),
                        buf: Vec::new(),
                    },
                    FrameWriter { inner: Box::new(w) },
                )
            }
        }
    }
}

/// Buffered NDJSON line reader over any [`IpcStream`].
pub struct FrameReader {
    inner: BufReader<Box<dyn AsyncRead + Unpin + Send>>,
    buf: Vec<u8>,
}

fn parse_frame<T: DeserializeOwned>(bytes: &[u8]) -> Result<Option<T>, Error> {
    let text = std::str::from_utf8(bytes)
        .map_err(|e| Error::Message(format!("invalid UTF-8 in IPC frame: {e}")))?
        .trim();
    if text.is_empty() {
        return Ok(None);
    }
    Ok(Some(serde_json::from_str(text)?))
}

impl FrameReader {
    /// Reads and deserializes the next NDJSON frame, returning `Ok(None)` on clean EOF.
    ///
    /// This method is cancel-safe across `tokio::select!`: partial bytes already read into the
    /// internal frame buffer are preserved if the future is dropped before a newline arrives, and
    /// incoming frames exceeding [`MAX_FRAME_BYTES`] are rejected before allocating past the bound.
    pub async fn read_msg<T: DeserializeOwned>(&mut self) -> Result<Option<T>, Error> {
        self.read_msg_bounded(MAX_FRAME_BYTES).await
    }

    async fn read_msg_bounded<T: DeserializeOwned>(
        &mut self,
        max_frame_bytes: usize,
    ) -> Result<Option<T>, Error> {
        loop {
            let chunk = self.inner.fill_buf().await?;
            if chunk.is_empty() {
                if self.buf.is_empty() {
                    return Ok(None);
                }
                let res = parse_frame::<T>(&self.buf);
                self.clear_buf();
                return res;
            }
            if let Some(pos) = chunk.iter().position(|&b| b == b'\n') {
                let needed = self.buf.len().saturating_add(pos);
                if needed > max_frame_bytes {
                    self.inner.consume(pos + 1);
                    self.clear_buf();
                    return Err(Error::Message(format!(
                        "IPC frame exceeded {max_frame_bytes} bytes"
                    )));
                }
                self.buf.extend_from_slice(&chunk[..pos]);
                self.inner.consume(pos + 1);
                let res = parse_frame::<T>(&self.buf);
                self.clear_buf();
                if let Some(msg) = res? {
                    return Ok(Some(msg));
                }
            } else {
                let n = chunk.len();
                if self.buf.len().saturating_add(n) > max_frame_bytes {
                    self.inner.consume(n);
                    self.clear_buf();
                    return Err(Error::Message(format!(
                        "IPC frame exceeded {max_frame_bytes} bytes"
                    )));
                }
                self.buf.extend_from_slice(chunk);
                self.inner.consume(n);
            }
        }
    }

    fn clear_buf(&mut self) {
        self.buf.clear();
        if self.buf.capacity() > RETAINED_BUF_CAP {
            self.buf.shrink_to(RETAINED_BUF_CAP);
        }
    }
}

#[cfg(test)]
impl FrameReader {
    pub(crate) fn from_reader<R: AsyncRead + Unpin + Send + 'static>(reader: R) -> Self {
        Self {
            inner: BufReader::new(Box::new(reader)),
            buf: Vec::new(),
        }
    }

    pub(crate) async fn read_msg_with_limit<T: DeserializeOwned>(
        &mut self,
        max_frame_bytes: usize,
    ) -> Result<Option<T>, Error> {
        self.read_msg_bounded(max_frame_bytes).await
    }

    pub(crate) fn buffered_len(&self) -> usize {
        self.buf.len()
    }
}

/// NDJSON line writer over any [`IpcStream`].
pub struct FrameWriter {
    inner: Box<dyn AsyncWrite + Unpin + Send>,
}

impl FrameWriter {
    /// Serializes `msg` as one NDJSON line and flushes it to the stream.
    pub async fn write_msg<T: Serialize>(&mut self, msg: &T) -> Result<(), Error> {
        let mut line = serde_json::to_string(msg)?;
        line.push('\n');
        self.inner.write_all(line.as_bytes()).await?;
        self.inner.flush().await?;
        Ok(())
    }
}
