//! Tests for the operation log carried in JSON files (`data_file`).

use rebyte_storage::{Database, OpBody, PeerId, PeerKey, Role, VersionVector};

use super::data_file::{
    LogFile, base64_decode, base64_encode, export_files, import_file, parse_vector,
};

fn key(seed: u8) -> PeerKey {
    PeerKey::from_seed([seed; 32])
}

fn claim(owner: &str, area: &str) -> OpBody {
    OpBody::ClaimAdd {
        owner: owner.to_string(),
        area: area.to_string(),
        min_bytes: 0,
        max_bytes: 100,
        status: "active".to_string(),
        note: String::new(),
    }
}

fn pin(name: &str) -> OpBody {
    OpBody::PinSet {
        name: name.to_string(),
        digest: "abc".to_string(),
    }
}

/// Sam's log: the genesis, David added as a member, a claim and a pin (four operations).
fn owner_log(sam: &PeerKey, david: PeerId) -> Database {
    let db = Database::open_in_memory().expect("database");
    let log = db.oplog();
    let genesis = OpBody::PeerGenesis {
        name: "Sam".to_string(),
    };
    let add = OpBody::PeerAdd {
        peer: david,
        name: "David".to_string(),
        role: Role::Member,
    };
    for (now, body) in [
        (1_000, genesis),
        (2_000, add),
        (3_000, claim("Sam", "world")),
        (4_000, pin("exe")),
    ] {
        log.append(sam, now, body).expect("append");
    }
    db
}

fn empty_log() -> Database {
    Database::open_in_memory().expect("database")
}

fn full_export(db: &Database, exporter: &PeerKey) -> LogFile {
    let mut files = export_files(db, exporter.id(), &VersionVector::new(), None).expect("export");
    assert_eq!(files.len(), 1);
    files.remove(0)
}

fn through_json(file: &LogFile) -> LogFile {
    let text = serde_json::to_string_pretty(file).expect("encode");
    serde_json::from_str(&text).expect("decode")
}

#[test]
fn base64_round_trips_and_refuses_what_it_did_not_write() {
    for (plain, encoded) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(base64_encode(plain.as_bytes()), encoded);
        assert_eq!(base64_decode(encoded).expect("decode"), plain.as_bytes());
    }
    for len in 0..70u8 {
        let bytes: Vec<u8> = (0..len).map(|i| i.wrapping_mul(37) ^ 0xa5).collect();
        assert_eq!(
            base64_decode(&base64_encode(&bytes)).expect("decode"),
            bytes
        );
    }
    for bad in ["Zg=", "Z===", "Zg==Zm9v", "Zm9*", "Zm 9"] {
        assert!(base64_decode(bad).is_err(), "`{bad}` must be refused");
    }
}

#[test]
fn a_full_export_gives_an_empty_machine_the_same_state() {
    let (sam, david) = (key(1), key(2));
    let sam_db = owner_log(&sam, david.id());
    let file = through_json(&full_export(&sam_db, &sam));
    assert_eq!(file.ops.len(), 4);
    assert!(file.assumes.is_empty());
    assert_eq!(file.kinds.get("peer.genesis"), Some(&1));

    let david_db = empty_log();
    let first = import_file(&david_db, &file, Some(sam.id())).expect("import");
    assert_eq!((first.inserted, first.held), (4, 0));
    assert_eq!(
        david_db.oplog().state_id().expect("id"),
        sam_db.oplog().state_id().expect("id")
    );
    let members = david_db.oplog().peers().expect("peers");
    assert!(
        members
            .iter()
            .any(|m| m.peer == david.id() && m.active && m.role == Role::Member)
    );
    assert_eq!(
        david_db.oplog().claims().expect("claims"),
        sam_db.oplog().claims().expect("claims")
    );

    let again = import_file(&david_db, &file, Some(sam.id())).expect("import again");
    assert_eq!((again.inserted, again.held), (0, 4));
}

#[test]
fn an_export_with_have_carries_only_what_the_other_machine_lacks() {
    let (sam, david) = (key(1), key(2));
    let sam_db = owner_log(&sam, david.id());
    let from_sam = full_export(&sam_db, &sam);
    let david_db = empty_log();
    import_file(&david_db, &from_sam, Some(sam.id())).expect("join");

    david_db
        .oplog()
        .append(&david, 5_000, claim("David", "tank"))
        .expect("David's claim");
    sam_db
        .oplog()
        .append(&sam, 6_000, pin("export"))
        .expect("Sam's pin");

    let sam_has = parse_vector(&from_sam.holds).expect("vector");
    let from_david = export_files(&david_db, david.id(), &sam_has, None).expect("export");
    assert_eq!(from_david.len(), 1);
    assert_eq!(from_david[0].ops.len(), 1);
    assert_eq!(from_david[0].kinds.get("claim.add"), Some(&1));
    let taken = import_file(&sam_db, &from_david[0], None).expect("Sam imports");
    assert_eq!((taken.inserted, taken.held), (1, 0));

    let david_has = parse_vector(&from_david[0].holds).expect("vector");
    let back = export_files(&sam_db, sam.id(), &david_has, None).expect("export");
    assert_eq!(back[0].ops.len(), 1);
    assert_eq!(back[0].assumes.get(&sam.id().to_hex()), Some(&4));
    import_file(&david_db, &back[0], Some(sam.id())).expect("David imports");

    assert_eq!(
        david_db.oplog().state_id().expect("id"),
        sam_db.oplog().state_id().expect("id")
    );
    assert_eq!(
        david_db.oplog().claims().expect("claims"),
        sam_db.oplog().claims().expect("claims")
    );
    assert_eq!(david_db.oplog().rejected().expect("rejected"), Vec::new());
}

#[test]
fn a_split_export_imports_in_order_and_refuses_a_skipped_part() {
    let (sam, david) = (key(1), key(2));
    let sam_db = owner_log(&sam, david.id());
    let parts = export_files(&sam_db, sam.id(), &VersionVector::new(), Some(3)).expect("export");
    assert_eq!(parts.len(), 2);
    assert_eq!((parts[0].ops.len(), parts[1].ops.len()), (3, 1));
    assert_eq!((parts[1].part, parts[1].parts), (2, 2));
    assert_eq!(parts[1].assumes.get(&sam.id().to_hex()), Some(&3));

    let david_db = empty_log();
    let skipped = import_file(&david_db, &parts[1], Some(sam.id())).expect_err("part 2 first");
    assert!(
        skipped.to_string().contains("continues after operation 3"),
        "{skipped}"
    );
    assert_eq!(david_db.oplog().op_count().expect("count"), 0);

    import_file(&david_db, &parts[0], Some(sam.id())).expect("part 1");
    import_file(&david_db, &parts[1], Some(sam.id())).expect("part 2");
    assert_eq!(
        david_db.oplog().state_id().expect("id"),
        sam_db.oplog().state_id().expect("id")
    );
}

#[test]
fn an_empty_machine_takes_a_project_only_from_its_inviter() {
    let (sam, david, mallory) = (key(1), key(2), key(3));
    let file = full_export(&owner_log(&sam, david.id()), &sam);
    let david_db = empty_log();

    let no_ticket = import_file(&david_db, &file, None).expect_err("no inviter");
    assert!(no_ticket.to_string().contains("no inviter"), "{no_ticket}");
    let wrong = import_file(&david_db, &file, Some(mallory.id())).expect_err("other inviter");
    assert!(wrong.to_string().contains("was started by"), "{wrong}");
    assert_eq!(david_db.oplog().op_count().expect("count"), 0);

    let late_only = export_files(
        &owner_log(&sam, david.id()),
        sam.id(),
        &VersionVector::new(),
        Some(3),
    )
    .expect("export")
    .remove(1);
    let mut headless = late_only.clone();
    headless.assumes.clear();
    let no_genesis = import_file(&david_db, &headless, Some(sam.id())).expect_err("no genesis");
    assert!(
        no_genesis.to_string().contains("does not start one"),
        "{no_genesis}"
    );
}

#[test]
fn a_damaged_operation_fails_the_whole_import() {
    let (sam, david) = (key(1), key(2));
    let mut file = full_export(&owner_log(&sam, david.id()), &sam);
    let mut bytes = base64_decode(&file.ops[3]).expect("decode");
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    file.ops[3] = base64_encode(&bytes);

    let david_db = empty_log();
    let refused = import_file(&david_db, &file, Some(sam.id())).expect_err("forged signature");
    assert!(refused.to_string().contains("bad signature"), "{refused}");
    assert_eq!(david_db.oplog().op_count().expect("count"), 0);
    assert!(david_db.oplog().peers().expect("peers").is_empty());
}

#[test]
fn an_export_of_nothing_new_still_says_what_the_exporter_holds() {
    let (sam, david) = (key(1), key(2));
    let sam_db = owner_log(&sam, david.id());
    let vector = sam_db.oplog().version_vector().expect("vector");
    let files = export_files(&sam_db, sam.id(), &vector, None).expect("export");
    assert_eq!(files.len(), 1);
    assert!(files[0].ops.is_empty());
    assert_eq!(parse_vector(&files[0].holds).expect("vector"), vector);
    assert_eq!(files[0].exporter, sam.id().to_hex());
}
