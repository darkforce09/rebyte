//! Recording edited cache rows of a checkout as signed operations in the log.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use rebyte_storage::{
    ClaimRecord, Database, FunctionRow, FunctionState, OpBody, PeerKey, WaiverRecord,
};

use super::log_cache::{
    Hasher, StorageResult, derive, log_waiver_records, now_ms, same_verdict, storage_err,
};
use crate::workspace;

/// The signing key and a fresh clock for appending this checkout's operations.
fn signer(root: &Path) -> StorageResult<PeerKey> {
    PeerKey::load_or_create(&workspace::peer_key_path_for(root))
}

/// Records the edited rows of every dirty class as `unit.create`/`unit.state` operations and
/// marks the classes clean. Returns the number of operations appended.
pub fn record_dirty_units(db: &Database, worktree: &str, root: &Path) -> StorageResult<usize> {
    let dirty = db.units().list_dirty(worktree)?;
    if dirty.is_empty() {
        return Ok(0);
    }
    db.with_transaction(|db| {
        let mut hasher = Hasher::new(db, root, false)?;
        let derived = derive(db, &mut hasher, false)?;
        let stale_addrs: HashSet<u64> = derived.stale.iter().map(|s| s.address).collect();
        let key = signer(root)?;
        let mut appended = 0;
        for (area, stem) in dirty {
            let Some(doc) = db.units().load_doc(worktree, &area, &stem)? else {
                continue;
            };
            let logged = derived.docs.get(&(area.clone(), stem.clone()));
            if logged.is_none_or(|old| old.class_name != doc.class_name) {
                db.oplog().append(
                    &key,
                    now_ms(),
                    OpBody::UnitCreate {
                        area: area.clone(),
                        stem: stem.clone(),
                        class: doc.class_name.clone(),
                    },
                )?;
                appended += 1;
            }
            let before: BTreeMap<u64, &FunctionRow> = logged
                .map(|old| old.rows.iter().map(|r| (r.address, r)).collect())
                .unwrap_or_default();
            for row in &doc.rows {
                let stale_review = row.state == FunctionState::Review
                    && !row.source.is_empty()
                    && stale_addrs.contains(&row.address);
                if !stale_review
                    && before
                        .get(&row.address)
                        .is_some_and(|old| same_verdict(old, row))
                {
                    continue;
                }
                let hash = hasher.hash(&row.source, false)?.ok_or_else(|| {
                    storage_err(format!(
                        "{:#x}: source `{}` is missing",
                        row.address, row.source
                    ))
                })?;
                db.oplog().append(
                    &key,
                    now_ms(),
                    OpBody::UnitState {
                        address: row.address,
                        area: area.clone(),
                        stem: stem.clone(),
                        bytes: row.bytes,
                        state: row.state.as_str().to_string(),
                        source: row.source.clone(),
                        symbol: row.symbol.clone(),
                        flags: row.flags.clone(),
                        source_hash: hash,
                    },
                )?;
                appended += 1;
            }
            db.units().mark_clean(worktree, &area, &stem)?;
        }
        Ok(appended)
    })
}

/// Turns the difference between `wanted` and the log's claims into `claim.add`/`claim.drop`
/// operations.
pub fn record_claims(db: &Database, root: &Path, wanted: &[ClaimRecord]) -> StorageResult<usize> {
    db.with_transaction(|db| {
        let ident = |c: &ClaimRecord| (c.owner.clone(), c.area.clone(), c.min_bytes, c.max_bytes);
        let logged: BTreeMap<_, ClaimRecord> = db
            .oplog()
            .claims()?
            .into_iter()
            .map(|c| ClaimRecord {
                owner: c.owner,
                area: c.area,
                min_bytes: c.min_bytes,
                max_bytes: c.max_bytes,
                status: c.status,
                note: c.note,
            })
            .map(|c| (ident(&c), c))
            .collect();
        let wanted: BTreeMap<_, &ClaimRecord> = wanted.iter().map(|c| (ident(c), c)).collect();
        let key = signer(root)?;
        let mut appended = 0;
        for (id, old) in &logged {
            if !wanted.contains_key(id) {
                db.oplog().append(
                    &key,
                    now_ms(),
                    OpBody::ClaimDrop {
                        owner: old.owner.clone(),
                        area: old.area.clone(),
                        min_bytes: old.min_bytes,
                        max_bytes: old.max_bytes,
                    },
                )?;
                appended += 1;
            }
        }
        for (id, claim) in &wanted {
            if logged.get(id).is_some_and(|old| old == *claim) {
                continue;
            }
            db.oplog().append(
                &key,
                now_ms(),
                OpBody::ClaimAdd {
                    owner: claim.owner.clone(),
                    area: claim.area.clone(),
                    min_bytes: claim.min_bytes,
                    max_bytes: claim.max_bytes,
                    status: claim.status.clone(),
                    note: claim.note.clone(),
                },
            )?;
            appended += 1;
        }
        Ok(appended)
    })
}

/// Turns the difference between `wanted` and the log's waivers into `waiver.sign`/
/// `waiver.revoke` operations. The signer and date of a new waiver come from the signing key's
/// member name and clock.
pub fn record_waivers(db: &Database, root: &Path, wanted: &[WaiverRecord]) -> StorageResult<usize> {
    db.with_transaction(|db| {
        let logged: BTreeMap<u64, WaiverRecord> = log_waiver_records(db)?
            .into_iter()
            .map(|w| (w.address, w))
            .collect();
        let wanted: BTreeMap<u64, &WaiverRecord> = wanted.iter().map(|w| (w.address, w)).collect();
        let key = signer(root)?;
        let mut appended = 0;
        for (address, waiver) in &wanted {
            let unchanged = logged.get(address).is_some_and(|old| {
                (&old.unit, &old.instructions, &old.reason)
                    == (&waiver.unit, &waiver.instructions, &waiver.reason)
            });
            if !unchanged {
                db.oplog().append(
                    &key,
                    now_ms(),
                    OpBody::WaiverSign {
                        address: *address,
                        unit: waiver.unit.clone(),
                        instructions: waiver.instructions.clone(),
                        reason: waiver.reason.clone(),
                    },
                )?;
                appended += 1;
            }
        }
        for address in logged.keys().filter(|a| !wanted.contains_key(a)) {
            db.oplog()
                .append(&key, now_ms(), OpBody::WaiverRevoke { address: *address })?;
            appended += 1;
        }
        Ok(appended)
    })
}
