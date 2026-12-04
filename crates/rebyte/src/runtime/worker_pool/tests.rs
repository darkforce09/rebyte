//! Unit tests for the persistent panic-resilient OS thread worker pool.

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use rebyte_core::daemon_ipc::{ControlAction, ControlSpeed};
use rebyte_core::job_context::{JobHandle, with_job};

use super::{WorkerOutcome, resilient_map};

#[test]
fn ok_retry_once_and_double_panic_outcomes() {
    let calls = Arc::new(AtomicUsize::new(0));
    let calls_ref = Arc::clone(&calls);
    let jobs: Arc<[&'static str]> = Arc::from(["ok", "die-once"]);
    let done = resilient_map(jobs, 2, move |job| {
        if *job == "die-once" && calls_ref.fetch_add(1, Ordering::SeqCst) == 0 {
            panic!("a worker death");
        }
        format!("done-{job}")
    });
    assert_eq!(
        done,
        vec![
            WorkerOutcome::Ok("done-ok".to_string()),
            WorkerOutcome::Ok("done-die-once".to_string()),
        ]
    );

    let always_die_calls = Arc::new(AtomicUsize::new(0));
    let calls_ref = Arc::clone(&always_die_calls);
    let jobs: Arc<[&'static str]> = Arc::from(["die"]);
    let done: Vec<WorkerOutcome<String>> = resilient_map(jobs, 2, move |job| {
        assert_eq!(*job, "die");
        calls_ref.fetch_add(1, Ordering::SeqCst);
        panic!("always dies");
    });
    assert_eq!(done, vec![WorkerOutcome::Panicked]);
    assert_eq!(always_die_calls.load(Ordering::SeqCst), 2);
}

#[test]
fn graceful_stop_marks_unstarted_items_cancelled_and_never_retries() {
    let handle = JobHandle::new(99, "main".to_string(), PathBuf::from("."), None);
    let handle_in_worker = handle.clone();
    let invocations = Arc::new(AtomicUsize::new(0));
    let inv_ref = Arc::clone(&invocations);

    let jobs: Arc<[usize]> = Arc::from([0usize, 1, 2, 3, 4]);
    let outcomes = with_job(handle, move || {
        resilient_map(jobs, 1, move |&item| {
            inv_ref.fetch_add(1, Ordering::SeqCst);
            if item == 0 {
                handle_in_worker.request_stop(
                    ControlAction::Cancel,
                    ControlSpeed::Graceful,
                    "test stop".to_string(),
                );
            }
            item * 10
        })
    });

    assert_eq!(invocations.load(Ordering::SeqCst), 1);
    assert_eq!(
        outcomes,
        vec![
            WorkerOutcome::Ok(0),
            WorkerOutcome::Cancelled,
            WorkerOutcome::Cancelled,
            WorkerOutcome::Cancelled,
            WorkerOutcome::Cancelled,
        ]
    );
}

#[test]
fn worker_threads_persist_thread_locals_across_consecutive_calls() {
    thread_local! {
        static STICKY_TOKEN: Cell<usize> = const { Cell::new(0) };
    }

    let first_jobs: Arc<[usize]> = Arc::from([42usize]);
    let first = resilient_map(first_jobs, 1, |&val| {
        STICKY_TOKEN.with(|cell| {
            cell.set(val);
            cell.get()
        })
    });
    assert_eq!(first, vec![WorkerOutcome::Ok(42)]);

    let second_jobs: Arc<[usize]> = Arc::from([0usize]);
    let second = resilient_map(second_jobs, 1, |_| STICKY_TOKEN.with(Cell::get));
    assert_eq!(second, vec![WorkerOutcome::Ok(42)]);
}

#[test]
fn empty_jobs_returns_empty_outcomes() {
    let jobs: Arc<[usize]> = Arc::from([]);
    let out = resilient_map(jobs, 4, |&n| n + 1);
    assert!(out.is_empty());
}
