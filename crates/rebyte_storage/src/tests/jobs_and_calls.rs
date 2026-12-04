//! Tests for `jobs`, `calls`, worktree preservation, schema migrations, and idle-timeout meta.

use super::fixtures::sample_unit;
use crate::core::schema::{self, SchemaTargets};
use crate::*;

#[test]
fn history_preserved_across_worktree_removal_and_schema_bumps() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("rebyte.db");
    let mut db = Database::open_rw(&db_path).unwrap();

    // Populate wt-a and wt-b.
    for wt in ["wt-a", "wt-b"] {
        db.worktrees()
            .upsert(&WorktreeRecord {
                worktree: wt.to_string(),
                checkout_path: format!("/repo/.worktrees/{wt}"),
                branch: wt.to_string(),
                git_head: "deadbeef".to_string(),
                registered_at: 1,
                last_seen_at: 2,
            })
            .unwrap();
        db.units().upsert_doc(wt, &sample_unit(), true, 10).unwrap();
        db.claims()
            .replace(
                wt,
                &[ClaimRecord {
                    owner: "Sam".to_string(),
                    area: "ai-brain".to_string(),
                    min_bytes: 0,
                    max_bytes: 50,
                    status: "active".to_string(),
                    note: "test".to_string(),
                }],
            )
            .unwrap();
    }

    let job_a = db
        .jobs()
        .insert(&NewJob {
            worktree: "wt-a".to_string(),
            checkout_path: "/repo/.worktrees/wt-a".to_string(),
            kind: "run".to_string(),
            state: JobState::Running,
            params_json: "{}".to_string(),
            created_at: 50,
            app_pid: Some(4242),
        })
        .unwrap();
    db.calls()
        .insert(&CallRecord {
            logged_at: 60,
            worktree: "wt-a".to_string(),
            job_id: Some(job_a),
            class: "SuppressCache".to_string(),
            address: Some(0x1413ac8e0),
            address_text: "0x1413ac8e0".to_string(),
            bytes: Some(236),
            level: "L1".to_string(),
            try_no: Some(1),
            model: "gemini-2.5-pro".to_string(),
            cost_usd: Some(0.05),
            outcome: "equivalent".to_string(),
            ..CallRecord::default()
        })
        .unwrap();
    db.undname()
        .upsert("?foo@@YAXXZ", "void foo(void)")
        .unwrap();

    // 1. Crash reconciliation transitions running job from dead PID -> paused.
    let reconciled = db.jobs().reconcile_crashed(9999).unwrap();
    assert_eq!(reconciled, vec![job_a]);
    let job_after = db.jobs().get(job_a).unwrap().unwrap();
    assert_eq!(job_after.state, JobState::Paused);
    assert_eq!(job_after.error_text, "interrupted by app crash (pid 4242)");

    // 2. Removing worktree `wt-a` deletes its branch-scoped tables ONLY, keeping `wt-b`, `jobs`, `calls`.
    db.worktrees().remove("wt-a").unwrap();
    assert!(db.units().list("wt-a", None).unwrap().is_empty());
    assert!(
        db.units()
            .find_function("wt-a", 0x1413ac8e0)
            .unwrap()
            .is_none()
    );
    assert!(db.claims().list("wt-a").unwrap().is_empty());
    assert_eq!(db.units().list("wt-b", None).unwrap().len(), 1);
    assert_eq!(db.jobs().list(Some("wt-a"), None).unwrap().len(), 1);
    assert_eq!(db.calls().list(Some("wt-a"), None, None).unwrap().len(), 1);

    // 3. Bumping `rebuildable_schema_version` drops & recreates rebuildable tables while keeping `jobs` and `calls`.
    let base_hist = schema::HISTORY_SCHEMA_VERSION;
    let next_hist = base_hist + 1;
    let next_reb = schema::REBUILDABLE_SCHEMA_VERSION + 1;
    schema::ensure_schema_with(
        &mut db.conn,
        Some(&db_path),
        SchemaTargets {
            history: base_hist,
            rebuildable: next_reb,
        },
        |_tx, _, _| Ok(()),
    )
    .unwrap();
    assert_eq!(db.meta().rebuildable_schema_version().unwrap(), next_reb);
    assert!(db.units().list("wt-b", None).unwrap().is_empty());
    assert!(db.undname().get("?foo@@YAXXZ").unwrap().is_none());
    assert_eq!(db.jobs().list(None, None).unwrap().len(), 1);
    assert_eq!(db.calls().count().unwrap(), 1);

    // 4. Bumping `history_schema_version` creates `.pre-v<N>.bak` and preserves all `jobs` and `calls`.
    schema::ensure_schema_with(
        &mut db.conn,
        Some(&db_path),
        SchemaTargets {
            history: next_hist,
            rebuildable: next_reb,
        },
        |tx, from, to| {
            assert_eq!((from, to), (base_hist, next_hist));
            tx.execute(
                "INSERT INTO meta (key, value) VALUES ('migrated_v2', 'yes')",
                [],
            )?;
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(db.meta().history_schema_version().unwrap(), next_hist);
    assert_eq!(
        db.meta().get("migrated_v2").unwrap().as_deref(),
        Some("yes")
    );
    assert!(
        dir.path()
            .join(format!("telemetry.db.pre-v{next_hist}.bak"))
            .is_file()
    );
    assert_eq!(db.jobs().list(None, None).unwrap().len(), 1);
    assert_eq!(db.calls().count().unwrap(), 1);

    // 5. Opening with an older supported history version fails closed with SchemaMismatch.
    let err = schema::ensure_schema_with(
        &mut db.conn,
        Some(&db_path),
        SchemaTargets {
            history: base_hist,
            rebuildable: next_reb,
        },
        |_tx, _, _| Ok(()),
    )
    .unwrap_err();
    assert!(matches!(err, Error::SchemaMismatch { .. }));
}

#[test]
fn idle_timeout_meta_active_jobs_resume_and_dirty_worktrees() {
    let db = Database::open_in_memory().unwrap();
    assert_eq!(
        db.meta().app_idle_timeout_secs().unwrap(),
        DEFAULT_APP_IDLE_TIMEOUT_SECS
    );
    db.meta().set_app_idle_timeout_secs(0).unwrap();
    assert_eq!(db.meta().app_idle_timeout_secs().unwrap(), 0);
    db.meta().set_app_idle_timeout_secs(120).unwrap();
    assert_eq!(db.meta().app_idle_timeout_secs().unwrap(), 120);

    let j1 = db
        .jobs()
        .insert(&NewJob {
            worktree: "main".to_string(),
            checkout_path: "/repo".to_string(),
            kind: "verify".to_string(),
            state: JobState::Running,
            params_json: "{}".to_string(),
            created_at: 10,
            app_pid: Some(42),
        })
        .unwrap();
    let j2 = db
        .jobs()
        .insert(&NewJob {
            worktree: "wave".to_string(),
            checkout_path: "/repo/.worktrees/wave".to_string(),
            kind: "run".to_string(),
            state: JobState::Done,
            params_json: "{}".to_string(),
            created_at: 11,
            app_pid: Some(42),
        })
        .unwrap();
    let j3 = db
        .jobs()
        .insert(&NewJob {
            worktree: "wave".to_string(),
            checkout_path: "/repo/.worktrees/wave".to_string(),
            kind: "run".to_string(),
            state: JobState::Running,
            params_json: "{}".to_string(),
            created_at: 12,
            app_pid: None,
        })
        .unwrap();
    assert_eq!(db.jobs().list_active().unwrap().len(), 2);
    assert_eq!(
        db.jobs()
            .list(Some("wave"), Some(JobState::Done))
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        db.jobs().list(None, Some(JobState::Running)).unwrap().len(),
        2
    );

    assert_eq!(db.jobs().reconcile_crashed(99).unwrap(), vec![j1, j3]);
    let crashed = db.jobs().get(j1).unwrap().unwrap();
    assert_eq!(crashed.state, JobState::Paused);
    assert!(crashed.error_text.contains("pid 42"));
    let crashed_unknown = db.jobs().get(j3).unwrap().unwrap();
    assert_eq!(crashed_unknown.state, JobState::Paused);
    assert_eq!(
        crashed_unknown.error_text,
        "interrupted by app crash (pid unknown)"
    );

    assert!(db.jobs().reset_for_resume(j1).unwrap());
    assert!(!db.jobs().reset_for_resume(j2).unwrap());
    let resumed = db.jobs().get(j1).unwrap().unwrap();
    assert_eq!(resumed.state, JobState::Queued);
    assert!(resumed.error_text.is_empty());

    db.units()
        .upsert_doc("main", &sample_unit(), false, 1)
        .unwrap();
    db.units()
        .upsert_doc("wave", &sample_unit(), true, 1)
        .unwrap();
    assert_eq!(
        db.units().list_worktrees_with_dirty().unwrap(),
        vec!["wave".to_string()]
    );
}

#[test]
fn call_stage_parse_stored_display_and_order() {
    assert_eq!(CallStage::parse("H"), CallStage::Header);
    assert_eq!(CallStage::parse("L1"), CallStage::ModelStep(1));
    assert_eq!(CallStage::parse("L2"), CallStage::ModelStep(2));
    assert_eq!(CallStage::parse("L2h"), CallStage::ModelStep(3));
    assert_eq!(CallStage::parse("L2p"), CallStage::ModelStep(4));
    assert_eq!(CallStage::parse("L2x"), CallStage::ModelStep(5));
    assert_eq!(CallStage::parse("L2s5"), CallStage::ModelStep(5));
    assert_eq!(CallStage::parse("L2f"), CallStage::ModelStep(6));
    assert_eq!(CallStage::parse("L2s6"), CallStage::ModelStep(6));
    assert_eq!(CallStage::parse("L2s7"), CallStage::ModelStep(7));
    assert_eq!(CallStage::parse("L3"), CallStage::Agent);
    assert_eq!(
        CallStage::parse("custom"),
        CallStage::Other("custom".to_string())
    );
    assert_eq!(
        CallStage::parse("L2s0"),
        CallStage::Other("L2s0".to_string())
    );

    assert_eq!(CallStage::Header.as_stored(), "H");
    assert_eq!(CallStage::ModelStep(1).as_stored(), "L1");
    assert_eq!(CallStage::ModelStep(2).as_stored(), "L2");
    assert_eq!(CallStage::ModelStep(3).as_stored(), "L2h");
    assert_eq!(CallStage::ModelStep(4).as_stored(), "L2p");
    assert_eq!(CallStage::ModelStep(5).as_stored(), "L2x");
    assert_eq!(CallStage::ModelStep(6).as_stored(), "L2f");
    assert_eq!(CallStage::ModelStep(7).as_stored(), "L2s7");
    assert_eq!(CallStage::Agent.as_stored(), "L3");
    assert_eq!(CallStage::Other("foo".to_string()).as_stored(), "foo");
    assert_eq!(CallStage::Header.display_name(), "header writing");
    assert_eq!(CallStage::ModelStep(1).display_name(), "model step 1");
    assert_eq!(CallStage::ModelStep(3).display_name(), "model step 3");
    assert_eq!(CallStage::Agent.display_name(), "agent session");
    assert_eq!(CallStage::Other("foo".to_string()).display_name(), "foo");
    assert_eq!(CallStage::custom_step_stored(1), "L1");
    assert_eq!(CallStage::custom_step_stored(4), "L2p");
    assert_eq!(CallStage::custom_step_stored(5), "L2s5");

    let mut stages = vec![
        CallStage::parse("zzz"),
        CallStage::parse("L3"),
        CallStage::parse("L2s7"),
        CallStage::parse("L2f"),
        CallStage::parse("L2x"),
        CallStage::parse("L2p"),
        CallStage::parse("L2h"),
        CallStage::parse("L2"),
        CallStage::parse("L1"),
        CallStage::parse("H"),
        CallStage::parse("aaa"),
    ];
    stages.sort();
    let ordered: Vec<String> = stages.iter().map(|s| s.as_stored().into_owned()).collect();
    assert_eq!(
        ordered,
        vec![
            "H", "L1", "L2", "L2h", "L2p", "L2x", "L2f", "L2s7", "L3", "aaa", "zzz"
        ]
    );
}
