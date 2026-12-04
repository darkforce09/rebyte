//! Unit tests for the fair slot scheduler, memory/PSI gate, and per-waiter baton cascade.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier, Mutex};
use std::time::{Duration, Instant};

use super::Scheduler;
use super::memory_gate::{
    MAX_COMPILE_SLOTS, MAX_EMU_SLOTS, MemoryGate, MemorySample, PressureLevel,
    emulation_thread_count, parse_meminfo_available_mb, parse_psi_memory,
};

#[test]
fn meminfo_and_psi_parsers_extract_expected_values() {
    let meminfo = "\
MemTotal:       32605340 kB
MemFree:         2629956 kB
MemAvailable:   19553388 kB
Buffers:          721396 kB
";
    assert_eq!(parse_meminfo_available_mb(meminfo), Some(19095));

    let psi = "\
some avg10=5.25 avg60=2.10 avg300=0.80 total=1723167
full avg10=1.50 avg60=0.40 avg300=0.10 total=1680228
";
    let (some10, full10) = parse_psi_memory(psi);
    assert!((some10 - 5.25).abs() < 1e-6);
    assert!((full10 - 1.50).abs() < 1e-6);
}

#[test]
fn memory_gate_enforces_phase0_soft_hard_and_hysteresis_resume() {
    let mut gate = MemoryGate::new();
    // Healthy baseline -> Normal
    let lvl = gate.update(MemorySample {
        mem_available_mb: 14000,
        psi_some10: 0.2,
        psi_full10: 0.0,
        sampled: true,
    });
    assert_eq!(lvl, PressureLevel::Normal);
    assert_eq!(gate.effective_slots(MAX_COMPILE_SLOTS), 12);
    assert_eq!(gate.effective_slots(MAX_EMU_SLOTS), 100);

    // Soft PSI trigger (`some >= 5.0`) -> SoftBackoff (halves slots)
    let lvl = gate.update(MemorySample {
        mem_available_mb: 8000,
        psi_some10: 5.5,
        psi_full10: 0.2,
        sampled: true,
    });
    assert_eq!(lvl, PressureLevel::SoftBackoff);
    assert_eq!(gate.effective_slots(MAX_COMPILE_SLOTS), 6);
    assert_eq!(gate.effective_slots(MAX_EMU_SLOTS), 50);

    // Hysteresis: PSI drops to 3.0 (still >= 2.0 resume threshold) -> stays SoftBackoff
    let lvl = gate.update(MemorySample {
        mem_available_mb: 8000,
        psi_some10: 3.0,
        psi_full10: 0.1,
        sampled: true,
    });
    assert_eq!(lvl, PressureLevel::SoftBackoff);

    // Hard trigger (`MemAvailable < 4096 MiB`) -> HardPause (0 new slots)
    let lvl = gate.update(MemorySample {
        mem_available_mb: 3900,
        psi_some10: 1.0,
        psi_full10: 0.0,
        sampled: true,
    });
    assert_eq!(lvl, PressureLevel::HardPause);
    assert_eq!(gate.effective_slots(MAX_COMPILE_SLOTS), 0);

    // Partial recovery (4300 MiB < 4608 MiB hysteresis) -> steps down to SoftBackoff, not Normal
    let lvl = gate.update(MemorySample {
        mem_available_mb: 4300,
        psi_some10: 0.5,
        psi_full10: 0.0,
        sampled: true,
    });
    assert_eq!(lvl, PressureLevel::SoftBackoff);

    // Full recovery (`>= 4608 MiB`, `some < 2.0`, `full < 0.5`) -> Normal
    let lvl = gate.update(MemorySample {
        mem_available_mb: 5000,
        psi_some10: 1.5,
        psi_full10: 0.2,
        sampled: true,
    });
    assert_eq!(lvl, PressureLevel::Normal);
    assert_eq!(gate.effective_slots(MAX_COMPILE_SLOTS), 12);
}

#[test]
fn scheduler_caps_mp_permits_and_rotates_worktrees_fairly() {
    let sched = Arc::new(Scheduler::new_without_memory_gate(
        6,
        4,
        emulation_thread_count(),
    ));

    // Requesting /MP12 caps cleanly to `max_compile_slots = 6` and tracks live compile entry.
    let batch = sched
        .acquire_compile("wt-a", 12, "batch_12", "src/a.cpp")
        .unwrap();
    assert_eq!(batch.slots(), 6);
    let (snap, compiles, _, _, _) = sched.snapshot(None);
    assert_eq!(snap.compile_used, 6);
    assert_eq!(snap.compile_max, 6);
    assert_eq!(compiles.len(), 1);
    assert_eq!(compiles[0].slots, 6);
    drop(batch);

    let (snap, compiles, _, _, _) = sched.snapshot(None);
    assert_eq!(snap.compile_used, 0);
    assert!(compiles.is_empty());

    // Fair round-robin check on emulator pool with 1 slot: hold 1 permit while wt-a queues two
    // and wt-b queues one; once released, wt-a gets first, then wt-b gets ahead of wt-a's second.
    let single = Arc::new(Scheduler::new_without_memory_gate(2, 1, 4));
    let order = Arc::new(Mutex::new(Vec::<&'static str>::new()));
    let hold = single.acquire_emu("main", 0x140000001, 100).unwrap();

    let s1 = Arc::clone(&single);
    let o1 = Arc::clone(&order);
    let t1 = std::thread::spawn(move || {
        let _g = s1.acquire_emu("wt-a", 0x140000010, 100).unwrap();
        o1.lock().unwrap().push("wt-a-1");
        std::thread::sleep(std::time::Duration::from_millis(20));
    });
    std::thread::sleep(std::time::Duration::from_millis(30));

    let s2 = Arc::clone(&single);
    let o2 = Arc::clone(&order);
    let t2 = std::thread::spawn(move || {
        let _g = s2.acquire_emu("wt-a", 0x140000011, 100).unwrap();
        o2.lock().unwrap().push("wt-a-2");
    });
    std::thread::sleep(std::time::Duration::from_millis(30));

    let s3 = Arc::clone(&single);
    let o3 = Arc::clone(&order);
    let t3 = std::thread::spawn(move || {
        let _g = s3.acquire_emu("wt-b", 0x140000020, 100).unwrap();
        o3.lock().unwrap().push("wt-b-1");
    });
    std::thread::sleep(std::time::Duration::from_millis(30));

    drop(hold);
    t1.join().unwrap();
    t2.join().unwrap();
    t3.join().unwrap();

    let seq = order.lock().unwrap().clone();
    assert_eq!(seq, vec!["wt-a-1", "wt-b-1", "wt-a-2"]);
}

#[test]
fn compile_semaphore_bounds_concurrency() {
    let sched = Arc::new(Scheduler::new_without_memory_gate(3, 2, 4));
    let current = Arc::new(AtomicUsize::new(0));
    let peak = Arc::new(AtomicUsize::new(0));
    let mut handles = Vec::new();
    for i in 0..12 {
        let sched = sched.clone();
        let current = current.clone();
        let peak = peak.clone();
        handles.push(std::thread::spawn(move || {
            let _permit = sched
                .acquire_compile("main", 1, &format!("u{i}"), "src/u.cpp")
                .unwrap();
            let now = current.fetch_add(1, Ordering::SeqCst) + 1;
            peak.fetch_max(now, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(25));
            current.fetch_sub(1, Ordering::SeqCst);
        }));
    }
    for handle in handles {
        handle.join().unwrap();
    }
    assert!(peak.load(Ordering::SeqCst) <= 3);
    assert_eq!(sched.snapshot(None).0.compile_used, 0);
}

#[test]
fn limiter_never_below_one_job() {
    assert_eq!(Scheduler::new(0, 0, 1).max_compile_slots(), 1);
}

#[test]
fn emu_limiter_bounds_concurrency_and_releases_permits() {
    let sched = Arc::new(Scheduler::new_without_memory_gate(4, 2, 4));
    let peak = Arc::new(AtomicUsize::new(0));
    let cur = Arc::new(AtomicUsize::new(0));
    std::thread::scope(|scope| {
        for i in 0..8u64 {
            let sched = sched.clone();
            let peak = peak.clone();
            let cur = cur.clone();
            scope.spawn(move || {
                let _permit = sched.acquire_emu("main", 0x1_4000_0000 + i, 100).unwrap();
                let now = cur.fetch_add(1, Ordering::SeqCst) + 1;
                peak.fetch_max(now, Ordering::SeqCst);
                std::thread::sleep(std::time::Duration::from_millis(15));
                cur.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
    assert!(peak.load(Ordering::SeqCst) <= 2);
    assert_eq!(sched.snapshot(None).0.emu_used, 0);
}

#[test]
fn emu_limiter_never_deadlocks_from_outer_rayon_pool() {
    use rayon::prelude::*;
    let sched = Arc::new(Scheduler::new_without_memory_gate(4, 2, 4));
    let outer = rayon::ThreadPoolBuilder::new()
        .num_threads(8)
        .build()
        .expect("outer rayon pool");
    let items: Vec<usize> = (0..24).collect();
    let sum: usize = outer.install(|| {
        items
            .par_iter()
            .map(|&n| {
                let _permit = sched
                    .acquire_emu("main", 0x1_4000_1000 + n as u64, 100)
                    .unwrap();
                sched.run_on_emulation_threads(|| {
                    [1usize, 2, 3, 4]
                        .par_iter()
                        .map(|&x| {
                            std::thread::sleep(std::time::Duration::from_millis(5));
                            n + x
                        })
                        .sum::<usize>()
                })
            })
            .sum()
    });
    assert_eq!(sum, (0..24usize).map(|n| 4 * n + 10).sum::<usize>());
    assert_eq!(sched.snapshot(None).0.emu_used, 0);
}

#[test]
fn mp_release_cascades_immediately_to_all_eligible_waiters() {
    let sched = Arc::new(Scheduler::new_without_memory_gate(4, 2, 4));
    let mp_hold = sched
        .acquire_compile("main", 4, "batch_4", "src/batch.cpp")
        .expect("acquire initial /MP4 permit");
    assert_eq!(mp_hold.slots(), 4);

    let barrier = Arc::new(Barrier::new(4));
    let mut handles = Vec::with_capacity(4);
    for i in 0..4 {
        let sched = Arc::clone(&sched);
        let barrier = Arc::clone(&barrier);
        handles.push(std::thread::spawn(move || {
            let _permit = sched
                .acquire_compile("main", 1, &format!("unit_{i}"), "src/unit.cpp")
                .expect("acquire cascaded compile permit");
            // Hold all 4 permits simultaneously so every waiter must be woken by cascade rather
            // than waiting for another permit to drop or for the 200ms poll timeout.
            barrier.wait();
        }));
    }

    let wait_start = Instant::now();
    while sched.compile_waiter_count() < 4 {
        assert!(
            wait_start.elapsed() < Duration::from_secs(2),
            "timed out waiting for 4 compile waiters to enqueue"
        );
        std::thread::sleep(Duration::from_millis(2));
    }

    let release_time = Instant::now();
    drop(mp_hold);
    for handle in handles {
        handle.join().expect("waiter thread finished");
    }
    let elapsed = release_time.elapsed();
    assert!(
        elapsed < Duration::from_millis(150),
        "expected immediate baton cascade across 4 waiters (< 150ms), took {elapsed:?}"
    );
    assert_eq!(sched.snapshot(None).0.compile_used, 0);
}

#[test]
fn unicorn_fallback_guard_bounds_concurrency_independently_of_fast_emu_slots() {
    use super::memory_gate::MAX_UNICORN_SLOTS;

    let sched = Arc::new(Scheduler::new_without_memory_gate(4, 100, 8));
    let cur = Arc::new(AtomicUsize::new(0));
    let peak = Arc::new(AtomicUsize::new(0));
    std::thread::scope(|scope| {
        for _ in 0..(MAX_UNICORN_SLOTS * 3) {
            let sched = Arc::clone(&sched);
            let cur = Arc::clone(&cur);
            let peak = Arc::clone(&peak);
            scope.spawn(move || {
                let _guard = sched
                    .acquire_unicorn_fallback("main")
                    .expect("acquire unicorn fallback permit");
                let now = cur.fetch_add(1, Ordering::SeqCst) + 1;
                peak.fetch_max(now, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(10));
                cur.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
    assert!(peak.load(Ordering::SeqCst) <= MAX_UNICORN_SLOTS);
    assert!(peak.load(Ordering::SeqCst) >= 2);
}

#[test]
fn model_call_slots_cap_one_quota_group_across_threads() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let group = "test-model-slots-capped";
    let peak = Arc::new(AtomicUsize::new(0));
    let threads: Vec<_> = (0..4)
        .map(|_| {
            let peak = Arc::clone(&peak);
            std::thread::spawn(move || {
                let _slot = super::acquire_model_call(group, Some(2), || false).unwrap();
                peak.fetch_max(super::model_calls_in_flight(group), Ordering::SeqCst);
                std::thread::sleep(std::time::Duration::from_millis(40));
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
    assert_eq!(peak.load(Ordering::SeqCst), 2);
    assert_eq!(super::model_calls_in_flight(group), 0);
}

#[test]
fn model_call_slots_give_up_on_stop_and_never_wait_unbounded() {
    let group = "test-model-slots-stop";
    let held = super::acquire_model_call(group, Some(1), || false).unwrap();
    assert!(super::acquire_model_call(group, Some(1), || true).is_none());
    let unbounded = super::acquire_model_call(group, None, || true);
    assert!(unbounded.is_some());
    assert_eq!(super::model_calls_in_flight(group), 2);
    drop(held);
    drop(unbounded);
    assert_eq!(super::model_calls_in_flight(group), 0);
}
