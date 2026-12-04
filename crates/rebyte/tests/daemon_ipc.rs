#![forbid(unsafe_code)]
#![allow(clippy::unwrap_used)]
//! End-to-end integration tests for headless `rebyte daemon`, local socket/pipe IPC,
//! read-only freshness refresh of the log cache, Strict Law 4 worktrees,
//! 3x2 stop/pause/resume controls, two-stage `Ctrl-C`, `--detach`, disconnect-as-graceful-cancel,
//! `build_id` mismatch handling, `SIGKILL` crash reconciliation, and `subscribe` streaming.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use rebyte_core::daemon_ipc::{ClientMsg, ServerMsg, client};
use rebyte_storage::{Database, FunctionRow, FunctionState, JobState, OpBody, PeerKey, UnitDoc};
use serde_json::{Value, json};
use tempfile::{Builder, TempDir};

fn rebyte_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_rebyte"))
}

struct TestRepo {
    _dir: TempDir,
    root: PathBuf,
    spawned_apps: Vec<Child>,
    /// Optional `REBYTE_TEST_BUILD_ID` shared between spawned `rebyte` binaries and in-process IPC
    /// client calls in tests that call `rebyte_core::daemon_ipc::client` directly from the test binary.
    shared_build_id: Option<String>,
}

impl TestRepo {
    fn new() -> Self {
        Self::new_inner(true)
    }

    fn new_real_build_id() -> Self {
        Self::new_inner(false)
    }

    fn new_inner(pin_test_build_id: bool) -> Self {
        let dir = Builder::new()
            .prefix("a3p3-")
            .tempdir()
            .expect("create short tempdir");
        let root = rebyte_core::workspace::resolve_path(dir.path());
        std::fs::write(root.join(".repository_root"), "a3-cpp-test\n").unwrap();
        let cfg_path = rebyte_core::workspace::config_path_for(&root);
        std::fs::create_dir_all(cfg_path.parent().unwrap()).unwrap();
        std::fs::write(&cfg_path, "{\"owner\":\"Sam\"}\n").unwrap();
        std::fs::create_dir_all(root.join("engine/src/demo")).unwrap();
        std::fs::write(
            root.join("engine/src/demo/Alpha.cpp"),
            "int f() { return 0; }\n",
        )
        .unwrap();
        std::fs::write(
            root.join(".gitignore"),
            "/.rebyte/\n/.workstation/\n/.worktrees/\n",
        )
        .unwrap();
        let db = Database::open_rw(&rebyte_core::workspace::rebyte_db_path_for(&root)).unwrap();
        let key =
            PeerKey::load_or_create(&rebyte_core::workspace::peer_key_path_for(&root)).unwrap();
        db.oplog()
            .append(&key, 1, OpBody::PeerGenesis { name: "Sam".into() })
            .unwrap();
        drop(db);
        record_alpha(&root, FunctionState::Open);
        let shared_build_id = pin_test_build_id.then(|| {
            rebyte_core::daemon_ipc::daemon_files::current_exe_build_id()
                .expect("test exe build_id")
        });
        Self {
            _dir: dir,
            root,
            spawned_apps: Vec::new(),
            shared_build_id,
        }
    }

    fn init_git(&self) {
        let run_git = |args: &[&str]| {
            let out = Command::new("git")
                .args(args)
                .current_dir(&self.root)
                .env("GIT_AUTHOR_NAME", "Sam")
                .env("GIT_AUTHOR_EMAIL", "sam@example.com")
                .env("GIT_COMMITTER_NAME", "Sam")
                .env("GIT_COMMITTER_EMAIL", "sam@example.com")
                .output()
                .expect("run git");
            assert!(
                out.status.success(),
                "git {:?} failed: {}",
                args,
                String::from_utf8_lossy(&out.stderr)
            );
        };
        run_git(&["init", "-b", "main"]);
        run_git(&["add", "-A"]);
        run_git(&["commit", "-m", "init"]);
    }

    fn add_worktree(&self, name: &str) -> PathBuf {
        let wt_path = self.root.join(".worktrees").join(name);
        std::fs::create_dir_all(self.root.join(".worktrees")).unwrap();
        let out = Command::new("git")
            .args(["worktree", "add", "-b", name])
            .arg(&wt_path)
            .current_dir(&self.root)
            .output()
            .expect("git worktree add");
        assert!(
            out.status.success(),
            "git worktree add failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        rebyte_core::workspace::resolve_path(&wt_path)
    }

    fn cmd_in(&self, dir: &Path, args: &[&str], extra_env: &[(&str, &str)]) -> Output {
        let mut cmd = Command::new(rebyte_bin());
        cmd.args(args)
            .current_dir(dir)
            .env("REBYTE_DAEMON_EXE", rebyte_bin())
            .env("REBYTE_NO_SYSTEMD_SCOPE", "1")
            .env("REBYTE_ENABLE_TEST_JOBS", "1")
            .env("REBYTE_DISABLE_MEM_GATE", "1");
        if let Some(ref bid) = self.shared_build_id {
            cmd.env("REBYTE_TEST_BUILD_ID", bid);
        }
        for (k, v) in extra_env {
            cmd.env(k, v);
        }
        cmd.output().expect("run rebyte command")
    }

    fn cmd(&self, args: &[&str]) -> Output {
        self.cmd_in(&self.root, args, &[])
    }

    fn spawn_app(&mut self, extra_args: &[&str], extra_env: &[(&str, &str)]) -> u32 {
        let mut cmd = Command::new(rebyte_bin());
        cmd.arg("daemon")
            .args(extra_args)
            .current_dir(&self.root)
            .env("REBYTE_DAEMON_EXE", rebyte_bin())
            .env("REBYTE_NO_SYSTEMD_SCOPE", "1")
            .env("REBYTE_ENABLE_TEST_JOBS", "1")
            .env("REBYTE_DISABLE_MEM_GATE", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(ref bid) = self.shared_build_id {
            cmd.env("REBYTE_TEST_BUILD_ID", bid);
        }
        for (k, v) in extra_env {
            cmd.env(k, v);
        }
        let child = cmd.spawn().expect("spawn rebyte daemon");
        let pid = child.id();
        self.spawned_apps.push(child);
        // Wait until `daemon.sock` responds to `daemon status`.
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            let out = self.cmd_in(&self.root, &["daemon", "status", "--json"], extra_env);
            if out.status.success()
                && let Ok(v) = serde_json::from_slice::<Value>(&out.stdout)
                && v.get("running").and_then(Value::as_bool) == Some(true)
            {
                return pid;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("spawned `rebyte daemon` (pid {pid}) never became ready");
    }

    fn submit_test_job_detached(&self, worktree: &str, params: Value) -> i64 {
        let root = self.root.clone();
        let wt = worktree.to_string();
        let outcome = client::block_on_client(async move {
            client::submit_job_streaming(&root, &wt, "test_hold", params, true).await
        })
        .expect("submit detached test_hold");
        outcome.job_id
    }

    fn db_path(&self) -> PathBuf {
        rebyte_core::workspace::rebyte_db_path_for(&self.root)
    }

    fn wait_job_state(&self, job_id: i64, expected: JobState, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Ok(db) = Database::open_ro(&self.db_path())
                && let Ok(Some(job)) = db.jobs().get(job_id)
                && job.state == expected
            {
                return;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
        let actual = Database::open_ro(&self.db_path())
            .ok()
            .and_then(|db| db.jobs().get(job_id).ok().flatten())
            .map(|j| {
                format!(
                    "{} (summary={:?}, err={:?})",
                    j.state.as_str(),
                    j.summary,
                    j.error_text
                )
            })
            .unwrap_or_else(|| "missing".to_string());
        panic!(
            "job #{job_id} did not reach `{}` within {:?} (actual: {actual})",
            expected.as_str(),
            timeout
        );
    }
}

impl Drop for TestRepo {
    fn drop(&mut self) {
        let _ = self.cmd(&["daemon", "stop", "--now"]);
        for child in &mut self.spawned_apps {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Records `Alpha`'s one function in `state` as another checkout would: through its own cached
/// rows, then into the log.
fn record_alpha(root: &Path, state: FunctionState) {
    let db = Database::open_rw(&rebyte_core::workspace::rebyte_db_path_for(root)).unwrap();
    let doc = UnitDoc {
        area: "demo".to_string(),
        stem: "Alpha".to_string(),
        class_name: "Alpha".to_string(),
        rows: vec![FunctionRow {
            address: 0x140001000,
            bytes: 64,
            state,
            source: String::new(),
            symbol: String::new(),
            flags: String::new(),
            waiver: Vec::new(),
            updated_at: 0,
        }],
    };
    db.units().upsert_doc("other", &doc, true, 0).unwrap();
    rebyte_core::db_access::log_cache::record_dirty_units(&db, "other", root).unwrap();
}

/// The state of `0x140001000` in the newest `unit.state` operation (verdicts come in clock order).
fn logged_state(repo: &TestRepo) -> String {
    let db = Database::open_ro(&repo.db_path()).unwrap();
    let verdicts = db.oplog().verdicts().unwrap();
    verdicts
        .into_iter()
        .rfind(|(address, _, _)| *address == 0x140001000)
        .map(|(_, _, verdict)| verdict.state)
        .unwrap()
}

fn stdout_str(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr_str(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// A command that has to start the daemon hands it none of its own standard handles: whoever
/// reads the command's output through a pipe gets the end of it when the command ends, not
/// when the daemon does.
#[cfg(windows)]
#[test]
fn auto_started_daemon_does_not_hold_its_callers_pipe() {
    let repo = TestRepo::new_real_build_id();
    // `Command::output` reads both pipes to their end. The daemon this command starts stays
    // for 60 idle seconds.
    let started = Instant::now();
    let cfg = repo.cmd(&["daemon", "config", "--idle-timeout", "60", "--json"]);
    let waited = started.elapsed();
    assert!(cfg.status.success(), "stderr: {}", stderr_str(&cfg));
    assert!(
        waited < Duration::from_secs(30),
        "the command's pipes stayed open for {waited:?}"
    );
    let status = repo.cmd(&["daemon", "status", "--json"]);
    assert!(status.status.success(), "stderr: {}", stderr_str(&status));
    let v: Value = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(
        v["running"],
        json!(true),
        "the daemon ended with its caller"
    );
}
#[test]
fn auto_start_idle_timeout_and_wal_truncate() {
    let repo = TestRepo::new_real_build_id();

    // `rebyte daemon status` MUST NOT auto-start `rebyte daemon`.
    let status0 = repo.cmd(&["daemon", "status", "--json"]);
    assert!(status0.status.success(), "stderr: {}", stderr_str(&status0));
    let v0: Value = serde_json::from_slice(&status0.stdout).unwrap();
    assert_eq!(v0["running"], json!(false));

    // `rebyte daemon config --idle-timeout 2` auto-starts `rebyte daemon` and persists the timer in `rebyte.db`.
    let cfg = repo.cmd(&["daemon", "config", "--idle-timeout", "2", "--json"]);
    assert!(cfg.status.success(), "stderr: {}", stderr_str(&cfg));
    let vc: Value = serde_json::from_slice(&cfg.stdout).unwrap();
    assert_eq!(vc["app_idle_timeout_secs"], json!(2));

    let status1 = repo.cmd(&["daemon", "status", "--json"]);
    assert!(status1.status.success());
    let v1: Value = serde_json::from_slice(&status1.stdout).unwrap();
    assert_eq!(v1["running"], json!(true));
    assert_eq!(v1["idle_timeout_secs"], json!(2));

    // Wait for idle auto-exit by observing `daemon.lock` without connecting over IPC (so we don't
    // disturb the idle clock), then confirm `rebyte daemon status --json` reports `running: false`.
    let lock_path = rebyte_core::daemon_ipc::daemon_files::app_lock_path_for(&repo.root);
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut exited = false;
    while Instant::now() < deadline {
        if !rebyte_core::daemon_ipc::daemon_lock::is_app_lock_held(&lock_path) {
            exited = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(
        exited,
        "auto-started `rebyte daemon` did not exit after 2s idle timeout"
    );
    let st_after = repo.cmd(&["daemon", "status", "--json"]);
    assert!(st_after.status.success());
    let va: Value = serde_json::from_slice(&st_after.stdout).unwrap();
    assert_eq!(va["running"], json!(false));

    // Verify clean shutdown truncated WAL (`PRAGMA wal_checkpoint(TRUNCATE)`).
    let wal_path = rebyte_core::workspace::db_dir_for(&repo.root).join("rebyte.db-wal");
    let wal_len = std::fs::metadata(&wal_path).map(|m| m.len()).unwrap_or(0);
    assert_eq!(wal_len, 0, "expected truncated WAL on clean shutdown");
}

#[test]
fn build_id_mismatch_idle_restarts_and_busy_fails_closed() {
    let mut repo = TestRepo::new();
    let old_pid = repo.spawn_app(
        &["--idle-timeout", "30"],
        &[("REBYTE_TEST_BUILD_ID", "build-old")],
    );

    // While idle, a client with a new `build_id` triggers automatic restart.
    let import = repo.cmd_in(
        &repo.root,
        &["status"],
        &[("REBYTE_TEST_BUILD_ID", "build-new")],
    );
    assert!(
        import.status.success(),
        "expected idle build-id restart to succeed; stderr={}",
        stderr_str(&import)
    );

    let st = repo.cmd_in(
        &repo.root,
        &["daemon", "status", "--json"],
        &[("REBYTE_TEST_BUILD_ID", "build-new")],
    );
    assert!(st.status.success());
    let v: Value = serde_json::from_slice(&st.stdout).unwrap();
    assert_eq!(v["running"], json!(true));
    assert_eq!(v["build_id"], json!("build-new"));
    assert_ne!(v["pid"].as_u64(), Some(old_pid as u64));

    // Submit a long running job under `build-new`.
    let root = repo.root.clone();
    let job_id = {
        let out = repo.cmd_in(
            &root,
            &["daemon", "status"],
            &[("REBYTE_TEST_BUILD_ID", "build-new")],
        );
        assert!(out.status.success());
        // Spawn a detached job via direct IPC with `build-new`.
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let ep = rebyte_core::daemon_ipc::transport::IpcEndpoint::for_main_checkout(&root);
            let stream = rebyte_core::daemon_ipc::transport::IpcStream::connect(&ep)
                .await
                .unwrap();
            let (mut r, mut w) = stream.split_framed();
            w.write_msg(&ClientMsg::Hello {
                protocol: rebyte_core::daemon_ipc::PROTOCOL_VERSION,
                build_id: "build-new".to_string(),
                version: "0.1.0".to_string(),
                worktree: "main".to_string(),
            })
            .await
            .unwrap();
            let welcome = r.read_msg::<ServerMsg>().await.unwrap();
            assert!(matches!(welcome, Some(ServerMsg::Welcome { .. })));
            w.write_msg(&ClientMsg::SubmitJob {
                worktree: "main".to_string(),
                kind: "test_hold".to_string(),
                params: json!({ "steps": 120, "step_ms": 100 }),
                detach: true,
            })
            .await
            .unwrap();
            match r.read_msg::<ServerMsg>().await.unwrap() {
                Some(ServerMsg::JobAccepted { job_id, .. }) => job_id,
                other => panic!("unexpected reply: {other:?}"),
            }
        })
    };
    repo.wait_job_state(job_id, JobState::Running, Duration::from_secs(5));

    // While busy, a third `build_id` MUST fail closed (`build_id_busy`) and leave the job running.
    // A new source file makes the cache stale, so `status` must ask the daemon to refresh it.
    std::fs::write(
        repo.root.join("engine/src/demo/Beta.cpp"),
        "int g() { return 0; }\n",
    )
    .unwrap();
    let busy = repo.cmd_in(
        &repo.root,
        &["status"],
        &[("REBYTE_TEST_BUILD_ID", "build-v3")],
    );
    assert!(!busy.status.success(), "expected build_id_busy failure");
    assert!(
        stderr_str(&busy).contains("build_id_busy"),
        "expected build_id_busy in stderr, got: {}",
        stderr_str(&busy)
    );
    let db = Database::open_ro(&repo.db_path()).unwrap();
    assert_eq!(
        db.jobs().get(job_id).unwrap().unwrap().state,
        JobState::Running
    );

    let stop = repo.cmd_in(
        &repo.root,
        &["daemon", "stop", "--now"],
        &[("REBYTE_TEST_BUILD_ID", "build-new")],
    );
    assert!(stop.status.success());
}

#[test]
fn readonly_status_refreshes_the_log_cache_through_the_daemon() {
    let mut repo = TestRepo::new();
    repo.spawn_app(&["--idle-timeout", "30"], &[]);

    // 1. Fresh RO `rebyte status` caches the logged `Alpha` over IPC.
    let st1 = repo.cmd(&["status"]);
    assert!(st1.status.success(), "stderr: {}", stderr_str(&st1));
    let out1 = stdout_str(&st1);
    assert!(
        out1.contains("demo"),
        "expected demo area in status:\n{out1}"
    );

    // 2. Another checkout records `review`; RO `rebyte status` refreshes the cache.
    record_alpha(&repo.root, FunctionState::Review);
    let st2 = repo.cmd(&["status"]);
    assert!(st2.status.success(), "stderr: {}", stderr_str(&st2));
    let db = Database::open_ro(&repo.db_path()).unwrap();
    let (_, _, row) = db
        .units()
        .find_function("main", 0x140001000)
        .unwrap()
        .unwrap();
    assert_eq!(row.state.as_str(), "review");
    drop(db);

    // 3. A cached row a job edited but has not recorded yet survives the next refresh.
    let job_id = repo.submit_test_job_detached(
        "main",
        json!({ "steps": 1, "step_ms": 10, "dirty_unit": ["demo", "Alpha", 0x140001000u64] }),
    );
    repo.wait_job_state(job_id, JobState::Done, Duration::from_secs(5));
    record_alpha(&repo.root, FunctionState::Parked);
    let st3 = repo.cmd(&["status"]);
    assert!(st3.status.success(), "stderr: {}", stderr_str(&st3));
    let db = Database::open_ro(&repo.db_path()).unwrap();
    let (_, _, row) = db
        .units()
        .find_function("main", 0x140001000)
        .unwrap()
        .unwrap();
    assert_eq!(row.state.as_str(), "identical");
    assert_eq!(logged_state(&repo), "parked");
}

#[test]
fn strict_law4_worktree_resolution_and_worktree_remove() {
    let mut repo = TestRepo::new();
    repo.init_git();
    let wt_alpha = repo.add_worktree("wt-alpha");
    repo.spawn_app(&["--idle-timeout", "30"], &[]);

    // Run `rebyte status` inside `.worktrees/wt-alpha` -> routes to single `<main>/.workstation/daemon.sock`.
    let wt_status = repo.cmd_in(&wt_alpha, &["status"], &[]);
    assert!(
        wt_status.status.success(),
        "stderr: {}",
        stderr_str(&wt_status)
    );
    let list = repo.cmd(&["worktree", "list", "--json"]);
    assert!(list.status.success(), "stderr: {}", stderr_str(&list));
    let wts: Value = serde_json::from_slice(&list.stdout).unwrap();
    let names: Vec<&str> = wts
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|row| row["worktree"].as_str())
        .collect();
    assert!(
        names.contains(&"wt-alpha"),
        "expected wt-alpha in {names:?}"
    );

    // Path traversal worktree name MUST fail closed at `hello`.
    let root = repo.root.clone();
    let build_id = rebyte_core::daemon_ipc::daemon_files::current_exe_build_id().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let err_code = rt.block_on(async {
        let ep = rebyte_core::daemon_ipc::transport::IpcEndpoint::for_main_checkout(&root);
        let stream = rebyte_core::daemon_ipc::transport::IpcStream::connect(&ep)
            .await
            .unwrap();
        let (mut r, mut w) = stream.split_framed();
        w.write_msg(&ClientMsg::Hello {
            protocol: rebyte_core::daemon_ipc::PROTOCOL_VERSION,
            build_id,
            version: "0.1.0".to_string(),
            worktree: "../escape".to_string(),
        })
        .await
        .unwrap();
        match r.read_msg::<ServerMsg>().await.unwrap() {
            Some(ServerMsg::Error { code, .. }) => code,
            other => panic!("expected invalid_worktree error, got {other:?}"),
        }
    });
    assert_eq!(err_code, "invalid_worktree");

    // Removing `main` fails closed; removing `wt-alpha` cleans branch-scoped rows but keeps `jobs`.
    let rm_main = repo.cmd(&["worktree", "remove", "main"]);
    assert!(!rm_main.status.success());

    let rm_wt = repo.cmd(&["worktree", "remove", "wt-alpha"]);
    assert!(rm_wt.status.success(), "stderr: {}", stderr_str(&rm_wt));
    let db = Database::open_ro(&repo.db_path()).unwrap();
    assert!(
        !db.worktrees()
            .list()
            .unwrap()
            .iter()
            .any(|w| w.worktree == "wt-alpha")
    );
    assert!(
        !db.jobs().list(Some("wt-alpha"), None).unwrap().is_empty(),
        "jobs history must be preserved after `worktree remove`"
    );
}

#[test]
fn three_by_two_stop_pause_resume_and_child_group_kill() {
    let mut repo = TestRepo::new();
    repo.init_git();
    let _wt_b = repo.add_worktree("wt-b");
    repo.spawn_app(&["--idle-timeout", "30"], &[]);

    // Job A on `main` spawns a blocking child process (`sleep 30`).
    let job_main = repo.submit_test_job_detached(
        "main",
        json!({ "steps": 200, "step_ms": 100, "spawn_child": true }),
    );
    // Job B on `wt-b` runs stepped loop.
    let job_wtb = repo.submit_test_job_detached("wt-b", json!({ "steps": 80, "step_ms": 100 }));
    repo.wait_job_state(job_main, JobState::Running, Duration::from_secs(5));
    repo.wait_job_state(job_wtb, JobState::Running, Duration::from_secs(5));

    // Pause `--job <job_main> --now` kills its child group and leaves `wt-b` running.
    let pause_main = repo.cmd(&["pause", "--job", &job_main.to_string(), "--now"]);
    assert!(
        pause_main.status.success(),
        "stderr: {}",
        stderr_str(&pause_main)
    );
    repo.wait_job_state(job_main, JobState::Paused, Duration::from_secs(5));
    let db = Database::open_ro(&repo.db_path()).unwrap();
    assert_eq!(
        db.jobs().get(job_wtb).unwrap().unwrap().state,
        JobState::Running,
        "`--job` pause on main must not affect wt-b"
    );
    drop(db);

    // Pause `--worktree wt-b` (graceful by default) pauses `wt-b` cleanly.
    let pause_wtb = repo.cmd(&["pause", "--worktree", "wt-b"]);
    assert!(
        pause_wtb.status.success(),
        "stderr: {}",
        stderr_str(&pause_wtb)
    );
    repo.wait_job_state(job_wtb, JobState::Paused, Duration::from_secs(5));

    // Submit a quick short job on `wt-b`? Wait: `resume --job <job_wtb>` requeues `job_wtb`,
    // then cancel it cleanly to verify resume transitions `paused -> running`.
    let resume_wtb = repo.cmd(&["resume", "--job", &job_wtb.to_string()]);
    assert!(
        resume_wtb.status.success(),
        "stderr: {}",
        stderr_str(&resume_wtb)
    );
    repo.wait_job_state(job_wtb, JobState::Running, Duration::from_secs(5));
    // `job_main` must still be `paused`!
    let db = Database::open_ro(&repo.db_path()).unwrap();
    assert_eq!(
        db.jobs().get(job_main).unwrap().unwrap().state,
        JobState::Paused
    );
    drop(db);

    // Submit a second running job on `main` (after cancelling paused `job_main` via `--all`? No,
    // first resume `job_main` too, then `stop --all --now` cancels both running jobs!).
    let resume_all = repo.cmd(&["resume", "--all"]);
    assert!(resume_all.status.success());
    repo.wait_job_state(job_main, JobState::Running, Duration::from_secs(5));

    let stop_all = repo.cmd(&["stop", "--all", "--now"]);
    assert!(
        stop_all.status.success(),
        "stderr: {}",
        stderr_str(&stop_all)
    );
    repo.wait_job_state(job_main, JobState::Cancelled, Duration::from_secs(5));
    repo.wait_job_state(job_wtb, JobState::Cancelled, Duration::from_secs(5));
}

#[test]
fn detach_disconnect_graceful_cancel_and_two_stage_ctrl_c() {
    let mut repo = TestRepo::new();
    repo.spawn_app(&["--idle-timeout", "30"], &[]);

    // 1. `--detach`: returns immediately while job runs to `done`.
    let detached_id = repo.submit_test_job_detached("main", json!({ "steps": 4, "step_ms": 50 }));
    repo.wait_job_state(detached_id, JobState::Done, Duration::from_secs(5));

    // 2. Attached client socket EOF without `--detach` triggers graceful cancel.
    let root = repo.root.clone();
    let build_id = rebyte_core::daemon_ipc::daemon_files::current_exe_build_id().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let dropped_job_id = rt.block_on(async {
        let ep = rebyte_core::daemon_ipc::transport::IpcEndpoint::for_main_checkout(&root);
        let stream = rebyte_core::daemon_ipc::transport::IpcStream::connect(&ep)
            .await
            .unwrap();
        let (mut r, mut w) = stream.split_framed();
        w.write_msg(&ClientMsg::Hello {
            protocol: rebyte_core::daemon_ipc::PROTOCOL_VERSION,
            build_id,
            version: "0.1.0".to_string(),
            worktree: "main".to_string(),
        })
        .await
        .unwrap();
        let _ = r.read_msg::<ServerMsg>().await.unwrap();
        w.write_msg(&ClientMsg::SubmitJob {
            worktree: "main".to_string(),
            kind: "test_hold".to_string(),
            params: json!({ "steps": 80, "step_ms": 100 }),
            detach: false,
        })
        .await
        .unwrap();
        let job_id = match r.read_msg::<ServerMsg>().await.unwrap() {
            Some(ServerMsg::JobAccepted { job_id, .. }) => job_id,
            other => panic!("expected JobAccepted, got {other:?}"),
        };
        // Wait for first log line so job is definitely running, then drop stream abruptly.
        while let Ok(Some(msg)) = r.read_msg::<ServerMsg>().await {
            if matches!(msg, ServerMsg::Log { .. }) {
                break;
            }
        }
        // A Windows named pipe closes only once the runtime has seen its cancelled read end.
        drop((r, w));
        tokio::time::sleep(Duration::from_millis(100)).await;
        job_id
    });
    repo.wait_job_state(dropped_job_id, JobState::Cancelled, Duration::from_secs(5));

    // 3. Two-stage `Ctrl-C` (Unix): real SIGINT delivery to `submit_job_streaming`.
    #[cfg(unix)]
    {
        let self_exe = std::env::current_exe().expect("current test exe");
        // First SIGINT -> graceful cancel on stepped job.
        let child1 = Command::new(&self_exe)
            .args([
                "--exact",
                "two_stage_ctrl_c_helper",
                "--ignored",
                "--nocapture",
            ])
            .env("REBYTE_TEST_REPO", &repo.root)
            .env("REBYTE_TEST_SPAWN_CHILD", "0")
            .env("REBYTE_DAEMON_EXE", rebyte_bin())
            .env("REBYTE_NO_SYSTEMD_SCOPE", "1")
            .env("REBYTE_ENABLE_TEST_JOBS", "1")
            .env("REBYTE_DISABLE_MEM_GATE", "1")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn ctrl-c helper 1");
        // Wait until a new running job appears in `rebyte.db`.
        let job1 = wait_for_new_running_job(&repo.db_path(), dropped_job_id);
        let _ = Command::new("kill")
            .args(["-INT", &child1.id().to_string()])
            .status();
        let out1 = child1.wait_with_output().unwrap();
        let err1 = stderr_str(&out1);
        assert!(
            err1.contains("cancelling job") && err1.contains("gracefully"),
            "expected graceful Ctrl-C banner in stderr, got:\n{err1}"
        );
        repo.wait_job_state(job1, JobState::Cancelled, Duration::from_secs(5));

        // Second SIGINT on blocking child job -> 1st graceful, 2nd immediate kill.
        let child2 = Command::new(&self_exe)
            .args([
                "--exact",
                "two_stage_ctrl_c_helper",
                "--ignored",
                "--nocapture",
            ])
            .env("REBYTE_TEST_REPO", &repo.root)
            .env("REBYTE_TEST_SPAWN_CHILD", "1")
            .env("REBYTE_DAEMON_EXE", rebyte_bin())
            .env("REBYTE_NO_SYSTEMD_SCOPE", "1")
            .env("REBYTE_ENABLE_TEST_JOBS", "1")
            .env("REBYTE_DISABLE_MEM_GATE", "1")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn ctrl-c helper 2");
        let job2 = wait_for_new_running_job(&repo.db_path(), job1);
        let pid2 = child2.id().to_string();
        let _ = Command::new("kill").args(["-INT", &pid2]).status();
        std::thread::sleep(Duration::from_millis(250));
        let _ = Command::new("kill").args(["-INT", &pid2]).status();
        let out2 = child2.wait_with_output().unwrap();
        let err2 = stderr_str(&out2);
        assert!(
            err2.contains("second Ctrl-C") && err2.contains("killing job"),
            "expected second Ctrl-C immediate kill banner in stderr, got:\n{err2}"
        );
        repo.wait_job_state(job2, JobState::Cancelled, Duration::from_secs(5));
    }
}

#[cfg(unix)]
fn wait_for_new_running_job(db_path: &Path, after_id: i64) -> i64 {
    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        if let Ok(db) = Database::open_ro(db_path)
            && let Ok(rows) = db.jobs().list(Some("main"), Some(JobState::Running))
            && let Some(job) = rows.into_iter().find(|j| j.id > after_id)
        {
            return job.id;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    panic!("no new running job appeared after #{after_id}");
}

#[test]
#[ignore = "helper subprocess invoked by detach_disconnect_graceful_cancel_and_two_stage_ctrl_c"]
fn two_stage_ctrl_c_helper() {
    let repo = PathBuf::from(std::env::var("REBYTE_TEST_REPO").expect("REBYTE_TEST_REPO"));
    let spawn_child = std::env::var("REBYTE_TEST_SPAWN_CHILD").as_deref() == Ok("1");
    let _ = client::block_on_client(async move {
        client::submit_job_streaming(
            &repo,
            "main",
            "test_hold",
            json!({ "steps": 200, "step_ms": 100, "spawn_child": spawn_child }),
            false,
        )
        .await
    });
}

#[test]
fn sigkill_crash_recovery_pauses_job_and_records_dirty_unit() {
    let mut repo = TestRepo::new();
    let crashed_pid = repo.spawn_app(&["--idle-timeout", "30"], &[]);

    // Cache `Alpha` first so `dirty_unit` can mark its row `identical`.
    assert!(repo.cmd(&["status"]).status.success());
    assert_eq!(logged_state(&repo), "open");

    let job_id = repo.submit_test_job_detached(
        "main",
        json!({
            "steps": 300,
            "step_ms": 100,
            "dirty_unit": ["demo", "Alpha", 0x140001000u64]
        }),
    );

    // Wait until the job is `running` AND `Alpha` is marked `dirty_export = 1` in `rebyte.db`.
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut dirty_seen = false;
    while Instant::now() < deadline {
        if let Ok(db) = Database::open_ro(&repo.db_path())
            && let Ok(Some(job)) = db.jobs().get(job_id)
            && job.state == JobState::Running
            && let Ok(wts) = db.units().list_worktrees_with_dirty()
            && wts.iter().any(|w| w == "main")
        {
            dirty_seen = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    assert!(
        dirty_seen,
        "expected job running with dirty unit before SIGKILL"
    );

    // Simulate hard crash (`SIGKILL`) of `rebyte daemon`.
    let mut app_child = repo.spawned_apps.pop().unwrap();
    app_child.kill().expect("SIGKILL rebyte daemon");
    let _ = app_child.wait();

    // Restart `rebyte daemon` -> startup reconciliation runs BEFORE accepting clients.
    repo.spawn_app(&["--idle-timeout", "30"], &[]);

    // 1. Interrupted job is `paused` (NOT requeued) with crashed PID recorded.
    let db = Database::open_ro(&repo.db_path()).unwrap();
    let job = db.jobs().get(job_id).unwrap().unwrap();
    assert_eq!(job.state, JobState::Paused);
    assert!(
        job.error_text
            .contains(&format!("interrupted by app crash (pid {crashed_pid})")),
        "unexpected error_text: {:?}",
        job.error_text
    );
    // 2. Dirty unit was recorded in the log and `dirty_export` cleared.
    assert!(db.units().list_worktrees_with_dirty().unwrap().is_empty());
    drop(db);
    assert_eq!(logged_state(&repo), "identical");
}

#[test]
fn subscribe_client_receives_live_events_and_close_leaves_jobs_running() {
    let mut repo = TestRepo::new();
    repo.spawn_app(&["--idle-timeout", "30"], &[]);

    let job_id = repo.submit_test_job_detached("main", json!({ "steps": 25, "step_ms": 80 }));
    repo.wait_job_state(job_id, JobState::Running, Duration::from_secs(5));

    let root = repo.root.clone();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let (_welcome, mut rx) = client::subscribe(&root, "main", None)
            .await
            .expect("subscribe to rebyte daemon");
        let saw_job = tokio::time::timeout(Duration::from_secs(5), async {
            while let Some(msg) = rx.recv().await {
                if let ServerMsg::StatusEvent { jobs, .. } = msg
                    && jobs.iter().any(|j| j.id == job_id)
                {
                    return true;
                }
            }
            false
        })
        .await
        .expect("timed out waiting for StatusEvent");
        assert!(
            saw_job,
            "subscribe client never received StatusEvent for job #{job_id}"
        );

        let st = repo.cmd(&["daemon", "status", "--json"]);
        let v: Value = serde_json::from_slice(&st.stdout).unwrap();
        assert_eq!(v["subscribers"], json!(1));

        // Drop subscriber (simulating closing `rebyte ui` window) -> job MUST keep running to `done`.
        drop(rx);
        tokio::time::sleep(Duration::from_millis(150)).await;
    });

    repo.wait_job_state(job_id, JobState::Done, Duration::from_secs(6));
}
