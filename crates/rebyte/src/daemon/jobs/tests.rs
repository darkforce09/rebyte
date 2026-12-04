//! Unit tests for `git_head`, `JobPhase` C8 transitions, `worktree_remove` slot reservation,
//! ordered `JobFinished` delivery, read-only SQLite lifecycle, and zero-hang shutdown.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use rebyte_core::daemon_ipc::{ControlAction, ControlScope, ControlSpeed, ServerMsg};
use rebyte_core::job_context::JobHandle;
use rebyte_storage::{Database, JobState, NewJob, WriterHandle};
use serde_json::json;
use tempfile::TempDir;
use tokio::sync::{Notify, broadcast};

use super::{
    InFlightJob, JobManager, JobPhase, escalate_pending_stop, extra_worktree_for_job,
    read_git_head_summary,
};
use crate::runtime::slot_scheduler::Scheduler;

struct TestHarness {
    main_checkout: PathBuf,
    db_path: PathBuf,
    writer: WriterHandle,
    status_gen: Arc<AtomicU64>,
    mgr: Arc<JobManager>,
    rt: Option<tokio::runtime::Runtime>,
    _dir: TempDir,
}

impl TestHarness {
    fn new() -> Self {
        let dir = TempDir::new().expect("tempdir");
        let main_checkout = dir.path().canonicalize().expect("canonicalize tempdir");
        std::fs::write(main_checkout.join(".repository_root"), "test\n").expect("root marker");
        let db_path = rebyte_core::workspace::rebyte_db_path_for(&main_checkout);
        let writer = WriterHandle::spawn(db_path.clone(), None, None).expect("spawn db writer");
        let scheduler = Arc::new(Scheduler::new(2, 2, 1));
        let status_gen = Arc::new(AtomicU64::new(0));
        let status_notify = Arc::new(Notify::new());
        let mgr = Arc::new(JobManager::new(
            main_checkout.clone(),
            db_path.clone(),
            writer.clone(),
            scheduler,
            Arc::clone(&status_gen),
            status_notify,
        ));
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("tokio runtime");
        Self {
            main_checkout,
            db_path,
            writer,
            status_gen,
            mgr,
            rt: Some(rt),
            _dir: dir,
        }
    }

    fn rt(&self) -> &tokio::runtime::Runtime {
        self.rt.as_ref().expect("test runtime active")
    }

    fn add_worktree_dir(&self, name: &str) -> PathBuf {
        let wt = self.main_checkout.join(".worktrees").join(name);
        std::fs::create_dir_all(&wt).expect("create worktree dir");
        std::fs::write(wt.join(".repository_root"), "test\n").expect("wt root marker");
        wt
    }

    fn wait_job_state(&self, job_id: i64, expected: JobState) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if let Ok(db) = Database::open_ro(&self.db_path)
                && let Ok(Some(row)) = db.jobs().get(job_id)
                && row.state == expected
            {
                return;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        let actual = Database::open_ro(&self.db_path)
            .ok()
            .and_then(|db| db.jobs().get(job_id).ok().flatten())
            .map(|r| format!("{} ({:?})", r.state.as_str(), r.error_text))
            .unwrap_or_else(|| "missing".to_string());
        panic!(
            "job #{job_id} did not reach `{}` (actual: {actual})",
            expected.as_str()
        );
    }
}

impl Drop for TestHarness {
    fn drop(&mut self) {
        self.mgr.close_ro_db();
        drop(self.rt.take());
        let _ = self.writer.shutdown();
    }
}

#[test]
fn git_head_resolves_standard_detached_linked_worktree_and_packed_refs() {
    let dir = TempDir::new().expect("tempdir");
    let main = dir.path().join("main");
    let git_dir = main.join(".git");
    std::fs::create_dir_all(git_dir.join("refs/heads")).expect("refs/heads");

    // 1. Standard repo with flexible `ref:` whitespace and loose ref.
    let sha_main = "1111111111111111111111111111111111111111";
    std::fs::write(git_dir.join("HEAD"), "ref:   refs/heads/main\n").expect("HEAD");
    std::fs::write(git_dir.join("refs/heads/main"), format!("{sha_main}\n")).expect("loose ref");
    assert_eq!(
        read_git_head_summary(&main),
        ("main".to_string(), sha_main.to_string())
    );

    // 2. Flexible `ref:` with no space after colon.
    std::fs::write(git_dir.join("HEAD"), "ref:refs/heads/main\n").expect("HEAD no-space");
    assert_eq!(
        read_git_head_summary(&main),
        ("main".to_string(), sha_main.to_string())
    );

    // 3. Detached HEAD.
    let sha_detached = "2222222222222222222222222222222222222222";
    std::fs::write(git_dir.join("HEAD"), format!("{sha_detached}\n")).expect("detached HEAD");
    assert_eq!(
        read_git_head_summary(&main),
        (String::new(), sha_detached.to_string())
    );

    // 4. Linked worktree using `gitdir:`, relative `commondir`, and `packed-refs` fallback.
    let wt_git_dir = git_dir.join("worktrees/wt-packed");
    std::fs::create_dir_all(&wt_git_dir).expect("wt git dir");
    std::fs::write(wt_git_dir.join("commondir"), "../..\n").expect("commondir");
    std::fs::write(wt_git_dir.join("HEAD"), "ref: refs/heads/feat/packed\n").expect("wt HEAD");
    let sha_packed = "3333333333333333333333333333333333333333";
    std::fs::write(
        git_dir.join("packed-refs"),
        format!(
            "# pack-refs with: peeled fully-peeled sorted\n\
             4444444444444444444444444444444444444444 refs/tags/v1\n\
             ^5555555555555555555555555555555555555555\n\
             {sha_packed} refs/heads/feat/packed\n"
        ),
    )
    .expect("packed-refs");
    let wt_checkout = main.join(".worktrees/wt-packed");
    std::fs::create_dir_all(&wt_checkout).expect("wt checkout");
    std::fs::write(
        wt_checkout.join(".git"),
        format!("gitdir: {}\n", wt_git_dir.display()),
    )
    .expect("wt .git file");
    assert_eq!(
        read_git_head_summary(&wt_checkout),
        ("feat/packed".to_string(), sha_packed.to_string())
    );

    // 5. Linked worktree with loose ref inside common_dir takes precedence over packed-refs.
    let sha_loose = "6666666666666666666666666666666666666666";
    std::fs::create_dir_all(git_dir.join("refs/heads/feat")).expect("refs/heads/feat");
    std::fs::write(
        git_dir.join("refs/heads/feat/packed"),
        format!("{sha_loose}\n"),
    )
    .expect("loose common ref");
    assert_eq!(
        read_git_head_summary(&wt_checkout),
        ("feat/packed".to_string(), sha_loose.to_string())
    );

    // 6. Invalid `.git` file lacking `gitdir:` prefix fails closed.
    let bad = dir.path().join("bad-checkout");
    std::fs::create_dir_all(&bad).expect("bad dir");
    std::fs::write(bad.join(".git"), "not_gitdir: /tmp/somewhere\n").expect("bad .git");
    assert_eq!(read_git_head_summary(&bad), (String::new(), String::new()));
}

#[test]
fn escalate_pending_stop_monotonically_prefers_cancel_and_now() {
    let p_g = escalate_pending_stop(
        None,
        ControlAction::Pause,
        ControlSpeed::Graceful,
        "paused gracefully".to_string(),
    );
    assert_eq!(p_g.0, ControlAction::Pause);
    assert_eq!(p_g.1, ControlSpeed::Graceful);

    // Graceful Pause -> Immediate Pause
    let p_n = escalate_pending_stop(
        Some(p_g.clone()),
        ControlAction::Pause,
        ControlSpeed::Now,
        "paused immediately".to_string(),
    );
    assert_eq!(p_n.0, ControlAction::Pause);
    assert_eq!(p_n.1, ControlSpeed::Now);

    // Immediate Pause + Graceful Pause stays Immediate Pause (never downgrades)
    let p_n_keep = escalate_pending_stop(
        Some(p_n.clone()),
        ControlAction::Pause,
        ControlSpeed::Graceful,
        "paused gracefully".to_string(),
    );
    assert_eq!(p_n_keep.0, ControlAction::Pause);
    assert_eq!(p_n_keep.1, ControlSpeed::Now);
    assert_eq!(p_n_keep.2, "paused immediately");

    // Immediate Pause + Graceful Cancel escalates to Immediate Cancel
    let c_n = escalate_pending_stop(
        Some(p_n),
        ControlAction::Cancel,
        ControlSpeed::Graceful,
        "cancelled gracefully".to_string(),
    );
    assert_eq!(c_n.0, ControlAction::Cancel);
    assert_eq!(c_n.1, ControlSpeed::Now);

    // Immediate Cancel + Graceful Pause stays Immediate Cancel
    let c_n_keep = escalate_pending_stop(
        Some(c_n),
        ControlAction::Pause,
        ControlSpeed::Graceful,
        "paused gracefully".to_string(),
    );
    assert_eq!(c_n_keep.0, ControlAction::Cancel);
    assert_eq!(c_n_keep.1, ControlSpeed::Now);

    // Graceful Cancel + Immediate Pause escalates to Immediate Cancel
    let c_g = escalate_pending_stop(
        Some(p_g),
        ControlAction::Cancel,
        ControlSpeed::Graceful,
        "cancelled gracefully".to_string(),
    );
    assert_eq!(c_g.0, ControlAction::Cancel);
    assert_eq!(c_g.1, ControlSpeed::Graceful);
    let c_g_plus_p_n = escalate_pending_stop(
        Some(c_g),
        ControlAction::Pause,
        ControlSpeed::Now,
        "paused immediately".to_string(),
    );
    assert_eq!(c_g_plus_p_n.0, ControlAction::Cancel);
    assert_eq!(c_g_plus_p_n.1, ControlSpeed::Now);
}

#[test]
fn extra_worktree_for_job_extracts_worktree_remove_target_only() {
    assert_eq!(
        extra_worktree_for_job("worktree_remove", &json!({ "target_worktree": "wt-b" })),
        Some("wt-b".to_string())
    );
    assert_eq!(
        extra_worktree_for_job("worktree_remove", &json!({ "target_worktree": "" })),
        None
    );
    assert_eq!(
        extra_worktree_for_job("verify", &json!({ "target_worktree": "wt-b" })),
        None
    );
}

#[test]
fn launching_phase_defers_and_escalates_stop_until_worker_starts() {
    let h = TestHarness::new();
    let (job_id, mut rx) = h
        .mgr
        .submit_job("main", "unknown_phase7_test", json!({}))
        .expect("submit job");

    // Simulate dispatcher reserving `job_id` in `JobPhase::Launching` before `spawn_job_worker`.
    {
        let mut table = h.mgr.table.lock().expect("table lock");
        let entry = table.in_flight.get_mut(&job_id).expect("in_flight entry");
        entry.phase = JobPhase::Launching { pending_stop: None };
    }
    assert!(h.mgr.has_running_workers());

    // First control: Graceful Pause recorded on `Launching` without mutating SQLite.
    let paused = h
        .mgr
        .apply_control(
            ControlAction::Pause,
            &ControlScope::Job { id: job_id },
            ControlSpeed::Graceful,
        )
        .expect("pause launching");
    assert_eq!(paused, vec![job_id]);
    let db = Database::open_ro(&h.db_path).expect("open ro");
    assert_eq!(
        db.jobs().get(job_id).expect("get").expect("row").state,
        JobState::Queued,
        "control on Launching job must not mutate SQLite behind worker"
    );

    // Second control: Immediate Cancel escalates `pending_stop` to `(Cancel, Now)`.
    let cancelled = h
        .mgr
        .apply_control(
            ControlAction::Cancel,
            &ControlScope::Job { id: job_id },
            ControlSpeed::Now,
        )
        .expect("cancel launching");
    assert_eq!(cancelled, vec![job_id]);
    let job_row = db.jobs().get(job_id).expect("get").expect("row");
    assert_eq!(job_row.state, JobState::Queued);
    drop(db);

    // Worker starts: claims `Queued -> Running`, applies escalated `(Cancel, Now)`, skips exec,
    // writes `Cancelled (130)`, frees slot, and delivers `JobFinished` cleanly.
    h.mgr.spawn_job_worker(job_row, true, None, h.rt().handle());
    h.wait_job_state(job_id, JobState::Cancelled);
    // The worker writes `Cancelled` before it frees its in-memory slot, so wait for the slot.
    let deadline = Instant::now() + Duration::from_secs(5);
    while h.mgr.has_running_workers() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!h.mgr.has_running_workers());

    let finished = h.rt().block_on(async {
        tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                match rx.recv().await {
                    Ok(ServerMsg::JobFinished {
                        state, exit_code, ..
                    }) => return (state, exit_code),
                    Ok(_) => continue,
                    Err(err) => panic!("channel ended before JobFinished: {err}"),
                }
            }
        })
        .await
        .expect("timed out waiting for JobFinished")
    });
    assert_eq!(finished, (JobState::Cancelled, 130));
}

#[test]
fn spawn_job_worker_skips_when_conditional_sql_transition_fails() {
    let h = TestHarness::new();
    let (job_id, _rx) = h
        .mgr
        .submit_job("main", "unknown_phase7_test", json!({}))
        .expect("submit");
    let job_row = Database::open_ro(&h.db_path)
        .expect("ro")
        .jobs()
        .get(job_id)
        .expect("get")
        .expect("row");

    // Reserve `Launching` in memory, while DB row was already transitioned to `Cancelled`.
    {
        let mut table = h.mgr.table.lock().expect("table lock");
        table.in_flight.get_mut(&job_id).expect("entry").phase =
            JobPhase::Launching { pending_stop: None };
    }
    h.writer
        .write(move |db| {
            db.jobs().transition_from(
                job_id,
                JobState::Queued,
                JobState::Cancelled,
                None,
                Some(1),
                None,
                Some(130),
                Some("already cancelled"),
                Some("already cancelled"),
            )
        })
        .expect("pre-cancel in db");

    h.mgr.spawn_job_worker(job_row, true, None, h.rt().handle());
    assert!(
        !h.mgr.has_running_workers(),
        "failed conditional claim must release Launching reservation"
    );
    let final_row = Database::open_ro(&h.db_path)
        .expect("ro")
        .jobs()
        .get(job_id)
        .expect("get")
        .expect("row");
    assert_eq!(final_row.state, JobState::Cancelled);
}

#[test]
fn dispatch_serializes_worktree_remove_against_active_target_worktree() {
    let h = TestHarness::new();
    let wt_b = h.add_worktree_dir("wt-b");
    h.mgr.register_session("wt-b").expect("register wt-b");

    // Simulate an active heavy job currently running on `wt-b`.
    let fake_running_id = 99_999;
    {
        let (tx, _) = broadcast::channel(16);
        let handle = JobHandle::new(fake_running_id, "wt-b".to_string(), wt_b, None);
        let mut table = h.mgr.table.lock().expect("table lock");
        table.in_flight.insert(
            fake_running_id,
            InFlightJob {
                worktree: "wt-b".to_string(),
                extra_worktree: None,
                heavy: true,
                phase: JobPhase::Running { handle },
                tx,
            },
        );
    }

    let (rm_id, _rx) = h
        .mgr
        .submit_job(
            "main",
            "worktree_remove",
            json!({ "target_worktree": "wt-b" }),
        )
        .expect("submit worktree_remove");

    // Dispatch must NOT launch `worktree_remove` while `wt-b` has an active heavy job.
    h.mgr.dispatch_ready_jobs(h.rt().handle());
    {
        let table = h.mgr.table.lock().expect("table lock");
        assert!(
            matches!(
                table.in_flight.get(&rm_id).map(|e| &e.phase),
                Some(JobPhase::Queued)
            ),
            "worktree_remove must stay Queued while target worktree is busy"
        );
    }

    // Release `wt-b`'s heavy job -> next dispatch launches `worktree_remove` to `Done`.
    {
        let mut table = h.mgr.table.lock().expect("table lock");
        table.in_flight.remove(&fake_running_id);
    }
    h.mgr.dispatch_ready_jobs(h.rt().handle());
    h.wait_job_state(rm_id, JobState::Done);
}

#[test]
fn begin_shutdown_transitions_queued_jobs_and_leaves_zero_running_workers() {
    // 1. Graceful shutdown pauses queued jobs and emits `JobFinished { Paused }`.
    {
        let h = TestHarness::new();
        let gen_before = h.status_gen.load(Ordering::Acquire);
        let (id1, mut rx1) = h
            .mgr
            .submit_job("main", "unknown_phase7_test", json!({}))
            .expect("submit 1");
        let (id2, mut rx2) = h
            .mgr
            .submit_job("main", "unknown_phase7_test", json!({}))
            .expect("submit 2");
        assert!(h.status_gen.load(Ordering::Acquire) > gen_before);

        h.mgr.begin_shutdown(ControlSpeed::Graceful);
        assert!(
            !h.mgr.has_running_workers(),
            "queued jobs must not keep has_running_workers() true during shutdown"
        );

        let db = Database::open_ro(&h.db_path).expect("ro");
        for id in [id1, id2] {
            let row = db.jobs().get(id).expect("get").expect("row");
            assert_eq!(row.state, JobState::Paused);
            assert_eq!(row.summary, "app shutdown (graceful)");
        }
        drop(db);

        for rx in [&mut rx1, &mut rx2] {
            let msg = h
                .rt()
                .block_on(async { tokio::time::timeout(Duration::from_secs(2), rx.recv()).await })
                .expect("timeout")
                .expect("msg");
            assert!(matches!(
                msg,
                ServerMsg::JobFinished {
                    state: JobState::Paused,
                    exit_code: 0,
                    ..
                }
            ));
        }

        // Submissions after shutdown are rejected cleanly.
        assert!(h.mgr.submit_job("main", "verify", json!({})).is_err());
    }

    // 2. Immediate shutdown cancels queued jobs with exit_code 130.
    {
        let h = TestHarness::new();
        let (id1, mut rx1) = h
            .mgr
            .submit_job("main", "unknown_phase7_test", json!({}))
            .expect("submit 1");
        h.mgr.begin_shutdown(ControlSpeed::Now);
        assert!(!h.mgr.has_running_workers());

        let db = Database::open_ro(&h.db_path).expect("ro");
        let row = db.jobs().get(id1).expect("get").expect("row");
        assert_eq!(row.state, JobState::Cancelled);
        assert_eq!(row.exit_code, Some(130));
        drop(db);

        let msg = h
            .rt()
            .block_on(async { tokio::time::timeout(Duration::from_secs(2), rx1.recv()).await })
            .expect("timeout")
            .expect("msg");
        assert!(matches!(
            msg,
            ServerMsg::JobFinished {
                state: JobState::Cancelled,
                exit_code: 130,
                ..
            }
        ));
    }
}

#[test]
fn close_ro_db_blocks_reopen_and_permits_wal_checkpoint_truncate() {
    let h = TestHarness::new();
    let _ = h.mgr.submit_job("main", "unknown_phase7_test", json!({}));
    assert_eq!(h.mgr.job_counts(), (0, 1, 0));
    assert_eq!(h.mgr.job_summaries(None).len(), 1);
    assert!(h.mgr.list_sessions().contains(&"main".to_string()));

    h.mgr.close_ro_db();
    assert!(
        h.mgr.read_db(|db| db.jobs().count_active()).is_err(),
        "closed RO db must refuse re-open"
    );
    h.writer.shutdown().expect("writer shutdown");
    let wal_path = rebyte_core::workspace::db_dir_for(&h.main_checkout).join("rebyte.db-wal");
    let wal_len = std::fs::metadata(&wal_path).map(|m| m.len()).unwrap_or(0);
    assert_eq!(wal_len, 0, "expected WAL truncated after close_ro_db");
}

#[test]
fn worker_early_worktree_error_cleans_up_in_flight_and_emits_finished() {
    let h = TestHarness::new();
    let job_id = h
        .writer
        .write(|db| {
            db.jobs().insert(&NewJob {
                worktree: "nonexistent-wt".to_string(),
                checkout_path: "/nonexistent".to_string(),
                kind: "verify".to_string(),
                state: JobState::Queued,
                params_json: "{}".to_string(),
                created_at: 1,
                app_pid: None,
            })
        })
        .expect("insert bad wt job");
    let (tx, mut rx) = broadcast::channel(16);
    {
        let mut table = h.mgr.table.lock().expect("table lock");
        table.in_flight.insert(
            job_id,
            InFlightJob {
                worktree: "nonexistent-wt".to_string(),
                extra_worktree: None,
                heavy: true,
                phase: JobPhase::Launching { pending_stop: None },
                tx,
            },
        );
    }
    let job_row = Database::open_ro(&h.db_path)
        .expect("ro")
        .jobs()
        .get(job_id)
        .expect("get")
        .expect("row");
    h.mgr.spawn_job_worker(job_row, true, None, h.rt().handle());

    assert!(!h.mgr.has_running_workers());
    let msg = h
        .rt()
        .block_on(async { tokio::time::timeout(Duration::from_secs(2), rx.recv()).await })
        .expect("timeout")
        .expect("msg");
    assert!(matches!(
        msg,
        ServerMsg::JobFinished {
            state: JobState::Done,
            exit_code: 1,
            ..
        }
    ));
    let final_row = Database::open_ro(&h.db_path)
        .expect("ro")
        .jobs()
        .get(job_id)
        .expect("get")
        .expect("row");
    assert_eq!(final_row.state, JobState::Done);
    assert_eq!(final_row.exit_code, Some(1));
}
