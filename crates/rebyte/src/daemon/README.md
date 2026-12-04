# daemon

Runs the single background process for a main checkout that owns the local IPC socket,
the database writer, the persistent job queue, and the slot scheduler.

## Why it exists

Several worktrees and short-lived CLI commands may run at the same time while the desktop
UI watches live progress. Letting every process open SQLite for writing or launch its own
parallel compiles and emulations causes lock contention and saturates CPU and memory. One
headless daemon per main checkout serialises database writes, shares one slot scheduler
across all active worktrees, and survives client disconnects.

## How it works

1. On startup, the daemon takes an exclusive lock under `.rebyte/run/`, opens the sole
   SQLite writer thread, and installs the process-wide slot scheduler.
2. Before binding the IPC endpoint, startup crash recovery marks any `running` jobs from a
   dead previous daemon PID as `paused` and flushes any dirty units back to disk so no
   client sees inconsistent state.
3. The server binds the local Unix socket (or Windows named pipe) and accepts newline-delimited
   JSON client connections, completing a protocol and executable-digest handshake with each
   client. An idle daemon whose executable digest no longer matches exits cleanly so the
   client restarts the newer binary.
4. Accepted commands enqueue persistent jobs in SQLite, apply three-scope (`job`,
   `worktree`, `all`) by two-speed (`graceful`, `now`) stop/pause/resume controls, or
   subscribe to throttled live status broadcasts.
5. The background dispatcher launches fast read-only or metadata jobs immediately and
   schedules heavy jobs fairly round-robin across worktree sessions (at most one heavy job
   per worktree at a time), streaming logs and progress back to attached clients.
6. On explicit shutdown, signal, or auto-started idle timeout, the daemon drains in-flight
   jobs, checkpoints and truncates the SQLite WAL, removes its socket, and releases the lock.

## The parts

**server/** owns the single-instance lifecycle: lock acquisition, runtime startup, signal
and idle-exit watchers, throttled status broadcasting, the accept loop, and per-client
session handling for handshakes, control requests, subscriptions, and attached job streams.

**jobs/** owns the persistent SQLite-backed job queue and its in-memory state table:
startup crash recovery, worktree session registration, job submission and summary queries,
three-scope by two-speed job control, fair round-robin dispatch, OS worker thread spawning,
and checkout git-head metadata.

**job_kinds/** decodes the JSON parameters of each stored job kind and dispatches it to the
matching in-process command body inside the job's isolated worktree context.

## What it relies on, and what it does not do

- Relies on `rebyte_core::daemon_ipc` for wire framing, endpoint paths, and lock files;
  `rebyte_core::job_context` for per-job worktree isolation, child tracking, and output
  routing; `rebyte_storage` for the sole SQLite writer thread; and `runtime/slot_scheduler/` for
  global compile and emulation limits.
- Strictly headless: never opens a desktop window, never runs outside the main checkout's
  `.rebyte/run/` lock, and never resolves raw client paths outside `.worktrees/`.

## Rules when changing this folder

- Keep every wire protocol message tag, IPC error code, and stored job-kind name backward
  compatible with `rebyte_core::daemon_ipc`.
- Startup crash reconciliation must finish before the IPC socket binds and must never
  auto-requeue crashed jobs (mark them `paused`).
- Keep client disconnect handling faithful: an attached job stream EOF triggers graceful
  cancellation, while a `subscribe` client disconnect leaves all jobs running.
- Run the daemon IPC integration test suite after any change here.
