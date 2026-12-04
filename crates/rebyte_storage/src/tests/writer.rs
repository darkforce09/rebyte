//! Tests for the dedicated single-writer thread handle (`WriterHandle`).

use std::thread;

use crate::*;

const TEST_IMAGE_BASE: u64 = 0x1_4000_0000;

#[test]
fn writer_handle_serializes_concurrent_writes_and_checkpoints_on_shutdown() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("rebyte.db");
    let writer = WriterHandle::spawn(db_path.clone(), None, None).unwrap();

    let mut threads = Vec::new();
    for idx in 0..8u64 {
        let handle = writer.clone();
        threads.push(thread::spawn(move || {
            handle
                .write_tx(move |db| {
                    db.skipped_addrs()
                        .upsert(TEST_IMAGE_BASE + 0x1000 + idx * 0x10, "import thunk")
                })
                .unwrap();
        }));
    }
    for t in threads {
        t.join().unwrap();
    }

    // Concurrent read-only reader sees all committed rows while writer is live.
    let ro = Database::open_ro(&db_path).unwrap();
    assert_eq!(ro.skipped_addrs().list().unwrap().len(), 8);
    drop(ro);

    writer.shutdown().unwrap();

    // Reopening confirms durability after WAL checkpoint.
    let reopened = Database::open_ro(&db_path).unwrap();
    assert_eq!(reopened.skipped_addrs().list().unwrap().len(), 8);
}

#[test]
fn writer_handle_recovers_cleanly_after_panicking_task_and_rolls_back_tx() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("rebyte.db");
    let writer = WriterHandle::spawn(db_path.clone(), None, None).unwrap();

    let panic_res: Result<()> = writer.write_tx(|db| {
        db.skipped_addrs()
            .upsert(TEST_IMAGE_BASE + 0x9990, "must roll back")?;
        panic!("simulated db-writer task panic");
    });
    match panic_res {
        Err(Error::InvalidArgument(msg)) => {
            assert!(msg.contains("simulated db-writer task panic"), "{msg}");
        }
        other => panic!("expected InvalidArgument panic error, got {other:?}"),
    }

    // Writer thread stays alive, the panicking tx rolled back, and subsequent writes succeed.
    writer
        .write_tx(|db| {
            db.skipped_addrs()
                .upsert(TEST_IMAGE_BASE + 0x2000, "committed after panic")
        })
        .unwrap();

    let ro = Database::open_ro(&db_path).unwrap();
    let rows = ro.skipped_addrs().list().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].address, TEST_IMAGE_BASE + 0x2000);
    drop(ro);

    // Calling shutdown multiple times is idempotent.
    writer.shutdown().unwrap();
    writer.shutdown().unwrap();
}
