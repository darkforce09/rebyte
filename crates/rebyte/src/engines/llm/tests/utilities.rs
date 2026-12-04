//! Unit tests for shared LLM engine utilities: text formatting, stop rules, call logging, and work files.

use super::super::call_log::{CallRecord, insert_call_row, log_call, py_round_int};
use super::super::catalog::ModelRef;
use super::super::providers::{CallErrorKind, ModelReply, Usage};
use super::super::stop_rules::{
    call_failed_reply, call_succeeded, clear_failures, failure_count, spent_output_tokens,
};
use super::super::work_files::fresh_trial;
use rebyte_core::number_text::{commas, float_repr, head, tail};

#[test]
fn a_try_starts_from_an_empty_folder() {
    let dir = tempfile::tempdir().unwrap();
    let left = dir.path().join("try05").join("include").join("car");
    std::fs::create_dir_all(&left).unwrap();
    std::fs::write(left.join("Car.h"), "struct Left {};\n").unwrap();
    std::fs::write(dir.path().join("try05").join("Car.cpp"), "int left;\n").unwrap();
    let trial = fresh_trial(dir.path(), 5, "car").unwrap();
    assert_eq!(trial, dir.path().join("try05"));
    assert!(trial.join("include").join("car").is_dir());
    assert!(!trial.join("include").join("car").join("Car.h").exists());
    assert!(!trial.join("Car.cpp").exists());
    let first = fresh_trial(dir.path(), 6, "car").unwrap();
    assert!(first.join("include").join("car").is_dir());
}

#[test]
fn a_recorded_call_stores_its_texts_once_in_trace_db() {
    use super::super::call_log::CallTexts;
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("rebyte.db");
    for prompt in ["page", "retry"] {
        let record = CallRecord {
            class: "Thing".to_string(),
            outcome: "differs".to_string(),
            texts: CallTexts {
                system: Some("system".to_string()),
                prompt: Some(prompt.to_string()),
                feedback: Some(String::new()),
                ..CallTexts::default()
            },
            ..CallRecord::default()
        };
        insert_call_row(&db_path, "main", &record).unwrap();
    }
    let db = rebyte_storage::Database::open_ro(&db_path).unwrap();
    assert!(
        db.attach_trace_ro(&rebyte_core::workspace::trace_db_path_beside(&db_path))
            .unwrap()
    );
    let counts = db.traces().counts().unwrap();
    assert_eq!((counts.links, counts.blobs), (4, 3));
    let last = db.calls().max_id().unwrap();
    assert_eq!(
        db.traces()
            .text(last, rebyte_storage::TraceKind::Prompt)
            .unwrap(),
        Some(b"retry".to_vec())
    );
}

#[test]
fn call_records_carry_the_exact_column_schema() {
    let record = CallRecord {
        class: "Thing".to_string(),
        address: Some(0x140001000),
        outcome: "identical".to_string(),
        ..CallRecord::default()
    };
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("rebyte.db");
    insert_call_row(&db_path, "main", &record).unwrap();
    let rows = rebyte_storage::Database::open_ro(&db_path)
        .unwrap()
        .calls()
        .list(Some("main"), Some(0x140001000), Some(10))
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].class, "Thing");
    assert_eq!(rows[0].outcome, "identical");
    let reply = ModelReply {
        usage: Usage {
            input: 1,
            output: 2,
            cache_read: 3,
            cache_write: 4,
        },
        cost: "0.000001".to_string(),
        seconds: 1.25,
        ..ModelReply::default()
    };
    let log = log_call("Thing", 0x140001000, 40, "L1", 2, "sonnet", &reply);
    assert_eq!(log.address, Some(0x140001000));
    assert_eq!(log.attempt, Some(2));
    assert_eq!(log.output_tokens, Some(2));
    assert_eq!(log.model_seconds, Some(1.25));
}

#[test]
fn concurrent_call_inserts_never_drop_rows() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("rebyte.db");
    // Pre-initialize schema once before concurrent writers race.
    let _ = rebyte_storage::Database::open_rw(&db_path).unwrap();
    let db_path = &db_path;
    std::thread::scope(|scope| {
        for worker in 0..8 {
            scope.spawn(move || {
                for i in 0..25 {
                    let record = CallRecord {
                        class: format!("C{worker}"),
                        address: Some(0x140000000u64 + i),
                        outcome: "differs".to_string(),
                        ..CallRecord::default()
                    };
                    insert_call_row(db_path, "main", &record).unwrap();
                }
            });
        }
    });
    let db = rebyte_storage::Database::open_ro(db_path).unwrap();
    assert_eq!(db.calls().count().unwrap(), 8 * 25);
}

#[test]
fn float_and_round_helpers_match_python() {
    assert_eq!(float_repr(1.0), "1.0");
    assert_eq!(float_repr(0.0), "0.0");
    assert_eq!(float_repr(12.25), "12.25");
    assert_eq!(float_repr(1e16), "1e+16");
    assert_eq!(py_round_int(2.5), 2);
    assert_eq!(py_round_int(3.5), 4);
    assert_eq!(py_round_int(6.3), 6);
    assert_eq!(commas(1234567), "1,234,567");
    assert_eq!(head("abcdef", 4), "abcd");
    assert_eq!(tail("abcdef", 4), "cdef");
}

#[test]
fn spent_output_tokens_sums_calls_after_baseline_id() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("rebyte.db");
    assert_eq!(spent_output_tokens(&db_path, 0).unwrap(), 0);

    insert_call_row(
        &db_path,
        "main",
        &CallRecord {
            class: "A".to_string(),
            address: Some(0x140000001),
            output_tokens: Some(120),
            ..CallRecord::default()
        },
    )
    .unwrap();
    let baseline = rebyte_storage::Database::open_ro(&db_path)
        .unwrap()
        .calls()
        .max_id()
        .unwrap() as u64;
    assert_eq!(spent_output_tokens(&db_path, baseline).unwrap(), 0);
    assert_eq!(spent_output_tokens(&db_path, 0).unwrap(), 120);

    insert_call_row(
        &db_path,
        "main",
        &CallRecord {
            class: "A".to_string(),
            address: Some(0x140000002),
            output_tokens: Some(300),
            ..CallRecord::default()
        },
    )
    .unwrap();
    insert_call_row(
        &db_path,
        "main",
        &CallRecord {
            class: "A".to_string(),
            address: Some(0x140000003),
            output_tokens: Some(100),
            ..CallRecord::default()
        },
    )
    .unwrap();
    assert_eq!(spent_output_tokens(&db_path, baseline).unwrap(), 400);
    assert_eq!(spent_output_tokens(&db_path, 0).unwrap(), 520);
}

#[test]
fn failure_counter_is_shared_per_quota_group_and_skips_truncation_and_stops() {
    let model = ModelRef::parse("muse-api/spark-1.3").unwrap();
    let group = model.quota_group();
    clear_failures(Some(&group));
    let truncated = ModelReply {
        result: "output token limit reached".to_string(),
        is_error: true,
        error_kind: CallErrorKind::MaxOutputTokens,
        ..ModelReply::default()
    };
    for _ in 0..3 {
        call_failed_reply(&model, &truncated).unwrap();
    }
    assert_eq!(failure_count(&group), 0);
    let cooperative_stop = ModelReply {
        result: "stopped before model call".to_string(),
        is_error: true,
        error_kind: CallErrorKind::Transient,
        ..ModelReply::default()
    };
    call_failed_reply(&model, &cooperative_stop).unwrap();
    assert_eq!(failure_count(&group), 0);

    let failed = ModelReply {
        result: "server error".to_string(),
        is_error: true,
        error_kind: CallErrorKind::Transient,
        ..ModelReply::default()
    };
    call_failed_reply(&model, &failed).unwrap();
    assert_eq!(failure_count(&group), 1);
    call_succeeded(&model);
    assert_eq!(failure_count(&group), 0);
    let threshold = crate::engines::llm::catalog::resolve(&model).outage_after_failures;
    for _ in 0..threshold {
        call_failed_reply(&model, &failed).unwrap();
    }
    assert!(crate::runtime::quota_outage::pool_outage_reason(&group).is_some());
    crate::runtime::quota_outage::clear_caller_pool_outage(Some(&group));
    clear_failures(Some(&group));
}
