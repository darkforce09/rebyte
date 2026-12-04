//! Operation log: order independence, identical rejections, signatures, replay and data states.

use crate::{Database, Error, Op, OpBody, PeerKey, PlantedBug, Role, VersionVector};

fn key(byte: u8) -> PeerKey {
    PeerKey::from_seed([byte; 32])
}

/// Everything the log derives, in a comparable form.
fn dump(db: &Database) -> String {
    let log = db.oplog();
    format!(
        "{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}",
        log.peers().unwrap(),
        log.claims().unwrap(),
        log.waivers().unwrap(),
        log.classes().unwrap(),
        log.functions().unwrap(),
        log.verdicts().unwrap(),
        log.pins().unwrap(),
        log.planted_bugs().unwrap(),
        log.config("target.image_base").unwrap(),
        log.rejected().unwrap(),
    )
}

fn claim(owner: &str, area: &str, min: u64, max: u64) -> OpBody {
    OpBody::ClaimAdd {
        owner: owner.to_string(),
        area: area.to_string(),
        min_bytes: min,
        max_bytes: max,
        status: "active".to_string(),
        note: String::new(),
    }
}

fn unit_create() -> OpBody {
    OpBody::UnitCreate {
        area: "ai".to_string(),
        stem: "Brain".to_string(),
        class: "Brain".to_string(),
    }
}

fn unit_state(address: u64, state: &str, hash: [u8; 32]) -> OpBody {
    OpBody::UnitState {
        address,
        area: "ai".to_string(),
        stem: "Brain".to_string(),
        bytes: 40,
        state: state.to_string(),
        source: "src/ai/Brain.cpp".to_string(),
        symbol: String::new(),
        flags: String::new(),
        source_hash: hash,
    }
}

/// Owner `sam` (key 1) and member `david` (key 2) on one database.
fn project() -> (Database, PeerKey, PeerKey) {
    let db = Database::open_in_memory().unwrap();
    let sam = key(1);
    let david = key(2);
    let log = db.oplog();
    log.append(&sam, 1_000, OpBody::PeerGenesis { name: "Sam".into() })
        .unwrap();
    log.append(
        &sam,
        1_001,
        OpBody::PeerAdd {
            peer: david.id(),
            name: "David".into(),
            role: Role::Member,
        },
    )
    .unwrap();
    (db, sam, david)
}

/// Copies every operation of `from` into a fresh database, in the given author order.
fn replicate(from: &Database, author_order: &[&PeerKey]) -> Database {
    let ops = from.oplog().ops_after(&VersionVector::new()).unwrap();
    let to = Database::open_in_memory().unwrap();
    for author in author_order {
        let mine: Vec<Op> = ops
            .iter()
            .filter(|op| op.author == author.id())
            .cloned()
            .collect();
        to.oplog().insert_remote(&mine).unwrap();
    }
    to
}

#[test]
fn arrival_order_does_not_change_state() {
    let (db, sam, david) = project();
    let log = db.oplog();
    log.append(&sam, 2_000, claim("Sam", "ai", 0, 50)).unwrap();
    log.append(&david, 2_001, claim("David", "render", 0, 50))
        .unwrap();
    log.append(&david, 2_001, unit_create()).unwrap();
    log.append(&david, 2_002, unit_state(0x1400, "open", [7; 32]))
        .unwrap();
    log.append(&sam, 2_003, unit_state(0x1400, "identical", [7; 32]))
        .unwrap();
    log.append(
        &sam,
        2_004,
        OpBody::PinSet {
            name: "arma3_x64.exe".into(),
            digest: "f779".into(),
        },
    )
    .unwrap();

    let sam_first = replicate(&db, &[&sam, &david]);
    let david_first = replicate(&db, &[&david, &sam]);
    assert_eq!(dump(&db), dump(&sam_first));
    assert_eq!(dump(&db), dump(&david_first));
    assert_eq!(
        db.oplog().state_id().unwrap(),
        david_first.oplog().state_id().unwrap()
    );
}

#[test]
fn offline_overlapping_claims_are_rejected_the_same_way_everywhere() {
    let (base, sam, david) = project();
    let sams_machine = replicate(&base, &[&sam]);
    let davids_machine = replicate(&base, &[&sam]);

    // Both claim the same band while offline; David's clock is earlier.
    davids_machine
        .oplog()
        .append(&david, 5_000, claim("David", "ai", 25, 50))
        .unwrap();
    sams_machine
        .oplog()
        .append(&sam, 6_000, claim("Sam", "ai", 0, 40))
        .unwrap();

    let to_sam = davids_machine
        .oplog()
        .ops_after(&sams_machine.oplog().version_vector().unwrap())
        .unwrap();
    let to_david = sams_machine
        .oplog()
        .ops_after(&davids_machine.oplog().version_vector().unwrap())
        .unwrap();
    let summary = sams_machine.oplog().insert_remote(&to_sam).unwrap();
    assert!(summary.rebuilt, "David's earlier claim sorts before Sam's");
    davids_machine.oplog().insert_remote(&to_david).unwrap();

    assert_eq!(dump(&sams_machine), dump(&davids_machine));
    let rejected = sams_machine.oplog().rejected().unwrap();
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0].author, sam.id());
    assert!(
        rejected[0].reason.contains("David"),
        "{}",
        rejected[0].reason
    );
    assert_eq!(sams_machine.oplog().claims().unwrap()[0].owner, "David");
}

#[test]
fn local_operation_that_breaks_a_rule_is_not_stored() {
    let (db, sam, david) = project();
    db.oplog()
        .append(&sam, 2_000, claim("Sam", "ai", 0, 25))
        .unwrap();
    let before = db.oplog().version_vector().unwrap();
    let err = db
        .oplog()
        .append(&david, 2_001, claim("David", "ai", 10, 20))
        .unwrap_err();
    assert!(matches!(err, Error::OpLog(_)), "{err}");
    let err = db
        .oplog()
        .append(&david, 2_001, claim("Sam", "render", 0, 25))
        .unwrap_err();
    assert!(err.to_string().contains("owner"), "{err}");
    let err = db
        .oplog()
        .append(
            &david,
            2_002,
            OpBody::ConfigSet {
                key: "target.image_base".into(),
                value: vec![1],
            },
        )
        .unwrap_err();
    assert!(err.to_string().contains("owner"), "{err}");
    assert_eq!(db.oplog().version_vector().unwrap(), before);
}

#[test]
fn forged_and_unknown_operations() {
    let (db, sam, _) = project();
    let mut forged = Op::sign(&sam, 3, crate::Hlc(9 << 16), claim("Sam", "ai", 0, 10)).unwrap();
    forged.body = claim("Sam", "ai", 0, 99);
    let err = db.oplog().insert_remote(&[forged]).unwrap_err();
    assert!(err.to_string().contains("bad signature"), "{err}");

    let stranger = key(9);
    let op = Op::sign(&stranger, 1, crate::Hlc(9 << 16), claim("Eve", "ai", 0, 10)).unwrap();
    db.oplog().insert_remote(&[op]).unwrap();
    assert!(db.oplog().claims().unwrap().is_empty());
    let rejected = db.oplog().rejected().unwrap();
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0].reason, "author is not a member");

    let gap = Op::sign(&sam, 5, crate::Hlc(10 << 16), claim("Sam", "ai", 0, 10)).unwrap();
    let err = db.oplog().insert_remote(&[gap]).unwrap_err();
    assert!(err.to_string().contains("arrived before seq 3"), "{err}");
}

#[test]
fn verdict_belongs_to_its_source_hash() {
    let (db, sam, _) = project();
    let log = db.oplog();
    let err = log
        .append(&sam, 1_999, unit_state(0x1400, "identical", [7; 32]))
        .unwrap_err();
    assert!(err.to_string().contains("class"), "{err}");
    log.append(&sam, 2_000, unit_create()).unwrap();
    log.append(&sam, 2_001, unit_state(0x1400, "identical", [7; 32]))
        .unwrap();
    assert_eq!(
        log.verdict(0x1400, &[7; 32]).unwrap().unwrap().state,
        "identical"
    );
    assert_eq!(log.verdict(0x1400, &[8; 32]).unwrap(), None);
    assert_eq!(log.functions().unwrap()[0].bytes, 40);
}

#[test]
fn replay_rebuilds_identical_state() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rebyte.db");
    let sam = key(1);
    let before = {
        let db = Database::open_rw(&path).unwrap();
        let log = db.oplog();
        log.append(&sam, 1_000, OpBody::PeerGenesis { name: "Sam".into() })
            .unwrap();
        log.append(&sam, 1_001, claim("Sam", "ai", 0, 50)).unwrap();
        log.append(
            &sam,
            1_002,
            OpBody::BugAdd(PlantedBug {
                class: "Brain".into(),
                address: 0x1400,
                old: "x >= y".into(),
                new: "x > y".into(),
            }),
        )
        .unwrap();
        log.append(
            &sam,
            1_003,
            OpBody::WaiverSign {
                address: 0x1400,
                unit: "ai/Brain".into(),
                instructions: vec![0x1410],
                reason: "unreachable branch".into(),
            },
        )
        .unwrap();
        db.oplog().rebuild().unwrap();
        dump(&db)
    };
    // A changed state version drops the state tables and replays them on open.
    {
        let db = Database::open_rw(&path).unwrap();
        db.meta().set("oplog_state_version", "0").unwrap();
    }
    let db = Database::open_rw(&path).unwrap();
    assert_eq!(dump(&db), before);
}

#[test]
fn marked_state_can_be_rebuilt_later() {
    let (db, sam, _) = project();
    db.oplog()
        .append(&sam, 2_000, claim("Sam", "ai", 0, 50))
        .unwrap();
    let id = db.oplog().mark_state(&sam, 2_001).unwrap();
    let at_mark = dump(&db);
    db.oplog()
        .append(&sam, 2_002, claim("Sam", "render", 0, 50))
        .unwrap();

    let copy = replicate(&db, &[&sam]);
    let vector = copy.oplog().resolve_state(&id).unwrap().unwrap();
    let snapshot = copy.oplog().snapshot_at(&vector).unwrap();
    assert_eq!(snapshot.oplog().state_id().unwrap(), id);
    assert_eq!(snapshot.oplog().claims().unwrap(), {
        let mut claims = db.oplog().claims().unwrap();
        claims.retain(|c| c.area == "ai");
        claims
    });
    assert_ne!(dump(&snapshot), dump(&db));
    assert!(at_mark.contains("\"ai\""));
}

#[test]
fn marking_an_unchanged_state_reuses_its_id() {
    let (db, sam, david) = project();
    db.oplog()
        .append(&sam, 2_000, claim("Sam", "ai", 0, 50))
        .unwrap();
    let first = db.oplog().mark_state(&sam, 2_001).unwrap();
    let count = db.oplog().op_count().unwrap();
    assert_eq!(db.oplog().data_state_id().unwrap(), first);
    assert_eq!(db.oplog().mark_state(&david, 2_002).unwrap(), first);
    assert_eq!(db.oplog().mark_state(&sam, 2_003).unwrap(), first);
    assert_eq!(db.oplog().op_count().unwrap(), count);

    db.oplog()
        .append(&sam, 2_004, claim("Sam", "render", 0, 50))
        .unwrap();
    let second = db.oplog().mark_state(&sam, 2_005).unwrap();
    assert_ne!(second, first);
    assert!(db.oplog().resolve_state(&first).unwrap().is_some());
}

#[test]
fn snapshot_file_holds_the_marked_state() {
    let (db, sam, _) = project();
    db.oplog()
        .append(&sam, 2_000, claim("Sam", "ai", 0, 50))
        .unwrap();
    let id = db.oplog().mark_state(&sam, 2_001).unwrap();
    db.oplog()
        .append(&sam, 2_002, claim("Sam", "render", 0, 50))
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("at.db");
    let vector = db.oplog().resolve_state(&id).unwrap().unwrap();
    db.oplog().snapshot_to(&vector, &path).unwrap();
    let snapshot = Database::open_rw(&path).unwrap();
    assert_eq!(snapshot.oplog().data_state_id().unwrap(), id);
    assert_eq!(snapshot.oplog().claims().unwrap().len(), 1);
    assert!(db.oplog().snapshot_to(&vector, &path).is_err());
}
