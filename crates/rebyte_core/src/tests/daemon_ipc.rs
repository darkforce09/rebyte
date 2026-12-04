use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncWriteExt as _, ReadBuf};

use crate::Error;
use crate::daemon_ipc::client::{
    SHELL_LAUNCH_EXE_VAR, SHELL_LAUNCH_LOG_VAR, block_on_client, shell_launch_script, subscribe,
};
use crate::daemon_ipc::wire::daemon_lock::{
    AppLockGuard, StartLockGuard, is_app_lock_held, read_app_lock_info,
};
use crate::daemon_ipc::wire::protocol::{
    ClientMsg, ControlAction, ControlScope, ControlSpeed, PROTOCOL_VERSION, SchedulerSnapshot,
    ServerMsg,
};
use crate::daemon_ipc::wire::transport::{
    FrameReader, IpcEndpoint, IpcListener, IpcStream, MAX_FRAME_BYTES,
};

#[test]
fn protocol_ndjson_roundtrip_all_variants() {
    let client_msgs = vec![
        ClientMsg::Hello {
            protocol: PROTOCOL_VERSION,
            build_id: "deadbeef".to_string(),
            version: "0.1.0".to_string(),
            worktree: "wave-150-256".to_string(),
        },
        ClientMsg::SubmitJob {
            worktree: "main".to_string(),
            kind: "verify".to_string(),
            params: serde_json::json!({"names": ["uav"], "jobs": 4}),
            detach: true,
        },
        ClientMsg::Subscribe { worktree: None },
        ClientMsg::Control {
            action: ControlAction::Cancel,
            scope: ControlScope::Job { id: 42 },
            speed: ControlSpeed::Graceful,
        },
        ClientMsg::Control {
            action: ControlAction::Pause,
            scope: ControlScope::Worktree {
                worktree: "wave".to_string(),
            },
            speed: ControlSpeed::Now,
        },
        ClientMsg::Control {
            action: ControlAction::Resume,
            scope: ControlScope::All,
            speed: ControlSpeed::Graceful,
        },
        ClientMsg::Ping,
        ClientMsg::Shutdown {
            speed: ControlSpeed::Graceful,
        },
        ClientMsg::SetConfig {
            idle_timeout_secs: Some(180),
        },
    ];
    for msg in client_msgs {
        let json = serde_json::to_string(&msg).unwrap();
        assert!(!json.contains('\n'));
        let decoded: ClientMsg = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, msg);
    }

    let server_msgs = vec![
        ServerMsg::Welcome {
            protocol: PROTOCOL_VERSION,
            build_id: "deadbeef".to_string(),
            app_pid: 1234,
            sessions: vec!["main".to_string()],
        },
        ServerMsg::Restarting {
            reason: "build_id_mismatch".to_string(),
        },
        ServerMsg::Error {
            code: "build_id_busy".to_string(),
            message: "busy".to_string(),
        },
        ServerMsg::StatusEvent {
            scheduler: SchedulerSnapshot {
                compile_used: 2,
                compile_max: 6,
                emu_used: 1,
                emu_max: 4,
                mem_available_mb: 14000,
                psi_mem_some10: 0.1,
                psi_mem_full10: 0.0,
                backed_off: false,
            },
            jobs: Vec::new(),
            compiles: Vec::new(),
            emulations: Vec::new(),
            agents: Vec::new(),
            paused_pools: Vec::new(),
        },
        ServerMsg::ControlAck {
            affected_job_ids: vec![1, 2],
        },
        ServerMsg::Pong {
            app_pid: 1234,
            running: 1,
            queued: 2,
            paused: 0,
            subscribers: 1,
            idle_timeout_secs: 300,
        },
        ServerMsg::Ack,
    ];
    for msg in server_msgs {
        let json = serde_json::to_string(&msg).unwrap();
        let decoded: ServerMsg = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, msg);
    }
}

#[test]
fn app_lock_is_exclusive_and_writes_metadata() {
    let dir = tempfile::tempdir().unwrap();
    let main = dir.path().join("repo");
    std::fs::create_dir_all(&main).unwrap();

    let guard = AppLockGuard::try_acquire(&main, "long-build-id-0123456789abcdef")
        .unwrap()
        .expect("first lock succeeds");
    assert!(is_app_lock_held(guard.path()));
    assert!(
        AppLockGuard::try_acquire(&main, "def456")
            .unwrap()
            .is_none(),
        "second concurrent lock must block/return None"
    );
    // A Unix lock is advisory: the metadata of a held lock can be read. A Windows lock keeps
    // every other handle from reading the file until it is released.
    #[cfg(unix)]
    assert!(read_app_lock_info(guard.path()).is_some());

    let path = guard.path().to_path_buf();
    drop(guard);
    assert!(!is_app_lock_held(&path));
    let info = read_app_lock_info(&path).unwrap();
    assert_eq!(info.build_id, "long-build-id-0123456789abcdef");
    assert_eq!(info.protocol, PROTOCOL_VERSION);
    assert_eq!(info.pid, std::process::id());

    // Re-acquiring with a shorter payload must overwrite cleanly and trim trailing bytes.
    let guard2 = AppLockGuard::try_acquire(&main, "short")
        .unwrap()
        .expect("re-acquire succeeds");
    drop(guard2);
    let info2 = read_app_lock_info(&path).unwrap();
    assert_eq!(info2.build_id, "short");

    let _start = StartLockGuard::acquire(&main).unwrap();
}

#[test]
fn transport_roundtrips_framed_ndjson_over_local_ipc() {
    let dir = tempfile::tempdir().unwrap();
    let main = dir.path().join("r");
    std::fs::create_dir_all(&main).unwrap();
    let endpoint = IpcEndpoint::for_main_checkout(&main);

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let mut listener = IpcListener::bind(&endpoint).unwrap();
        let client_ep = endpoint.clone();
        let server_task = tokio::spawn(async move {
            let stream = listener.accept().await.unwrap();
            let (mut r, mut w) = stream.split_framed();
            let msg: ClientMsg = r.read_msg().await.unwrap().unwrap();
            assert_eq!(msg, ClientMsg::Ping);
            w.write_msg(&ServerMsg::Ack).await.unwrap();
            listener.cleanup();
        });
        let client = IpcStream::connect(&client_ep).await.unwrap();
        let (mut r, mut w) = client.split_framed();
        w.write_msg(&ClientMsg::Ping).await.unwrap();
        let reply: ServerMsg = r.read_msg().await.unwrap().unwrap();
        assert_eq!(reply, ServerMsg::Ack);
        server_task.await.unwrap();
    });
}

#[test]
fn frame_reader_is_cancel_safe_across_partial_chunks_in_select() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let (mut writer, reader) = tokio::io::duplex(64);
        let mut framed = FrameReader::from_reader(reader);

        let full = serde_json::to_string(&ClientMsg::Ping).unwrap() + "\n";
        let split = full.len() / 2;
        writer.write_all(&full.as_bytes()[..split]).await.unwrap();
        writer.flush().await.unwrap();

        // `biased;` guarantees `read_msg` is polled first, buffering the partial chunk before
        // parking on the missing newline, and is then cancelled mid-frame by the second branch.
        let cancelled = tokio::select! {
            biased;
            res = framed.read_msg::<ClientMsg>() => {
                panic!("read_msg should remain pending on partial frame, got {res:?}");
            }
            () = std::future::ready(()) => true,
        };
        assert!(cancelled);
        assert_eq!(framed.buffered_len(), split);

        // Complete the first frame, send a second frame, and close the stream cleanly.
        writer.write_all(&full.as_bytes()[split..]).await.unwrap();
        let second = serde_json::to_string(&ClientMsg::Shutdown {
            speed: ControlSpeed::Graceful,
        })
        .unwrap()
            + "\n";
        writer.write_all(second.as_bytes()).await.unwrap();
        writer.shutdown().await.unwrap();
        drop(writer);

        let first_msg: ClientMsg = framed.read_msg().await.unwrap().unwrap();
        assert_eq!(first_msg, ClientMsg::Ping);
        let second_msg: ClientMsg = framed.read_msg().await.unwrap().unwrap();
        assert_eq!(
            second_msg,
            ClientMsg::Shutdown {
                speed: ControlSpeed::Graceful
            }
        );
        assert!(framed.read_msg::<ClientMsg>().await.unwrap().is_none());
    });
}

#[test]
fn frame_reader_rejects_oversized_frames_without_unbounded_buffering() {
    struct CountingReader {
        chunks: Arc<AtomicUsize>,
    }

    impl AsyncRead for CountingReader {
        fn poll_read(
            self: Pin<&mut Self>,
            _cx: &mut Context<'_>,
            buf: &mut ReadBuf<'_>,
        ) -> Poll<std::io::Result<()>> {
            self.chunks.fetch_add(1, Ordering::Relaxed);
            let n = buf.remaining().min(16);
            let fill = [b'a'; 16];
            buf.put_slice(&fill[..n]);
            Poll::Ready(Ok(()))
        }
    }

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        const LIMIT: usize = 64;
        assert_eq!(MAX_FRAME_BYTES, 16 * 1024 * 1024);

        // Oversized line terminated by a newline is rejected before allocating past `LIMIT`.
        let mut oversized_line = vec![b'x'; LIMIT + 1];
        oversized_line.push(b'\n');
        let mut line_reader = FrameReader::from_reader(std::io::Cursor::new(oversized_line));
        let err = line_reader
            .read_msg_with_limit::<ClientMsg>(LIMIT)
            .await
            .unwrap_err();
        assert!(
            err.to_string().contains("exceeded"),
            "unexpected error: {err}"
        );
        assert_eq!(line_reader.buffered_len(), 0);

        // Unterminated infinite stream rejects immediately once buffered bytes would exceed `LIMIT`.
        let chunks = Arc::new(AtomicUsize::new(0));
        let mut stream_reader = FrameReader::from_reader(CountingReader {
            chunks: Arc::clone(&chunks),
        });
        let err = stream_reader
            .read_msg_with_limit::<ClientMsg>(LIMIT)
            .await
            .unwrap_err();
        assert!(
            err.to_string().contains("exceeded"),
            "unexpected error: {err}"
        );
        let read_count = chunks.load(Ordering::Relaxed);
        assert!(
            read_count <= 10,
            "reader buffered too many chunks before rejecting: {read_count}"
        );
        assert_eq!(stream_reader.buffered_len(), 0);
    });
}

#[test]
fn subscribe_disconnects_promptly_when_receiver_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let raw_main = dir.path().join("r");
    std::fs::create_dir_all(&raw_main).unwrap();
    let main = crate::workspace::resolve_path(&raw_main);
    let endpoint = IpcEndpoint::for_main_checkout(&main);

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let mut listener = IpcListener::bind(&endpoint).unwrap();
        let (eof_tx, eof_rx) = tokio::sync::oneshot::channel::<()>();

        let server_task = tokio::spawn(async move {
            let stream = listener.accept().await.unwrap();
            let (mut r, mut w) = stream.split_framed();
            let hello: ClientMsg = r.read_msg().await.unwrap().unwrap();
            let build_id = match hello {
                ClientMsg::Hello { build_id, .. } => build_id,
                other => panic!("expected Hello, got {other:?}"),
            };
            w.write_msg(&ServerMsg::Welcome {
                protocol: PROTOCOL_VERSION,
                build_id,
                app_pid: std::process::id(),
                sessions: vec!["main".to_string()],
            })
            .await
            .unwrap();
            let sub: ClientMsg = r.read_msg().await.unwrap().unwrap();
            assert_eq!(sub, ClientMsg::Subscribe { worktree: None });
            w.write_msg(&ServerMsg::Ack).await.unwrap();

            // Server sends no more frames and waits for clean EOF as soon as client drops `rx`.
            let next: Option<ClientMsg> = r.read_msg().await.unwrap();
            assert!(
                next.is_none(),
                "expected EOF after subscribe receiver drop, got {next:?}"
            );
            let _ = eof_tx.send(());
            listener.cleanup();
        });

        let (welcome, mut rx) = subscribe(&main, "main", None).await.unwrap();
        assert_eq!(welcome.protocol, PROTOCOL_VERSION);
        assert_eq!(rx.recv().await.unwrap(), ServerMsg::Ack);

        drop(rx);

        tokio::time::timeout(Duration::from_secs(2), eof_rx)
            .await
            .expect("server must observe disconnect promptly after receiver drop")
            .unwrap();
        server_task.await.unwrap();
    });
}

#[test]
fn block_on_client_works_outside_and_inside_tokio_runtime() {
    let outside = block_on_client(async { Ok::<usize, Error>(42) }).unwrap();
    assert_eq!(outside, 42);

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let inside = rt.block_on(async { block_on_client(async { Ok::<usize, Error>(99) }).unwrap() });
    assert_eq!(inside, 99);
}

#[test]
fn windows_shell_launch_script_is_one_plain_argument() {
    // `powershell.exe -Command` gets the script as one argument: a double quote inside it would
    // need escaping on the way and could split it.
    let script = shell_launch_script();
    assert!(!script.contains('"'), "{script}");
    // `cmd.exe` reads both paths from its environment, so none is quoted on a command line.
    assert!(
        script.contains(&format!("%{SHELL_LAUNCH_EXE_VAR}%")),
        "{script}"
    );
    assert!(
        script.contains(&format!("%{SHELL_LAUNCH_LOG_VAR}%")),
        "{script}"
    );
    assert!(script.contains("daemon --auto-started >> "), "{script}");
    // `Start-Process` with redirection would create the process with handle inheritance.
    assert!(
        script.contains("Start-Process -FilePath $env:ComSpec"),
        "{script}"
    );
    assert!(!script.contains("-Redirect"), "{script}");
}

#[test]
fn agent_autostart_warning_fires_only_inside_agent_shells() {
    use crate::daemon_ipc::client::agent_autostart_warning;
    assert!(agent_autostart_warning(false).is_none());
    let msg = agent_autostart_warning(true).expect("warning in agent shell");
    assert!(msg.contains("rebyte daemon"), "{msg}");
    assert!(msg.contains("persistent daemon task"), "{msg}");
}
