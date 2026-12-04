#![forbid(unsafe_code)]
//! Phase 7 regression tests for `rebyte daemon`: ordered `JobFinished` delivery, worker panic
//! recovery (`catch_unwind`), fast shutdown with queued jobs + WAL truncation, linked-worktree
//! `packed-refs` git summary in `sync_import`, final `StatusEvent` debounce, and `worktree_remove`
//! serialization against active target worktrees.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use rebyte_core::daemon_ipc::transport::{IpcEndpoint, IpcStream};
use rebyte_core::daemon_ipc::{ClientMsg, PROTOCOL_VERSION, ServerMsg, client};
use rebyte_storage::{Database, JobState};
use serde_json::{Value, json};
use tempfile::{Builder, TempDir};

fn rebyte_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_rebyte"))
}

struct Phase7Repo {
    _dir: TempDir,
    root: PathBuf,
    spawned_apps: Vec<Child>,
    shared_build_id: String,
}

/// Starts `root`'s log with one open function in class `demo/Alpha`.
fn log_alpha(root: &Path) {
    use rebyte_storage::{FunctionRow, FunctionState, OpBody, PeerKey, UnitDoc};
    let db = Database::open_rw(&rebyte_core::workspace::rebyte_db_path_for(root)).expect("open db");
    let key = PeerKey::load_or_create(&rebyte_core::workspace::peer_key_path_for(root))
        .expect("peer key");
    db.oplog()
        .append(&key, 1, OpBody::PeerGenesis { name: "Sam".into() })
        .expect("genesis");
    let doc = UnitDoc {
        area: "demo".to_string(),
        stem: "Alpha".to_string(),
        class_name: "Alpha".to_string(),
        rows: vec![FunctionRow {
            address: 0x140001000,
            bytes: 64,
            state: FunctionState::Open,
            source: String::new(),
            symbol: String::new(),
            flags: String::new(),
            waiver: Vec::new(),
            updated_at: 0,
        }],
    };
    db.units()
        .upsert_doc("fixture", &doc, true, 0)
        .expect("stage unit");
    rebyte_core::db_access::log_cache::record_dirty_units(&db, "fixture", root).expect("record");
}

impl Phase7Repo {
    fn new() -> Self {
        let dir = Builder::new()
            .prefix("a3p7-")
            .tempdir()
            .expect("create short tempdir");
        let root = rebyte_core::workspace::resolve_path(dir.path());
        std::fs::write(root.join(".repository_root"), "a3-cpp-test\n").expect("root marker");
        let cfg_path = rebyte_core::workspace::config_path_for(&root);
        std::fs::create_dir_all(cfg_path.parent().expect("config dir")).expect("workstation dir");
        std::fs::write(&cfg_path, "{\"owner\":\"Sam\"}\n").expect("owner");
        std::fs::create_dir_all(root.join("engine/src/demo")).expect("engine dir");
        std::fs::write(
            root.join(".gitignore"),
            "/.rebyte/\n/.workstation/\n/.worktrees/\n",
        )
        .expect("gitignore");
        log_alpha(&root);
        let shared_build_id =
            rebyte_core::daemon_ipc::daemon_files::current_exe_build_id().expect("test build_id");
        Self {
            _dir: dir,
            root,
            spawned_apps: Vec::new(),
            shared_build_id,
        }
    }

    fn run_git(&self, dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir)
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
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn init_git(&self) {
        self.run_git(&self.root, &["init", "-b", "main"]);
        self.run_git(&self.root, &["add", "-A"]);
        self.run_git(&self.root, &["commit", "-m", "init"]);
    }

    fn add_worktree(&self, name: &str) -> PathBuf {
        let wt_path = self.root.join(".worktrees").join(name);
        std::fs::create_dir_all(self.root.join(".worktrees")).expect("worktrees dir");
        let wt_arg = wt_path.to_string_lossy().into_owned();
        self.run_git(&self.root, &["worktree", "add", "-b", name, &wt_arg]);
        rebyte_core::workspace::resolve_path(&wt_path)
    }

    fn cmd_in(&self, dir: &Path, args: &[&str]) -> Output {
        Command::new(rebyte_bin())
            .args(args)
            .current_dir(dir)
            .env("REBYTE_DAEMON_EXE", rebyte_bin())
            .env("REBYTE_NO_SYSTEMD_SCOPE", "1")
            .env("REBYTE_ENABLE_TEST_JOBS", "1")
            .env("REBYTE_DISABLE_MEM_GATE", "1")
            .env("REBYTE_TEST_BUILD_ID", &self.shared_build_id)
            .output()
            .expect("run rebyte command")
    }

    fn cmd(&self, args: &[&str]) -> Output {
        self.cmd_in(&self.root, args)
    }

    fn spawn_app(&mut self, extra_args: &[&str]) -> u32 {
        let child = Command::new(rebyte_bin())
            .arg("daemon")
            .args(extra_args)
            .current_dir(&self.root)
            .env("REBYTE_DAEMON_EXE", rebyte_bin())
            .env("REBYTE_NO_SYSTEMD_SCOPE", "1")
            .env("REBYTE_ENABLE_TEST_JOBS", "1")
            .env("REBYTE_DISABLE_MEM_GATE", "1")
            .env("REBYTE_TEST_BUILD_ID", &self.shared_build_id)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn rebyte daemon");
        let pid = child.id();
        self.spawned_apps.push(child);
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            let out = self.cmd(&["daemon", "status", "--json"]);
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

    fn submit_detached(&self, worktree: &str, kind: &str, params: Value) -> i64 {
        let root = self.root.clone();
        let wt = worktree.to_string();
        let kind_owned = kind.to_string();
        let outcome = client::block_on_client(async move {
            client::submit_job_streaming(&root, &wt, &kind_owned, params, true).await
        })
        .expect("submit detached job");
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
            std::thread::sleep(Duration::from_millis(35));
        }
        let actual = Database::open_ro(&self.db_path())
            .ok()
            .and_then(|db| db.jobs().get(job_id).ok().flatten())
            .map(|j| format!("{} (err={:?})", j.state.as_str(), j.error_text))
            .unwrap_or_else(|| "missing".to_string());
        panic!(
            "job #{job_id} did not reach `{}` within {:?} (actual: {actual})",
            expected.as_str(),
            timeout
        );
    }
}

impl Drop for Phase7Repo {
    fn drop(&mut self) {
        let _ = self.cmd(&["daemon", "stop", "--now"]);
        for child in &mut self.spawned_apps {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Runs an attached `test_hold` job of `steps` steps and returns the lines its client received,
/// with the job's final state and exit code.
fn attached_job_lines(steps: u64, step_ms: u64) -> (Vec<String>, (JobState, i32)) {
    let mut repo = Phase7Repo::new();
    repo.spawn_app(&["--idle-timeout", "30"]);

    let root = repo.root.clone();
    let build_id = repo.shared_build_id.clone();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio rt");

    rt.block_on(async {
        let ep = IpcEndpoint::for_main_checkout(&root);
        let stream = IpcStream::connect(&ep).await.expect("connect");
        let (mut r, mut w) = stream.split_framed();
        w.write_msg(&ClientMsg::Hello {
            protocol: PROTOCOL_VERSION,
            build_id,
            version: "0.1.0".to_string(),
            worktree: "main".to_string(),
        })
        .await
        .expect("write hello");
        assert!(matches!(
            r.read_msg::<ServerMsg>().await.expect("read welcome"),
            Some(ServerMsg::Welcome { .. })
        ));
        w.write_msg(&ClientMsg::SubmitJob {
            worktree: "main".to_string(),
            kind: "test_hold".to_string(),
            params: json!({ "steps": steps, "step_ms": step_ms }),
            detach: false,
        })
        .await
        .expect("write submit");
        assert!(matches!(
            r.read_msg::<ServerMsg>().await.expect("read accepted"),
            Some(ServerMsg::JobAccepted { .. })
        ));

        let mut logs = Vec::new();
        let finished = loop {
            match r.read_msg::<ServerMsg>().await.expect("read event") {
                Some(ServerMsg::Log { line, .. }) => logs.push(line),
                Some(ServerMsg::JobFinished {
                    state, exit_code, ..
                }) => break (state, exit_code),
                Some(_) => continue,
                None => panic!("stream ended before JobFinished"),
            }
        };
        (logs, finished)
    })
}

#[test]
fn ordered_job_finished_delivers_all_logs_before_finish() {
    let (logs, finished) = attached_job_lines(25, 1);
    assert_eq!(finished, (JobState::Done, 0));
    let expected: Vec<String> = (0..25).map(|i| format!("step={i}")).collect();
    assert_eq!(
        logs, expected,
        "all 25 log lines must arrive strictly FIFO before JobFinished"
    );
}

/// A job that prints faster than its client is served loses none of its lines: 3,000 steps
/// without a pause are 6,000 events, twelve times what the job's event channel holds.
#[test]
fn burst_of_job_lines_reaches_the_attached_client_whole() {
    let (logs, finished) = attached_job_lines(3000, 0);
    assert_eq!(finished, (JobState::Done, 0));
    assert_eq!(
        logs.len(),
        3000,
        "lines were dropped on the way to the client"
    );
    let out_of_order = logs
        .iter()
        .enumerate()
        .find(|(i, line)| **line != format!("step={i}"));
    assert_eq!(out_of_order, None, "the lines must arrive strictly FIFO");
}

#[test]
fn worker_panic_recovery_marks_done_releases_slot_and_delivers_finished() {
    let mut repo = Phase7Repo::new();
    repo.spawn_app(&["--idle-timeout", "30"]);

    let root = repo.root.clone();
    let outcome = client::block_on_client(async move {
        client::submit_job_streaming(
            &root,
            "main",
            "test_hold",
            json!({ "panic_message": "boom phase7 panic" }),
            false,
        )
        .await
    })
    .expect("panicking job should still return JobFinished cleanly");

    assert_eq!(outcome.state, JobState::Done);
    assert_eq!(outcome.exit_code, 1);
    assert!(
        outcome.error_text.contains("boom phase7 panic"),
        "expected panic payload in error_text, got: {:?}",
        outcome.error_text
    );

    let db = Database::open_ro(&repo.db_path()).expect("open ro");
    let row = db.jobs().get(outcome.job_id).expect("get").expect("row");
    assert_eq!(row.state, JobState::Done);
    assert_eq!(row.exit_code, Some(1));
    assert!(row.error_text.contains("boom phase7 panic"));
    drop(db);

    // Worktree slot MUST be released immediately so the next heavy job runs to completion.
    let next_id = repo.submit_detached("main", "test_hold", json!({ "steps": 2, "step_ms": 10 }));
    repo.wait_job_state(next_id, JobState::Done, Duration::from_secs(5));
}

#[test]
fn graceful_shutdown_with_queued_jobs_exits_fast_and_truncates_wal() {
    let mut repo = Phase7Repo::new();
    repo.spawn_app(&["--idle-timeout", "30"]);

    // Job 1 holds `main` busy; jobs 2..=4 remain `Queued` behind it.
    let running_id =
        repo.submit_detached("main", "test_hold", json!({ "steps": 80, "step_ms": 50 }));
    repo.wait_job_state(running_id, JobState::Running, Duration::from_secs(5));
    let q1 = repo.submit_detached("main", "test_hold", json!({ "steps": 10, "step_ms": 50 }));
    let q2 = repo.submit_detached("main", "test_hold", json!({ "steps": 10, "step_ms": 50 }));
    let q3 = repo.submit_detached("main", "test_hold", json!({ "steps": 10, "step_ms": 50 }));

    let start = Instant::now();
    let stop_out = repo.cmd(&["daemon", "stop"]);
    assert!(
        stop_out.status.success(),
        "daemon stop failed: {}",
        String::from_utf8_lossy(&stop_out.stderr)
    );

    // Wait for daemon process to exit; must be well below the old 5s queued-job hang.
    let mut daemon_child = repo.spawned_apps.pop().expect("daemon child");
    let exit_deadline = Instant::now() + Duration::from_secs(4);
    let mut exited = false;
    while Instant::now() < exit_deadline {
        if let Ok(Some(_)) = daemon_child.try_wait() {
            exited = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    if !exited {
        let _ = daemon_child.kill();
    }
    let _ = daemon_child.wait();
    assert!(
        exited,
        "daemon did not exit promptly on graceful stop with queued jobs"
    );
    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_secs(3),
        "expected fast graceful shutdown without 5s queued-job hang, took {:?}",
        elapsed
    );

    let db = Database::open_ro(&repo.db_path()).expect("open ro");
    for qid in [q1, q2, q3] {
        let row = db.jobs().get(qid).expect("get").expect("row");
        assert_eq!(row.state, JobState::Paused);
        assert_eq!(row.summary, "app shutdown (graceful)");
    }
    drop(db);

    let wal_path = rebyte_core::workspace::db_dir_for(&repo.root).join("rebyte.db-wal");
    let wal_len = std::fs::metadata(&wal_path).map(|m| m.len()).unwrap_or(0);
    assert_eq!(wal_len, 0, "expected truncated WAL on graceful shutdown");
}

#[test]
fn status_on_linked_worktree_resolves_packed_refs_git_head() {
    let mut repo = Phase7Repo::new();
    repo.init_git();
    let wt_packed = repo.add_worktree("wt-packed");
    let expected_sha = repo.run_git(&wt_packed, &["rev-parse", "HEAD"]);
    // Pack all refs so `refs/heads/wt-packed` lives exclusively in `<common_dir>/packed-refs`.
    repo.run_git(&repo.root, &["pack-refs", "--all", "--prune"]);

    repo.spawn_app(&["--idle-timeout", "30"]);
    let imp = repo.cmd_in(&wt_packed, &["status"]);
    assert!(
        imp.status.success(),
        "status failed: {}{}",
        String::from_utf8_lossy(&imp.stdout),
        String::from_utf8_lossy(&imp.stderr)
    );

    let db = Database::open_ro(&repo.db_path()).expect("open ro");
    let row = db
        .worktrees()
        .list()
        .expect("list worktrees")
        .into_iter()
        .find(|w| w.worktree == "wt-packed")
        .expect("wt-packed worktree row");
    assert_eq!(row.branch, "wt-packed");
    assert_eq!(row.git_head, expected_sha);
}

#[test]
fn subscribe_receives_final_done_status_event_after_rapid_job() {
    let mut repo = Phase7Repo::new();
    repo.spawn_app(&["--idle-timeout", "30"]);

    let root = repo.root.clone();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio rt");

    rt.block_on(async {
        let (_welcome, mut rx) = client::subscribe(&root, "main", None)
            .await
            .expect("subscribe");
        let job_id = client::submit_job_streaming(
            &root,
            "main",
            "test_hold",
            json!({ "steps": 2, "step_ms": 15 }),
            true,
        )
        .await
        .expect("submit fast job")
        .job_id;

        let saw_done = tokio::time::timeout(Duration::from_secs(5), async {
            while let Some(msg) = rx.recv().await {
                if let ServerMsg::StatusEvent { jobs, .. } = msg
                    && jobs
                        .iter()
                        .any(|j| j.id == job_id && j.state == JobState::Done)
                {
                    return true;
                }
            }
            false
        })
        .await
        .expect("timed out waiting for trailing Done StatusEvent");
        assert!(saw_done, "subscriber missed final Done StatusEvent");
    });
}

#[test]
fn worktree_remove_waits_for_active_heavy_job_on_target_worktree() {
    let mut repo = Phase7Repo::new();
    repo.init_git();
    let _wt_target = repo.add_worktree("wt-target");
    repo.spawn_app(&["--idle-timeout", "30"]);

    let heavy_id = repo.submit_detached(
        "wt-target",
        "test_hold",
        json!({ "steps": 120, "step_ms": 50 }),
    );
    repo.wait_job_state(heavy_id, JobState::Running, Duration::from_secs(5));

    let rm_id = repo.submit_detached(
        "main",
        "worktree_remove",
        json!({ "target_worktree": "wt-target" }),
    );

    // Give dispatcher time to tick: `worktree_remove` must stay `Queued` while `wt-target` is busy.
    std::thread::sleep(Duration::from_millis(300));
    let db = Database::open_ro(&repo.db_path()).expect("open ro");
    assert_eq!(
        db.jobs().get(rm_id).expect("get").expect("row").state,
        JobState::Queued,
        "worktree_remove must not race an active heavy job on target_worktree"
    );
    drop(db);

    // Stop `wt-target`'s heavy job -> `worktree_remove` dispatches immediately and completes.
    let stop = repo.cmd(&["stop", "--job", &heavy_id.to_string(), "--now"]);
    assert!(stop.status.success());
    repo.wait_job_state(heavy_id, JobState::Cancelled, Duration::from_secs(5));
    repo.wait_job_state(rm_id, JobState::Done, Duration::from_secs(5));

    let db = Database::open_ro(&repo.db_path()).expect("open ro");
    assert!(
        !db.worktrees()
            .list()
            .expect("list worktrees")
            .iter()
            .any(|w| w.worktree == "wt-target"),
        "expected wt-target removed after heavy job ended"
    );
}
