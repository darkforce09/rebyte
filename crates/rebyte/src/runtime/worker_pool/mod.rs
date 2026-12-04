//! Persistent on-demand OS thread pool that runs work items in parallel, retries panicking items once,
//! and cleanly distinguishes panics from graceful stop cancellations.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

/// Idle duration after which an unused pool worker thread exits to release thread-local memory.
const IDLE_TTL: Duration = Duration::from_secs(90);

/// Result of executing one work item in [`resilient_map`].
#[derive(Debug, PartialEq, Eq)]
pub enum WorkerOutcome<R> {
    /// Completed without panicking.
    Ok(R),
    /// Panicked on both the initial attempt and the single retry.
    Panicked,
    /// Skipped because a stop was requested before execution began.
    Cancelled,
}

type PoolTask = Box<dyn FnOnce() + Send + 'static>;

struct BatchLatch {
    remaining: Mutex<usize>,
    cv: Condvar,
}

impl BatchLatch {
    fn new(count: usize) -> Arc<Self> {
        Arc::new(Self {
            remaining: Mutex::new(count),
            cv: Condvar::new(),
        })
    }

    fn complete_one(&self) {
        let mut rem = self.remaining.lock().unwrap_or_else(|err| err.into_inner());
        *rem = rem.saturating_sub(1);
        if *rem == 0 {
            self.cv.notify_all();
        }
    }

    fn wait(&self) {
        let mut rem = self.remaining.lock().unwrap_or_else(|err| err.into_inner());
        while *rem > 0 {
            rem = self.cv.wait(rem).unwrap_or_else(|err| err.into_inner());
        }
    }
}

struct BatchPermit {
    latch: Arc<BatchLatch>,
}

impl Drop for BatchPermit {
    fn drop(&mut self) {
        self.latch.complete_one();
    }
}

struct PoolJob {
    run: PoolTask,
    permit: BatchPermit,
}

struct IdleWorker {
    slot: Mutex<Option<PoolJob>>,
    cv: Condvar,
}

struct GlobalPool {
    idle: Mutex<Vec<Arc<IdleWorker>>>,
    next_thread_id: AtomicU64,
    idle_ttl: Duration,
}

impl GlobalPool {
    fn new(idle_ttl: Duration) -> Arc<Self> {
        Arc::new(Self {
            idle: Mutex::new(Vec::new()),
            next_thread_id: AtomicU64::new(0),
            idle_ttl,
        })
    }

    fn dispatch(self: &Arc<Self>, tasks: Vec<PoolTask>) {
        let count = tasks.len();
        if count == 0 {
            return;
        }
        let latch = BatchLatch::new(count);
        for run in tasks {
            let job = PoolJob {
                run,
                permit: BatchPermit {
                    latch: Arc::clone(&latch),
                },
            };
            let recycled = self
                .idle
                .lock()
                .unwrap_or_else(|err| err.into_inner())
                .pop();
            if let Some(worker) = recycled {
                let mut slot = worker.slot.lock().unwrap_or_else(|err| err.into_inner());
                *slot = Some(job);
                drop(slot);
                worker.cv.notify_one();
            } else {
                let id = self.next_thread_id.fetch_add(1, Ordering::Relaxed);
                let pool = Arc::clone(self);
                std::thread::Builder::new()
                    .name(format!("worker-{id}"))
                    .spawn(move || worker_loop(pool, job))
                    .expect("spawn worker thread");
            }
        }
        latch.wait();
    }
}

fn worker_loop(pool: Arc<GlobalPool>, first_job: PoolJob) {
    let handle = Arc::new(IdleWorker {
        slot: Mutex::new(None),
        cv: Condvar::new(),
    });
    let mut current = first_job;
    loop {
        let PoolJob { run, permit } = current;
        run();
        // Register as idle before dropping `permit` so consecutive `resilient_map` calls
        // deterministically reuse warm OS threads and their thread-locals.
        pool.idle
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .push(Arc::clone(&handle));
        drop(permit);

        let next_job = {
            let mut slot = handle.slot.lock().unwrap_or_else(|err| err.into_inner());
            let deadline = Instant::now() + pool.idle_ttl;
            loop {
                if let Some(job) = slot.take() {
                    break Some(job);
                }
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    break None;
                }
                let (next_slot, wait_res) = handle
                    .cv
                    .wait_timeout(slot, remaining)
                    .unwrap_or_else(|err| err.into_inner());
                slot = next_slot;
                if let Some(job) = slot.take() {
                    break Some(job);
                }
                if wait_res.timed_out() {
                    break None;
                }
            }
        };

        if let Some(job) = next_job {
            current = job;
            continue;
        }

        // Timed out while idle: remove ourselves from `pool.idle` to exit cleanly.
        let removed = {
            let mut idle = pool.idle.lock().unwrap_or_else(|err| err.into_inner());
            if let Some(pos) = idle.iter().rposition(|w| Arc::ptr_eq(w, &handle)) {
                idle.remove(pos);
                true
            } else {
                false
            }
        };
        if removed {
            return;
        }

        // A dispatcher already popped `handle` from `pool.idle` right as we timed out;
        // wait for the job it is handing off to `handle.slot`.
        let mut slot = handle.slot.lock().unwrap_or_else(|err| err.into_inner());
        loop {
            if let Some(job) = slot.take() {
                current = job;
                break;
            }
            slot = handle.cv.wait(slot).unwrap_or_else(|err| err.into_inner());
        }
    }
}

fn global_pool() -> &'static Arc<GlobalPool> {
    static POOL: OnceLock<Arc<GlobalPool>> = OnceLock::new();
    POOL.get_or_init(|| GlobalPool::new(IDLE_TTL))
}

fn run_indices<T, R, F>(
    jobs: &Arc<[T]>,
    indices: Arc<[usize]>,
    workers: usize,
    worker: &Arc<F>,
    done: &mut [WorkerOutcome<R>],
) where
    T: Send + Sync + 'static,
    R: Send + 'static,
    F: Fn(&T) -> R + Send + Sync + 'static,
{
    if indices.is_empty() {
        return;
    }
    let parent_ctx = rebyte_core::job_context::capture();
    let threads = workers.max(1).min(indices.len());
    let cursor = Arc::new(AtomicUsize::new(0));
    let collected = Arc::new(Mutex::new(Vec::<(usize, WorkerOutcome<R>)>::with_capacity(
        indices.len(),
    )));
    let mut tasks: Vec<PoolTask> = Vec::with_capacity(threads);

    for _ in 0..threads {
        let jobs = Arc::clone(jobs);
        let indices = Arc::clone(&indices);
        let worker = Arc::clone(worker);
        let cursor = Arc::clone(&cursor);
        let collected = Arc::clone(&collected);
        let ctx = parent_ctx.clone();
        tasks.push(Box::new(move || {
            let local = rebyte_core::job_context::with_context(ctx, || {
                let mut local = Vec::new();
                loop {
                    if rebyte_core::job_context::is_stop_requested() {
                        break;
                    }
                    let pos = cursor.fetch_add(1, Ordering::Relaxed);
                    if pos >= indices.len() {
                        break;
                    }
                    let idx = indices[pos];
                    let outcome =
                        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            worker(&jobs[idx])
                        })) {
                            Ok(value) => WorkerOutcome::Ok(value),
                            Err(_) => WorkerOutcome::Panicked,
                        };
                    local.push((idx, outcome));
                }
                local
            });
            if !local.is_empty() {
                collected
                    .lock()
                    .unwrap_or_else(|err| err.into_inner())
                    .extend(local);
            }
        }));
    }

    global_pool().dispatch(tasks);

    let mut guard = collected.lock().unwrap_or_else(|err| err.into_inner());
    for (slot, outcome) in guard.drain(..) {
        done[slot] = outcome;
    }
}

/// Applies `worker` to each job on a persistent pool of up to `workers` plain OS threads,
/// retrying any panicking item once and distinguishing double panics from graceful-stop skips.
///
/// Uses plain OS threads rather than a Rayon `ThreadPool` so outer workers never execute stolen
/// sibling jobs on their own stack while holding global scheduler permits during inner emulation.
pub fn resilient_map<T, R, F>(jobs: Arc<[T]>, workers: usize, worker: F) -> Vec<WorkerOutcome<R>>
where
    T: Send + Sync + 'static,
    R: Send + 'static,
    F: Fn(&T) -> R + Send + Sync + 'static,
{
    if jobs.is_empty() {
        return Vec::new();
    }
    let worker = Arc::new(worker);
    let mut done: Vec<WorkerOutcome<R>> =
        (0..jobs.len()).map(|_| WorkerOutcome::Cancelled).collect();

    let all_indices: Arc<[usize]> = (0..jobs.len()).collect();
    run_indices(&jobs, all_indices, workers, &worker, &mut done);

    if rebyte_core::job_context::is_stop_requested() {
        return done;
    }

    let panicked: Vec<usize> = done
        .iter()
        .enumerate()
        .filter_map(|(index, outcome)| matches!(outcome, WorkerOutcome::Panicked).then_some(index))
        .collect();
    if panicked.is_empty() {
        return done;
    }

    let retry_indices: Arc<[usize]> = panicked.into();
    run_indices(&jobs, retry_indices, workers, &worker, &mut done);
    done
}
