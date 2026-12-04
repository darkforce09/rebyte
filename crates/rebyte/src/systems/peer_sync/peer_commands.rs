//! Workflow implementations for `rebyte peer <init|id|invite|join|list|remove|role|status|sync|set>`
//! and `rebyte relay`.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rebyte_core::{config, db_access as store, job_context, workspace};
use rebyte_peer::{NodeStatus, OneShot, PeerConfig, Ticket};
use rebyte_storage::{OpBody, PeerId, PeerRecord, Role, VersionVector};

use super::node::{PeerSetup, daemon_running, sync_now};
use crate::Error;

/// How long `peer join` waits for the inviter's whole log.
const JOIN_TIMEOUT: Duration = Duration::from_secs(600);
/// How long `peer sync` and `peer status` wait for each member.
const PEER_TIMEOUT: Duration = Duration::from_secs(15);

/// `rebyte peer init`: starts the member list with this machine's key as the first owner.
pub fn peer_init(name: Option<String>) -> Result<i32, Error> {
    let root = workspace::root()?;
    let setup = PeerSetup::load(&root)?;
    if !members(&root)?.is_empty() {
        return Err(Error::Service(
            "a member list (genesis) already exists in this database".into(),
        ));
    }
    let name = match name {
        Some(n) => n,
        None => config::load_workstation(&root)?
            .owner
            .ok_or_else(|| Error::Service("pass --name (no owner in config.json)".into()))?,
    };
    append(&root, &setup, OpBody::PeerGenesis { name })
}

/// `rebyte peer id`: prints this machine's peer id.
pub fn peer_id() -> Result<i32, Error> {
    let root = workspace::root()?;
    let setup = PeerSetup::load(&root)?;
    job_context::emit_stdout(setup.key.id().to_hex());
    Ok(0)
}

/// `rebyte peer invite`: adds a member (owner only) and prints the join ticket.
pub fn peer_invite(
    id: &str,
    name: String,
    role: &str,
    relay: Option<String>,
) -> Result<i32, Error> {
    let root = workspace::root()?;
    let setup = PeerSetup::load(&root)?;
    let relay_url = relay.or_else(|| setup.config.relay_url.clone());
    if let Some(url) = &relay_url {
        PeerConfig {
            relay_url: Some(url.clone()),
            ..PeerConfig::default()
        }
        .relay()?;
    }
    let peer = PeerId::from_hex(id)?;
    let role = parse_role(role)?;
    let already = members(&root)?.iter().any(|m| m.peer == peer && m.active);
    if !already {
        append(&root, &setup, OpBody::PeerAdd { peer, name, role })?;
    }
    let addrs = if daemon_running(&root) {
        node_status(&root).map(|s| s.addrs).unwrap_or_default()
    } else {
        setup.config.addresses_of(&setup.key.id()).to_vec()
    };
    if relay_url.is_none() && addrs.is_empty() {
        job_context::emit_stderr(
            "warning: no relay configured; set one with `rebyte peer set relay-url URL` first",
        );
    }
    let ticket = Ticket {
        inviter: setup.key.id(),
        invitee: peer,
        relay_url,
        addrs,
    };
    job_context::emit_stdout(ticket.encode()?);
    job_context::emit_stderr(
        "The invitee runs `rebyte peer join <ticket>` while this machine's daemon is running.",
    );
    Ok(0)
}

/// `rebyte peer join`: saves the relay from an owner's ticket and pulls the full operation log.
pub fn peer_join(text: &str) -> Result<i32, Error> {
    let root = workspace::root()?;
    let mut setup = PeerSetup::load(&root)?;
    let ticket = Ticket::decode(text)?;
    if ticket.invitee != setup.key.id() {
        return Err(Error::Service(format!(
            "this ticket is for peer {}, but this machine is {}",
            ticket.invitee.to_hex(),
            setup.key.id().to_hex()
        )));
    }
    if daemon_running(&root) {
        return Err(Error::Service(
            "stop the daemon first (`rebyte daemon stop`), then join".into(),
        ));
    }
    let existing = members(&root)?;
    if !existing.is_empty() && !existing.iter().any(|m| m.peer == ticket.inviter) {
        return Err(Error::Service(
            "this database already holds a different project's member list".into(),
        ));
    }
    if ticket.relay_url.is_some() {
        setup.config.relay_url = ticket.relay_url.clone();
    }
    setup.config.inviter = Some(ticket.inviter.to_hex());
    if !ticket.addrs.is_empty() {
        setup
            .config
            .addresses
            .insert(ticket.inviter.to_hex(), ticket.addrs.clone());
    }
    setup.save()?;
    let outcome = sync_now(
        &root,
        &setup,
        Some(vec![ticket.inviter]),
        OneShot::Sync,
        JOIN_TIMEOUT,
    )?
    .pop()
    .ok_or_else(|| Error::Service("no sync ran".into()))?;
    let report = outcome.result.map_err(|e| {
        Error::Service(format!(
            "could not reach the inviter ({e}); the settings are saved, retry with `rebyte peer sync`"
        ))
    })?;
    let me = members(&root)?
        .into_iter()
        .find(|m| m.peer == setup.key.id() && m.active);
    job_context::emit_stdout(format!(
        "received {} operations; this machine is {}",
        report.received,
        me.map_or("not a member yet".to_string(), |m| format!(
            "{} ({})",
            m.name,
            m.role.as_str()
        ))
    ));
    Ok(0)
}

/// `rebyte peer list`: prints every member ever added with role and active status.
pub fn peer_list() -> Result<i32, Error> {
    let root = workspace::root()?;
    let setup = PeerSetup::load(&root)?;
    let me = setup.key.id();
    for m in members(&root)? {
        job_context::emit_stdout(format!(
            "{:<16} {:<6} {:<8} {}{}",
            m.name,
            m.role.as_str(),
            if m.active { "active" } else { "removed" },
            m.peer.to_hex(),
            if m.peer == me { "  (this machine)" } else { "" }
        ));
    }
    Ok(0)
}

/// `rebyte peer remove`: removes a member (owner only) by name or peer id.
pub fn peer_remove(peer: &str) -> Result<i32, Error> {
    let root = workspace::root()?;
    let setup = PeerSetup::load(&root)?;
    let peer = resolve(&root, peer)?;
    append(&root, &setup, OpBody::PeerRemove { peer })
}

/// `rebyte peer role`: changes a member's role (owner only).
pub fn peer_set_role(peer: &str, role: &str) -> Result<i32, Error> {
    let root = workspace::root()?;
    let setup = PeerSetup::load(&root)?;
    let peer = resolve(&root, peer)?;
    let role = parse_role(role)?;
    append(&root, &setup, OpBody::PeerRole { peer, role })
}

/// `rebyte peer status`: prints local identity, relay, data state, peer distances, and rejected ops.
pub fn peer_status() -> Result<i32, Error> {
    let root = workspace::root()?;
    let setup = PeerSetup::load(&root)?;
    let me = setup.key.id();
    let (ours, count, state, rejected) = store::write_db(&root, |db, _| {
        let log = db.oplog();
        Ok((
            log.version_vector()?,
            log.op_count()?,
            log.state_id()?,
            log.rejected()?,
        ))
    })?;
    let all = members(&root)?;
    let names = names(&root)?;
    let out = job_context::emit_stdout;
    out(format!(
        "this machine: {} {}",
        label(&names, &me),
        me.to_hex()
    ));
    out(format!(
        "relay:        {}",
        setup.config.relay_url.as_deref().unwrap_or("none")
    ));
    out(format!("data state:   {state} ({count} operations)"));

    let others: Vec<&PeerRecord> = all.iter().filter(|m| m.active && m.peer != me).collect();
    let remote: BTreeMap<PeerId, Result<VersionVector, String>> = if daemon_running(&root) {
        let status = node_status(&root);
        out(format!(
            "daemon:       running{}",
            match &status {
                Some(s) => s
                    .relay_served
                    .map_or(String::new(), |a| format!(", serving the relay on {a}")),
                None => ", peer sync off (no relay or addresses in peer.json)".to_string(),
            }
        ));
        let links = status.map(|s| s.links).unwrap_or_default();
        others
            .iter()
            .map(|m| {
                let hex = m.peer.to_hex();
                let found = links.iter().find(|l| l.peer == hex).map(|l| {
                    l.remote_vector
                        .iter()
                        .filter_map(|(a, s)| PeerId::from_hex(a).ok().map(|p| (p, *s)))
                        .collect()
                });
                (m.peer, found.ok_or_else(|| "not connected".to_string()))
            })
            .collect()
    } else {
        out("daemon:       not running (probing each member once)".to_string());
        sync_now(&root, &setup, None, OneShot::Probe, PEER_TIMEOUT)?
            .into_iter()
            .map(|o| (o.peer, o.result.map(|r| r.remote_vector)))
            .collect()
    };
    out("members:".to_string());
    for m in &others {
        let line = match remote.get(&m.peer) {
            Some(Ok(theirs)) => {
                let (ahead, behind) = distance(&ours, theirs);
                format!("connected, {ahead} ahead, {behind} behind")
            }
            Some(Err(e)) => e.clone(),
            None => "not probed".to_string(),
        };
        out(format!(
            "  {:<16} {:<6} {}  {line}",
            m.name,
            m.role.as_str(),
            &m.peer.to_hex()[..16]
        ));
    }
    out(format!("rejected operations: {}", rejected.len()));
    for r in rejected {
        out(format!(
            "  {} seq {} {}: {}",
            label(&names, &r.author),
            r.seq,
            r.kind,
            r.reason
        ));
    }
    Ok(0)
}

/// `rebyte peer sync`: exchanges missing operations once with every reachable member.
pub fn peer_sync() -> Result<i32, Error> {
    let root = workspace::root()?;
    let setup = PeerSetup::load(&root)?;
    if daemon_running(&root) {
        return Err(Error::Service(
            "the daemon is running and syncs continuously; see `rebyte peer status`".into(),
        ));
    }
    let outcomes = sync_now(&root, &setup, None, OneShot::Sync, PEER_TIMEOUT)?;
    let names = names(&root)?;
    if outcomes.is_empty() {
        job_context::emit_stdout("no other members to sync with");
    }
    for o in outcomes {
        let who = label(&names, &o.peer);
        match o.result {
            Ok(r) => job_context::emit_stdout(format!(
                "{who}: {} sent, {} received{}",
                r.sent,
                r.received,
                ignored_note(r.ignored)
            )),
            Err(e) => job_context::emit_stdout(format!("{who}: unreachable ({e})")),
        }
    }
    Ok(0)
}

/// `rebyte peer set`: sets a machine-local setting in `.rebyte/config/peer.json`.
pub fn peer_set(key: &str, value: &str) -> Result<i32, Error> {
    let root = workspace::root()?;
    let mut setup = PeerSetup::load(&root)?;
    let clear = value == "none";
    let bad = |e: &dyn std::fmt::Display| Error::Service(format!("{key} `{value}`: {e}"));
    match key {
        "relay-url" => {
            setup.config.relay_url = (!clear).then(|| value.to_string());
            setup.config.relay()?;
        }
        "port" => {
            setup.config.port = if clear {
                0
            } else {
                value.parse().map_err(|e| bad(&e))?
            }
        }
        "serve-relay" => {
            setup.config.serve_relay = if clear {
                None
            } else {
                Some(value.parse().map_err(|e| bad(&e))?)
            }
        }
        other => {
            return Err(Error::Service(format!(
                "unknown key `{other}`; known: relay-url, port, serve-relay"
            )));
        }
    }
    setup.save()?;
    job_context::emit_stdout(format!(
        "saved {}; restart the daemon (`rebyte daemon stop`) to apply",
        setup.config_path.display()
    ));
    Ok(0)
}

/// `rebyte relay`: runs the relay server in the foreground.
pub fn run_relay(bind: SocketAddr) -> Result<i32, Error> {
    rebyte_peer::run_relay_blocking(bind, |addr| {
        job_context::emit_stdout(format!(
            "relay listening on {addr} (HTTP and the relay protocol over TCP); peers use \
             `http://<this machine's public name or IP>:{}`. Ctrl-C stops it.",
            addr.port()
        ));
    })?;
    Ok(0)
}

/// Operations we hold that `theirs` lacks, and the reverse.
fn distance(ours: &VersionVector, theirs: &VersionVector) -> (u64, u64) {
    let mut ahead = 0;
    let mut behind = 0;
    for (author, seq) in ours {
        ahead += seq.saturating_sub(theirs.get(author).copied().unwrap_or(0));
    }
    for (author, seq) in theirs {
        behind += seq.saturating_sub(ours.get(author).copied().unwrap_or(0));
    }
    (ahead, behind)
}

fn append(root: &Path, setup: &PeerSetup, body: OpBody) -> Result<i32, Error> {
    let key = rebyte_storage::PeerKey::from_seed(setup.key.seed());
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let kind = body.kind();
    store::write_db(root, move |db, _| db.oplog().append(&key, now, body))?;
    job_context::emit_stderr(format!("recorded {kind}"));
    Ok(0)
}

fn members(root: &Path) -> Result<Vec<PeerRecord>, Error> {
    Ok(store::write_db(root, |db, _| db.oplog().peers())?)
}

pub(super) fn names(root: &Path) -> Result<BTreeMap<PeerId, String>, Error> {
    Ok(members(root)?
        .into_iter()
        .map(|m| (m.peer, m.name))
        .collect())
}

pub(super) fn label(names: &BTreeMap<PeerId, String>, peer: &PeerId) -> String {
    names
        .get(peer)
        .cloned()
        .unwrap_or_else(|| peer.to_hex()[..16].to_string())
}

/// A member named by peer id (64 hex digits) or by its exact display name.
pub(super) fn resolve(root: &Path, text: &str) -> Result<PeerId, Error> {
    if text.len() == 64 {
        return Ok(PeerId::from_hex(text)?);
    }
    let found: Vec<PeerId> = members(root)?
        .into_iter()
        .filter(|m| m.name == text)
        .map(|m| m.peer)
        .collect();
    match found.as_slice() {
        [one] => Ok(*one),
        [] => Err(Error::Service(format!("no member named `{text}`"))),
        _ => Err(Error::Service(format!(
            "several members are named `{text}`; use the peer id"
        ))),
    }
}

fn parse_role(text: &str) -> Result<Role, Error> {
    Role::parse(text)
        .map_err(|_| Error::Service(format!("unknown role `{text}` (owner or member)")))
}

fn node_status(root: &Path) -> Option<NodeStatus> {
    let text = std::fs::read_to_string(workspace::peer_status_path_for(root)).ok()?;
    serde_json::from_str(&text).ok()
}

fn ignored_note(ignored: usize) -> String {
    if ignored == 0 {
        String::new()
    } else {
        format!(", {ignored} ignored (sender is not a member)")
    }
}
