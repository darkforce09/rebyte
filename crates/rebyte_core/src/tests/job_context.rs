use std::path::{Path, PathBuf};
use std::sync::{Arc, Barrier};

use tokio::sync::mpsc;

use crate::daemon_ipc::{ControlAction, ControlSpeed};
use crate::resources::job_context::{
    JobEvent, JobHandle, StopMode, capture, current_job_id, current_root, current_worktree,
    emit_progress, emit_stderr, emit_stdout, is_immediate_stop, is_stop_requested, stop_reason,
    with_context, with_current_job, with_job,
};

#[test]
fn job_handle_getters_and_with_current_job_borrow_without_cloning() {
    assert!(with_current_job(JobHandle::job_id).is_none());
    assert!(current_job_id().is_none());
    assert!(current_root().is_none());
    assert!(current_worktree().is_none());
    assert!(!is_stop_requested());
    assert!(!is_immediate_stop());
    assert!(stop_reason().is_none());

    let root = PathBuf::from("/tmp/rebyte-job-test");
    let handle = JobHandle::new(77, "wave-a".to_string(), root.clone(), None);
    assert_eq!(handle.job_id(), 77);
    assert_eq!(handle.worktree(), "wave-a");
    assert_eq!(handle.checkout_root(), Path::new("/tmp/rebyte-job-test"));

    let observed = with_job(handle, || {
        assert_eq!(current_job_id(), Some(77));
        assert_eq!(current_worktree().as_deref(), Some("wave-a"));
        assert_eq!(current_root().as_deref(), Some(root.as_path()));
        with_current_job(|j| {
            (
                j.job_id(),
                j.worktree().to_string(),
                j.checkout_root().to_path_buf(),
            )
        })
    });
    assert_eq!(observed, Some((77, "wave-a".to_string(), root)));
    assert!(current_job_id().is_none());
}

#[test]
fn request_stop_escalation_and_reason_visibility_are_ordered() {
    let handle = JobHandle::new(9, "main".to_string(), PathBuf::from("/repo"), None);

    // Resume is a no-op on JobHandle.
    handle.request_stop(
        ControlAction::Resume,
        ControlSpeed::Now,
        "ignored".to_string(),
    );
    assert_eq!(handle.stop_mode(), StopMode::Running);
    assert!(!handle.is_stop_requested());
    assert!(handle.stop_reason().is_none());

    with_job(handle.clone(), || {
        handle.request_stop(
            ControlAction::Pause,
            ControlSpeed::Graceful,
            "user paused".to_string(),
        );
        assert_eq!(handle.stop_mode(), StopMode::GracefulPause);
        assert!(is_stop_requested());
        assert!(!is_immediate_stop());
        assert_eq!(stop_reason().as_deref(), Some("user paused"));

        handle.request_stop(
            ControlAction::Cancel,
            ControlSpeed::Now,
            "immediate cancel".to_string(),
        );
        assert_eq!(handle.stop_mode(), StopMode::ImmediateCancel);
        assert!(is_stop_requested());
        assert!(is_immediate_stop());
        assert_eq!(stop_reason().as_deref(), Some("immediate cancel"));

        // Graceful pause cannot downgrade ImmediateCancel or overwrite its reason.
        handle.request_stop(
            ControlAction::Pause,
            ControlSpeed::Graceful,
            "stale pause".to_string(),
        );
        assert_eq!(handle.stop_mode(), StopMode::ImmediateCancel);
        assert_eq!(stop_reason().as_deref(), Some("immediate cancel"));
    });

    // Cross-thread Acquire/Release visibility check: once stop_mode transitions, stop_reason is set.
    let shared = JobHandle::new(10, "main".to_string(), PathBuf::from("/repo"), None);
    let barrier = Arc::new(Barrier::new(2));
    let reader_handle = shared.clone();
    let reader_barrier = Arc::clone(&barrier);
    let reader = std::thread::spawn(move || {
        reader_barrier.wait();
        while !reader_handle.is_stop_requested() {
            std::hint::spin_loop();
        }
        reader_handle.stop_reason()
    });
    barrier.wait();
    shared.request_stop(
        ControlAction::Cancel,
        ControlSpeed::Graceful,
        "ordered stop reason".to_string(),
    );
    assert_eq!(
        reader.join().unwrap().as_deref(),
        Some("ordered stop reason")
    );
}

#[test]
fn job_events_and_captured_context_propagate_to_spawned_threads() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let handle = JobHandle::new(42, "uav".to_string(), PathBuf::from("/repo"), Some(tx));

    with_job(handle, || {
        emit_stdout("hello stdout");
        emit_stderr("hello stderr");
        emit_progress(3, 10, "verifying");

        let captured = capture();
        let child = std::thread::spawn(move || {
            with_context(captured, || {
                assert_eq!(current_job_id(), Some(42));
                emit_stdout("from worker");
            });
        });
        child.join().unwrap();
    });

    let mut events = Vec::new();
    while let Ok(ev) = rx.try_recv() {
        events.push(ev);
    }
    assert_eq!(events.len(), 4);
    assert!(matches!(
        &events[0],
        JobEvent::Log { stream: "stdout", line } if line == "hello stdout"
    ));
    assert!(matches!(
        &events[1],
        JobEvent::Log { stream: "stderr", line } if line == "hello stderr"
    ));
    assert!(matches!(
        &events[2],
        JobEvent::Progress { done: 3, total: 10, detail } if detail == "verifying"
    ));
    assert!(matches!(
        &events[3],
        JobEvent::Log { stream: "stdout", line } if line == "from worker"
    ));
}
