# daemon_ipc

Cross-platform NDJSON local IPC between thin clients (`rebyte`, `rebyte_ui`) and headless `rebyte daemon`:

- **`wire/`**: Wire protocol messages (`protocol.rs`), cancel-safe bounded Unix socket / Windows named-pipe framing (`transport.rs`), lock/socket path discovery (`daemon_files.rs`), and OS advisory instance/start locks (`daemon_lock.rs`).
- **`client/`**: Handshake & auto-start (`connect.rs`, `spawn_daemon.rs`), streaming jobs / 3x2 control / bounded `subscribe` (`requests.rs`), and reusable blocking runtime bridge (`blocking.rs`).
