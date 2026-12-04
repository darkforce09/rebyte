//! Per-checkout cache of the operation log.
//!
//! The `units`, `functions`, `claims` and `waivers` rows of a checkout are derived from the log:
//! [`refresh`] rewrites them whenever the log or the checkout's sources changed since the last
//! refresh (`cache_stamps`). A function's verdict is the one recorded for the source hash of its
//! checked-out source. A function whose source hash has no verdict is stale: it keeps its last
//! verdict's source, and a last state that counted as done reads as `review`, so
//! `rebyte verify <Class> --update` re-judges it.
//!
//! Writers edit the cached rows (marking the class `dirty_export`) and then record them:
//! [`record_dirty_units`], [`record_claims`] and [`record_waivers`] turn the difference between
//! the wanted rows and the log into signed operations.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rebyte_storage::{
    CachedSourceHash, ClaimRecord, Database, FileStat, FunctionRow, FunctionState, LogVerdict,
    UnitDoc, WaiverRecord,
};

use super::source_tree::SourceTree;
use crate::domain::source_hash::hash_with_files;
use crate::domain::source_sections::default_source_has_function;

pub use super::log_record::{record_claims, record_dirty_units, record_waivers};
use crate::{Error, workspace};

pub(super) type StorageResult<T> = rebyte_storage::Result<T>;

/// What a [`refresh`] rewrote.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RefreshSummary {
    pub units_written: usize,
    pub units_deleted: usize,
    pub claims_written: bool,
    pub waivers_written: bool,
}

/// A function whose checked-out source has no verdict in the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaleFunction {
    pub area: String,
    pub stem: String,
    pub address: u64,
    pub bytes: u64,
}

pub(super) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn unit_key(area: &str, stem: &str) -> String {
    format!("{area}/{stem}")
}

pub(super) fn storage_err(message: String) -> rebyte_storage::Error {
    rebyte_storage::Error::OpLog(message)
}

fn open_verdict() -> LogVerdict {
    LogVerdict {
        state: FunctionState::Open.as_str().to_string(),
        source: String::new(),
        symbol: String::new(),
        flags: String::new(),
    }
}

/// Source hashes of a checkout, reusing remembered hashes whose files did not change.
pub(super) struct Hasher<'a> {
    db: &'a Database,
    engine_dir: std::path::PathBuf,
    engine_key: String,
    tree: SourceTree,
    remembered: HashMap<String, CachedSourceHash>,
    known: HashMap<String, Option<[u8; 32]>>,
    texts: HashMap<String, Option<String>>,
}

impl<'a> Hasher<'a> {
    pub(super) fn new(
        db: &'a Database,
        root: &Path,
        trust_remembered: bool,
    ) -> StorageResult<Self> {
        let engine_dir = workspace::resolve_path(&workspace::engine_dir(root));
        let tree = SourceTree::scan(&engine_dir);
        Self::with_tree(db, engine_dir, tree, trust_remembered)
    }

    fn with_tree(
        db: &'a Database,
        engine_dir: std::path::PathBuf,
        tree: SourceTree,
        trust_remembered: bool,
    ) -> StorageResult<Self> {
        let engine_key = engine_dir.to_string_lossy().into_owned();
        let remembered = if trust_remembered {
            db.cache_state().source_hashes(&engine_key)?
        } else {
            HashMap::new()
        };
        Ok(Self {
            db,
            engine_dir,
            engine_key,
            tree,
            remembered,
            known: HashMap::new(),
            texts: HashMap::new(),
        })
    }

    /// Returns whether default unit source `source` on disk defines `address`, caching file reads.
    fn has_default_function(&mut self, source: &str, address: u64) -> bool {
        let text = self
            .texts
            .entry(source.to_string())
            .or_insert_with(|| std::fs::read_to_string(self.engine_dir.join(source)).ok());
        text.as_deref()
            .is_some_and(|src| default_source_has_function(src, address))
    }

    /// Hash of `source`, `None` when its `.cpp` is missing. With `remember`, a freshly computed
    /// hash is stored for the next refresh.
    pub(super) fn hash(&mut self, source: &str, remember: bool) -> StorageResult<Option<[u8; 32]>> {
        if let Some(known) = self.known.get(source) {
            return Ok(*known);
        }
        let hash = match self.remembered.get(source) {
            Some(cached) if self.tree.unchanged(&cached.deps) => Some(cached.hash),
            _ => match hash_with_files(&self.engine_dir, source) {
                Some((hash, files)) => {
                    let deps: Vec<FileStat> = files
                        .into_iter()
                        .filter_map(|rel| {
                            let (size, mtime) = *self.tree.files.get(&rel)?;
                            Some((rel, size, mtime))
                        })
                        .collect();
                    if remember {
                        self.db.cache_state().put_source_hash(
                            &self.engine_key,
                            source,
                            &CachedSourceHash { deps, hash },
                        )?;
                    }
                    Some(hash)
                }
                None => None,
            },
        };
        self.known.insert(source.to_string(), hash);
        Ok(hash)
    }
}

/// The rows the log gives a checkout.
pub(super) struct Derived {
    pub(super) docs: BTreeMap<(String, String), UnitDoc>,
    pub(super) stale: Vec<StaleFunction>,
    claims: Vec<ClaimRecord>,
    waivers: Vec<WaiverRecord>,
}

pub(super) fn derive(
    db: &Database,
    hasher: &mut Hasher<'_>,
    remember: bool,
) -> StorageResult<Derived> {
    let log = db.oplog();
    let mut docs: BTreeMap<(String, String), UnitDoc> = BTreeMap::new();
    for class in log.classes()? {
        docs.insert(
            (class.area.clone(), class.stem.clone()),
            UnitDoc {
                area: class.area,
                stem: class.stem,
                class_name: class.class,
                rows: Vec::new(),
            },
        );
    }
    let mut history: HashMap<u64, Vec<([u8; 32], LogVerdict)>> = HashMap::new();
    for (address, hash, verdict) in log.verdicts()? {
        history.entry(address).or_default().push((hash, verdict));
    }
    let waivers = log_waiver_records(db)?;
    let waived: HashMap<(String, u64), Vec<u64>> = waivers
        .iter()
        .map(|w| ((w.unit.clone(), w.address), w.instructions.clone()))
        .collect();
    let mut stale = Vec::new();
    for function in log.functions()? {
        let verdicts = history.remove(&function.address).unwrap_or_default();
        let (verdict, state) = match verdicts.last() {
            None => (open_verdict(), FunctionState::Open),
            Some((_, latest)) => {
                let local = hasher.hash(&latest.source, remember)?;
                let current = local.and_then(|hash| {
                    verdicts
                        .iter()
                        .rev()
                        .find(|(h, _)| *h == hash)
                        .map(|(_, v)| v.clone())
                });
                match current {
                    Some(verdict) => {
                        let state = FunctionState::parse(&verdict.state)?;
                        (verdict, state)
                    }
                    None => {
                        let mut earlier_match = None;
                        for (h, v) in verdicts.iter().rev() {
                            if v.source.is_empty() || v.source == latest.source {
                                continue;
                            }
                            if hasher.hash(&v.source, remember)? == Some(*h) {
                                earlier_match = Some(v.clone());
                                break;
                            }
                        }
                        if let Some(verdict) = earlier_match {
                            let state = FunctionState::parse(&verdict.state)?;
                            (verdict, state)
                        } else {
                            let default_source =
                                format!("src/{}/{}.cpp", function.area, function.stem);
                            let source_absent = !latest.source.is_empty()
                                && (local.is_none()
                                    || (latest.source == default_source
                                        && !hasher.has_default_function(
                                            &latest.source,
                                            function.address,
                                        )));
                            if source_absent {
                                (open_verdict(), FunctionState::Open)
                            } else {
                                stale.push(StaleFunction {
                                    area: function.area.clone(),
                                    stem: function.stem.clone(),
                                    address: function.address,
                                    bytes: function.bytes,
                                });
                                let last = FunctionState::parse(&latest.state)?;
                                let state = if last.is_done() {
                                    FunctionState::Review
                                } else {
                                    last
                                };
                                (latest.clone(), state)
                            }
                        }
                    }
                }
            }
        };
        let key = unit_key(&function.area, &function.stem);
        let Some(doc) = docs.get_mut(&(function.area.clone(), function.stem.clone())) else {
            continue;
        };
        doc.rows.push(FunctionRow {
            address: function.address,
            bytes: function.bytes,
            state,
            source: verdict.source,
            symbol: verdict.symbol,
            flags: verdict.flags,
            waiver: waived
                .get(&(key, function.address))
                .cloned()
                .unwrap_or_default(),
            updated_at: 0,
        });
    }
    let mut claims: Vec<ClaimRecord> = log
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
        .collect();
    sort_claims(&mut claims);
    Ok(Derived {
        docs,
        stale,
        claims,
        waivers,
    })
}

fn sort_claims(claims: &mut [ClaimRecord]) {
    claims.sort_by(|a, b| {
        (&a.owner, &a.area, a.min_bytes, a.max_bytes).cmp(&(
            &b.owner,
            &b.area,
            b.min_bytes,
            b.max_bytes,
        ))
    });
}

fn sort_waivers(records: &mut [WaiverRecord]) {
    records.sort_by(|a, b| (a.address, &a.unit).cmp(&(b.address, &b.unit)));
}

/// Waivers in the log as `waivers` rows; the date is the signing clock's UTC day.
pub(super) fn log_waiver_records(db: &Database) -> StorageResult<Vec<WaiverRecord>> {
    let mut out: Vec<WaiverRecord> = db
        .oplog()
        .waivers()?
        .into_iter()
        .map(|w| WaiverRecord {
            address: w.address,
            unit: w.unit,
            instructions: w.instructions,
            signer: w.signer,
            date: chrono::DateTime::from_timestamp_millis(w.signed.millis() as i64)
                .map(|t| t.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            reason: w.reason,
        })
        .collect();
    sort_waivers(&mut out);
    Ok(out)
}

fn same_rows(a: &[FunctionRow], b: &[FunctionRow]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            (
                x.address, x.bytes, x.state, &x.source, &x.symbol, &x.flags, &x.waiver,
            ) == (
                y.address, y.bytes, y.state, &y.source, &y.symbol, &y.flags, &y.waiver,
            )
        })
}

pub(super) fn same_verdict(a: &FunctionRow, b: &FunctionRow) -> bool {
    (a.bytes, a.state, &a.source, &a.symbol, &a.flags)
        == (b.bytes, b.state, &b.source, &b.symbol, &b.flags)
}

/// True when the checkout's cached rows were built from the current log and sources.
pub fn is_current(db: &Database, worktree: &str, root: &Path) -> StorageResult<bool> {
    let Some((log_stamp, tree_stamp)) = db.cache_state().stamps(worktree)? else {
        return Ok(false);
    };
    if log_stamp != db.oplog().stamp()? {
        return Ok(false);
    }
    let engine_dir = workspace::resolve_path(&workspace::engine_dir(root));
    Ok(tree_stamp == SourceTree::scan(&engine_dir).stamp())
}

/// Rewrites the checkout's cached rows that differ from the log at its current sources. Classes
/// with unrecorded edits (`dirty_export`) are left alone.
pub fn refresh(db: &Database, worktree: &str, root: &Path) -> StorageResult<RefreshSummary> {
    db.with_transaction(|db| {
        let previous = db.cache_state().stamps(worktree)?;
        let log_stamp = db.oplog().stamp()?;
        let engine_dir = workspace::resolve_path(&workspace::engine_dir(root));
        let tree = SourceTree::scan(&engine_dir);
        // A file added or removed can change what an include resolves to, so remembered hashes
        // count only while the set of files is the one they were computed with.
        let trust = previous
            .as_ref()
            .is_some_and(|(_, stamp)| stamp.split(':').next() == Some(tree.paths_digest.as_str()));
        let mut hasher = Hasher::with_tree(db, engine_dir, tree, trust)?;
        let derived = derive(db, &mut hasher, true)?;
        let tree_stamp = hasher.tree.stamp();
        let mut summary = RefreshSummary::default();

        let dirty: BTreeSet<(String, String)> =
            db.units().list_dirty(worktree)?.into_iter().collect();
        let cached: BTreeMap<(String, String), UnitDoc> = db
            .units()
            .load_all_docs(worktree, None)?
            .into_iter()
            .map(|doc| ((doc.area.clone(), doc.stem.clone()), doc))
            .collect();
        let now = super::unix_now();
        for (key, doc) in &derived.docs {
            if dirty.contains(key) {
                continue;
            }
            let current = cached.get(key).is_some_and(|old| {
                old.class_name == doc.class_name && same_rows(&old.rows, &doc.rows)
            });
            if !current {
                db.units().upsert_doc(worktree, doc, false, now)?;
                summary.units_written += 1;
            }
        }
        for key in cached.keys() {
            if !derived.docs.contains_key(key) && !dirty.contains(key) {
                db.units().delete(worktree, &key.0, &key.1)?;
                summary.units_deleted += 1;
            }
        }

        let mut claims = db.claims().list(worktree)?;
        sort_claims(&mut claims);
        if claims != derived.claims {
            db.claims().replace(worktree, &derived.claims)?;
            summary.claims_written = true;
        }
        let mut waivers = db.waivers().list(worktree)?;
        sort_waivers(&mut waivers);
        if waivers != derived.waivers {
            db.waivers().replace(worktree, &derived.waivers)?;
            summary.waivers_written = true;
        }
        db.cache_state()
            .set_stamps(worktree, &log_stamp, &tree_stamp)?;
        Ok(summary)
    })
}

/// Functions whose checked-out source has no verdict in the log, for `rebyte status`.
pub fn stale_functions(root: &Path) -> Result<Vec<StaleFunction>, Error> {
    let (db, _) = super::open_ro_fresh(root)?;
    let mut hasher = Hasher::new(&db, root, true)?;
    Ok(derive(&db, &mut hasher, false)?.stale)
}
