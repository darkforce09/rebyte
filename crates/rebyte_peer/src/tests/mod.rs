//! Sync through an in-process relay: joining pull, pushes both ways, a refused non-member, and an
//! offline conflict that ends in the same rejection on both sides.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rebyte_storage::{Database, OpBody, PeerKey, Role};

use crate::{LogAccess, Node, NodeOptions, OneShot, PeerConfig, RelayServer, Ticket, run_blocking};

#[derive(Clone)]
struct MemLog(Arc<Mutex<Database>>);

impl MemLog {
    fn new() -> Self {
        Self(Arc::new(Mutex::new(Database::open_in_memory().unwrap())))
    }

    fn append(&self, key: &PeerKey, body: OpBody) -> rebyte_storage::Result<()> {
        let db = self.0.lock().unwrap();
        let now = db.oplog().version_vector()?.values().sum::<u64>() + 1_000;
        db.oplog().append(key, now, body).map(|_| ())
    }

    fn dump(&self) -> String {
        let db = self.0.lock().unwrap();
        let log = db.oplog();
        format!(
            "{:?}\n{:?}\n{:?}\n{:?}",
            log.peers().unwrap(),
            log.claims().unwrap(),
            log.waivers().unwrap(),
            log.rejected().unwrap()
        )
    }

    fn count(&self) -> u64 {
        self.0.lock().unwrap().oplog().op_count().unwrap()
    }
}

impl LogAccess for MemLog {
    fn run<T, F>(&self, f: F) -> crate::Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&Database) -> rebyte_storage::Result<T> + Send + 'static,
    {
        let db = self.0.lock().unwrap();
        Ok(f(&db)?)
    }
}

fn claim(owner: &str, min: u64, max: u64) -> OpBody {
    OpBody::ClaimAdd {
        owner: owner.to_string(),
        area: "ai".to_string(),
        min_bytes: min,
        max_bytes: max,
        status: "active".to_string(),
        note: String::new(),
    }
}

fn sync(log: &MemLog, key: &PeerKey, config: &PeerConfig) -> Vec<crate::Outcome> {
    run_blocking(
        log.clone(),
        key.seed(),
        config,
        None,
        OneShot::Sync,
        Duration::from_secs(20),
    )
    .unwrap()
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn ticket_round_trips() {
    let ticket = Ticket {
        inviter: PeerKey::from_seed([1; 32]).id(),
        invitee: PeerKey::from_seed([2; 32]).id(),
        relay_url: Some("http://relay.example:3340".to_string()),
        addrs: vec!["192.0.2.1:4000".parse().unwrap()],
    };
    assert_eq!(Ticket::decode(&ticket.encode().unwrap()).unwrap(), ticket);
    assert!(Ticket::decode("garbage").is_err());
}

#[test]
fn peers_sync_through_the_relay() {
    let rt = crate::transport::relay::runtime().unwrap();
    let relay = rt
        .block_on(RelayServer::start("127.0.0.1:0".parse().unwrap()))
        .unwrap();
    let config = PeerConfig {
        relay_url: Some(format!("http://{}", relay.addr().unwrap())),
        ..PeerConfig::default()
    };

    let (sam, david, mallory) = (
        PeerKey::from_seed([1; 32]),
        PeerKey::from_seed([2; 32]),
        PeerKey::from_seed([3; 32]),
    );
    let sam_log = MemLog::new();
    sam_log
        .append(&sam, OpBody::PeerGenesis { name: "Sam".into() })
        .unwrap();
    sam_log
        .append(
            &sam,
            OpBody::PeerAdd {
                peer: david.id(),
                name: "David".into(),
                role: Role::Member,
            },
        )
        .unwrap();
    let node = rt
        .block_on(Node::start(
            sam_log.clone(),
            NodeOptions {
                seed: sam.seed(),
                config: config.clone(),
                status_path: None,
            },
        ))
        .unwrap();

    // A key that is not a member gets nothing and cannot write.
    let mallory_log = MemLog::new();
    let mallory_config = PeerConfig {
        inviter: Some(sam.id().to_hex()),
        ..config.clone()
    };
    let refused = sync(&mallory_log, &mallory, &mallory_config);
    assert_eq!(mallory_log.count(), 0, "{refused:?}");

    // David joins: his log is empty, so he pulls from the inviter named in his config.
    let david_log = MemLog::new();
    let david_config = PeerConfig {
        inviter: Some(sam.id().to_hex()),
        ..config.clone()
    };
    let joined = sync(&david_log, &david, &david_config);
    assert_eq!(joined[0].result.as_ref().unwrap().received, 2);
    assert_eq!(david_log.dump(), sam_log.dump());

    // David's claim reaches Sam; Sam's claim (pushed live by the node) reaches David.
    david_log.append(&david, claim("David", 0, 100)).unwrap();
    sync(&david_log, &david, &david_config);
    sam_log.append(&sam, claim("Sam", 200, 300)).unwrap();
    sync(&david_log, &david, &david_config);
    assert_eq!(david_log.dump(), sam_log.dump());
    assert_eq!(sam_log.0.lock().unwrap().oplog().claims().unwrap().len(), 2);

    // Offline conflict: both claim overlapping bands, then sync. Same state, same rejection.
    david_log.append(&david, claim("David", 400, 600)).unwrap();
    sam_log.append(&sam, claim("Sam", 500, 700)).unwrap();
    sync(&david_log, &david, &david_config);
    wait_until("identical state", || david_log.dump() == sam_log.dump());
    let rejected = sam_log.0.lock().unwrap().oplog().rejected().unwrap();
    assert_eq!(rejected.len(), 1, "{rejected:?}");
    assert_eq!(rejected[0].kind, "claim.add");

    rt.block_on(node.shutdown());
    rt.block_on(relay.shutdown());
}

#[test]
fn migrated_split_state_db_syncs_identically_over_iroh() {
    let dir = tempfile::tempdir().unwrap();
    let legacy_path = dir.path().join("legacy_rebyte.db");
    let sam_state = dir.path().join("sam").join("state.db");
    let david_state = dir.path().join("david").join("state.db");

    let (sam, david) = (PeerKey::from_seed([11; 32]), PeerKey::from_seed([22; 32]));
    {
        let legacy_db = Database::open_rw(&legacy_path).unwrap();
        legacy_db
            .oplog()
            .append(&sam, 1_000, OpBody::PeerGenesis { name: "Sam".into() })
            .unwrap();
        legacy_db
            .oplog()
            .append(
                &sam,
                1_001,
                OpBody::PeerAdd {
                    peer: david.id(),
                    name: "David".into(),
                    role: Role::Member,
                },
            )
            .unwrap();
        legacy_db
            .oplog()
            .append(&sam, 1_002, claim("Sam", 0, 128))
            .unwrap();
        legacy_db.checkpoint_truncate().unwrap();
    }

    let report = rebyte_storage::migrate_legacy_to_split(&legacy_path, None, &sam_state).unwrap();
    assert_eq!(report.ops_copied, 3);

    let sam_log = MemLog(Arc::new(Mutex::new(Database::open_rw(&sam_state).unwrap())));
    let david_log = MemLog(Arc::new(Mutex::new(
        Database::open_rw(&david_state).unwrap(),
    )));

    let rt = crate::transport::relay::runtime().unwrap();
    let relay = rt
        .block_on(RelayServer::start("127.0.0.1:0".parse().unwrap()))
        .unwrap();
    let config = PeerConfig {
        relay_url: Some(format!("http://{}", relay.addr().unwrap())),
        ..PeerConfig::default()
    };
    let node = rt
        .block_on(Node::start(
            sam_log.clone(),
            NodeOptions {
                seed: sam.seed(),
                config: config.clone(),
                status_path: None,
            },
        ))
        .unwrap();

    let david_config = PeerConfig {
        inviter: Some(sam.id().to_hex()),
        ..config
    };
    let outcomes = sync(&david_log, &david, &david_config);
    assert_eq!(outcomes[0].result.as_ref().unwrap().received, 3);
    assert_eq!(david_log.dump(), sam_log.dump());
    assert_eq!(
        david_log
            .0
            .lock()
            .unwrap()
            .oplog()
            .version_vector()
            .unwrap(),
        sam_log.0.lock().unwrap().oplog().version_vector().unwrap()
    );

    // David appends a new op and syncs back into Sam's migrated `state.db`.
    david_log.append(&david, claim("David", 200, 400)).unwrap();
    sync(&david_log, &david, &david_config);
    wait_until("migrated peer receives David's op", || sam_log.count() == 4);
    assert_eq!(david_log.dump(), sam_log.dump());

    rt.block_on(node.shutdown());
    rt.block_on(relay.shutdown());
}
