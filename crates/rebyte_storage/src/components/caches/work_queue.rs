//! Scoped handle for the strictly ephemeral `cache.work_queue` table (global call-graph
//! readiness, Tarjan SCC grouping, difficulty ranking, and same-class worker batch leases).
//!
//! Leases and heartbeats live ONLY in disposable `cache.db` and are NEVER written to the
//! permanent signed `state.db::ops` operation log.

use rusqlite::{OptionalExtension, params};

use crate::core::database::Database;
use crate::error::{Result, from_sql_u64, to_sql_i64};

/// One function row in the ephemeral `cache.work_queue` table.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkQueueRow {
    pub worktree: String,
    pub address: u64,
    pub area: String,
    pub stem: String,
    pub bytes: u64,
    pub state: String,
    pub scc_id: u32,
    pub scc_size: u32,
    pub graph_level: u32,
    pub unfinished_deps: u32,
    pub unblocks_count: u32,
    pub difficulty: f64,
    pub priority_rank: f64,
    pub lease_owner: Option<String>,
    pub lease_batch_key: Option<String>,
    pub lease_expires_at: Option<i64>,
    pub park_reason: String,
    pub generator_digest: String,
    pub checker_digest: String,
    pub requeue_reason: String,
}

/// Aggregated statistics for one topological level of the condensed call-graph DAG.
#[derive(Debug, Clone, PartialEq)]
pub struct GraphLevelSummary {
    pub graph_level: u32,
    pub total: u64,
    pub ready: u64,
    pub blocked: u64,
    pub scc_cycle_members: u64,
    pub avg_difficulty: f64,
}

/// Scoped handle for ephemeral `cache.work_queue` operations.
#[derive(Clone, Copy)]
pub struct WorkQueue<'a> {
    db: &'a Database,
}

impl<'a> WorkQueue<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Replaces every queued row for `worktree` atomically inside a transaction, preserving any
    /// still-unexpired ephemeral leases on addresses that remain in `rows`.
    pub fn replace_for_worktree(&self, worktree: &str, rows: &[WorkQueueRow]) -> Result<usize> {
        type LeaseState = (Option<String>, Option<String>, Option<i64>);
        self.db.with_transaction(|db| {
            let mut active_leases: std::collections::HashMap<u64, LeaseState> =
                std::collections::HashMap::new();
            {
                let mut sel = db.conn.prepare_cached(
                    "SELECT address, lease_owner, lease_batch_key, lease_expires_at
                     FROM cache.work_queue
                     WHERE worktree = ?1 AND lease_owner IS NOT NULL",
                )?;
                let mut q = sel.query(params![worktree])?;
                while let Some(r) = q.next()? {
                    let addr = from_sql_u64(r.get(0)?, "work_queue.address")?;
                    active_leases.insert(addr, (r.get(1)?, r.get(2)?, r.get(3)?));
                }
            }

            db.conn.execute(
                "DELETE FROM cache.work_queue WHERE worktree = ?1",
                params![worktree],
            )?;

            let mut ins = db.conn.prepare_cached(
                "INSERT INTO cache.work_queue (
                    worktree, address, area, stem, bytes, state, scc_id, scc_size, graph_level,
                    unfinished_deps, unblocks_count, difficulty, priority_rank,
                    lease_owner, lease_batch_key, lease_expires_at, park_reason,
                    generator_digest, checker_digest, requeue_reason
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9,
                    ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17,
                    ?18, ?19, ?20
                 )",
            )?;

            for row in rows {
                let (owner, batch_key, expires) = if row.lease_owner.is_some() {
                    (
                        row.lease_owner.as_deref(),
                        row.lease_batch_key.as_deref(),
                        row.lease_expires_at,
                    )
                } else if let Some((o, b, e)) = active_leases.get(&row.address) {
                    (o.as_deref(), b.as_deref(), *e)
                } else {
                    (None, None, None)
                };
                ins.execute(params![
                    worktree,
                    to_sql_i64(row.address, "work_queue.address")?,
                    row.area,
                    row.stem,
                    to_sql_i64(row.bytes, "work_queue.bytes")?,
                    row.state,
                    i64::from(row.scc_id),
                    i64::from(row.scc_size),
                    i64::from(row.graph_level),
                    i64::from(row.unfinished_deps),
                    i64::from(row.unblocks_count),
                    row.difficulty,
                    row.priority_rank,
                    owner,
                    batch_key,
                    expires,
                    row.park_reason,
                    row.generator_digest,
                    row.checker_digest,
                    row.requeue_reason,
                ])?;
            }
            Ok(rows.len())
        })
    }

    /// Atomically claims an ephemeral same-class batch (`1..=max_batch` ready functions from the
    /// highest-priority unleased unit) for `owner` until `now_epoch + ttl_secs`.
    ///
    /// Never writes to `state.db::ops`.
    #[allow(clippy::too_many_arguments)]
    pub fn claim_batch(
        &self,
        worktree: &str,
        owner: &str,
        max_batch: usize,
        ttl_secs: i64,
        now_epoch: i64,
        min_bytes: u64,
        max_bytes: u64,
        area_filter: Option<&str>,
    ) -> Result<Vec<WorkQueueRow>> {
        if max_batch == 0 {
            return Ok(Vec::new());
        }
        let min_sql = to_sql_i64(min_bytes, "work_queue.min_bytes")?;
        let max_sql = to_sql_i64(max_bytes.min(i64::MAX as u64), "work_queue.max_bytes")?;
        let expires_at = now_epoch.saturating_add(ttl_secs.max(1));

        self.db.with_transaction(|db| {
            // 1. Pick the single highest-priority ready, unleased (or expired-lease) function.
            let seed: Option<(String, String)> = db
                .conn
                .query_row(
                    "SELECT area, stem FROM cache.work_queue
                     WHERE worktree = ?1
                       AND state = 'open'
                       AND unfinished_deps = 0
                       AND bytes >= ?2 AND bytes < ?3
                       AND (?4 IS NULL OR area = ?4)
                       AND (lease_expires_at IS NULL OR lease_expires_at <= ?5)
                     ORDER BY priority_rank DESC, address ASC
                     LIMIT 1",
                    params![worktree, min_sql, max_sql, area_filter, now_epoch],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let Some((area, stem)) = seed else {
                return Ok(Vec::new());
            };
            let batch_key = format!("{area}/{stem}");

            // 2. Select up to `max_batch` ready unleased functions from that same class/unit.
            let mut sel = db.conn.prepare_cached(
                "SELECT worktree, address, area, stem, bytes, state, scc_id, scc_size,
                        graph_level, unfinished_deps, unblocks_count, difficulty, priority_rank,
                        lease_owner, lease_batch_key, lease_expires_at, park_reason,
                    generator_digest, checker_digest, requeue_reason
                 FROM cache.work_queue
                 WHERE worktree = ?1
                   AND area = ?2 AND stem = ?3
                   AND state = 'open'
                   AND unfinished_deps = 0
                   AND bytes >= ?4 AND bytes < ?5
                   AND (lease_expires_at IS NULL OR lease_expires_at <= ?6)
                 ORDER BY scc_size DESC, scc_id ASC, priority_rank DESC, address ASC
                 LIMIT ?7",
            )?;
            let mut rows = sel.query(params![
                worktree,
                area,
                stem,
                min_sql,
                max_sql,
                now_epoch,
                max_batch as i64,
            ])?;
            let mut claimed = Vec::new();
            while let Some(r) = rows.next()? {
                let mut item = row_to_work_queue(r)??;
                item.lease_owner = Some(owner.to_string());
                item.lease_batch_key = Some(batch_key.clone());
                item.lease_expires_at = Some(expires_at);
                claimed.push(item);
            }
            drop(rows);

            let mut upd = db.conn.prepare_cached(
                "UPDATE cache.work_queue
                 SET lease_owner = ?3, lease_batch_key = ?4, lease_expires_at = ?5
                 WHERE worktree = ?1 AND address = ?2",
            )?;
            for item in &claimed {
                upd.execute(params![
                    worktree,
                    to_sql_i64(item.address, "work_queue.address")?,
                    owner,
                    batch_key,
                    expires_at,
                ])?;
            }
            Ok(claimed)
        })
    }

    /// Extends ephemeral heartbeat leases for `(worktree, owner, batch_key)`.
    pub fn renew_batch(
        &self,
        worktree: &str,
        owner: &str,
        batch_key: &str,
        ttl_secs: i64,
        now_epoch: i64,
    ) -> Result<usize> {
        let expires_at = now_epoch.saturating_add(ttl_secs.max(1));
        let updated = self.db.conn.execute(
            "UPDATE cache.work_queue
             SET lease_expires_at = ?4
             WHERE worktree = ?1 AND lease_owner = ?2 AND lease_batch_key = ?3",
            params![worktree, owner, batch_key, expires_at],
        )?;
        Ok(updated)
    }

    /// Releases ephemeral leases held by `(worktree, owner, batch_key)`.
    pub fn release_batch(&self, worktree: &str, owner: &str, batch_key: &str) -> Result<usize> {
        let updated = self.db.conn.execute(
            "UPDATE cache.work_queue
             SET lease_owner = NULL, lease_batch_key = NULL, lease_expires_at = NULL
             WHERE worktree = ?1 AND lease_owner = ?2 AND lease_batch_key = ?3",
            params![worktree, owner, batch_key],
        )?;
        Ok(updated)
    }

    /// Lists top ready (`unfinished_deps == 0`) functions ordered by `priority_rank DESC`.
    pub fn ready_list(
        &self,
        worktree: &str,
        limit: usize,
        area: Option<&str>,
        min_bytes: Option<u64>,
        max_bytes: Option<u64>,
    ) -> Result<Vec<WorkQueueRow>> {
        let min_sql = to_sql_i64(min_bytes.unwrap_or(0), "work_queue.min_bytes")?;
        let max_sql = to_sql_i64(
            max_bytes.unwrap_or(u64::MAX).min(i64::MAX as u64),
            "work_queue.max_bytes",
        )?;
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT worktree, address, area, stem, bytes, state, scc_id, scc_size,
                    graph_level, unfinished_deps, unblocks_count, difficulty, priority_rank,
                    lease_owner, lease_batch_key, lease_expires_at, park_reason,
                    generator_digest, checker_digest, requeue_reason
             FROM cache.work_queue
             WHERE worktree = ?1
               AND unfinished_deps = 0
               AND bytes >= ?2 AND bytes < ?3
               AND (?4 IS NULL OR area = ?4)
             ORDER BY priority_rank DESC, address ASC
             LIMIT ?5",
        )?;
        let mut rows = stmt.query(params![worktree, min_sql, max_sql, area, limit as i64])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(row_to_work_queue(r)??);
        }
        Ok(out)
    }

    /// Returns per-level counts across the condensed call-graph DAG for `worktree`.
    pub fn level_summary(&self, worktree: &str) -> Result<Vec<GraphLevelSummary>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT graph_level,
                    COUNT(*) AS total,
                    SUM(CASE WHEN unfinished_deps = 0 THEN 1 ELSE 0 END) AS ready,
                    SUM(CASE WHEN unfinished_deps > 0 THEN 1 ELSE 0 END) AS blocked,
                    SUM(CASE WHEN scc_size > 1 THEN 1 ELSE 0 END) AS scc_cycles,
                    AVG(difficulty) AS avg_diff
             FROM cache.work_queue
             WHERE worktree = ?1
             GROUP BY graph_level
             ORDER BY graph_level ASC",
        )?;
        let mut rows = stmt.query(params![worktree])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(GraphLevelSummary {
                graph_level: from_sql_u64(r.get(0)?, "work_queue.graph_level")? as u32,
                total: from_sql_u64(r.get(1)?, "work_queue.total")?,
                ready: from_sql_u64(r.get(2)?, "work_queue.ready")?,
                blocked: from_sql_u64(r.get(3)?, "work_queue.blocked")?,
                scc_cycle_members: from_sql_u64(r.get(4)?, "work_queue.scc_cycles")?,
                avg_difficulty: r.get::<_, Option<f64>>(5)?.unwrap_or(0.0),
            });
        }
        Ok(out)
    }

    /// Loads all members of one strongly connected component (`scc_id`) in `worktree`.
    pub fn scc_members(&self, worktree: &str, scc_id: u32) -> Result<Vec<WorkQueueRow>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT worktree, address, area, stem, bytes, state, scc_id, scc_size,
                    graph_level, unfinished_deps, unblocks_count, difficulty, priority_rank,
                    lease_owner, lease_batch_key, lease_expires_at, park_reason,
                    generator_digest, checker_digest, requeue_reason
             FROM cache.work_queue
             WHERE worktree = ?1 AND scc_id = ?2
             ORDER BY priority_rank DESC, address ASC",
        )?;
        let mut rows = stmt.query(params![worktree, i64::from(scc_id)])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(row_to_work_queue(r)??);
        }
        Ok(out)
    }

    /// Loads every `work_queue` row for `worktree`.
    pub fn all_for_worktree(&self, worktree: &str) -> Result<Vec<WorkQueueRow>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT worktree, address, area, stem, bytes, state, scc_id, scc_size,
                    graph_level, unfinished_deps, unblocks_count, difficulty, priority_rank,
                    lease_owner, lease_batch_key, lease_expires_at, park_reason,
                    generator_digest, checker_digest, requeue_reason
             FROM cache.work_queue
             WHERE worktree = ?1
             ORDER BY priority_rank DESC, address ASC",
        )?;
        let mut rows = stmt.query(params![worktree])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(row_to_work_queue(r)??);
        }
        Ok(out)
    }

    /// Lists rows flagged for automatic re-evaluation after a `checker_digest` or
    /// `generator_digest` bump (`requeue_reason != ''`).
    pub fn list_requeued(
        &self,
        worktree: &str,
        kind: Option<&str>,
        area: Option<&str>,
        limit: usize,
    ) -> Result<Vec<WorkQueueRow>> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT worktree, address, area, stem, bytes, state, scc_id, scc_size,
                    graph_level, unfinished_deps, unblocks_count, difficulty, priority_rank,
                    lease_owner, lease_batch_key, lease_expires_at, park_reason,
                    generator_digest, checker_digest, requeue_reason
             FROM cache.work_queue
             WHERE worktree = ?1
               AND requeue_reason != ''
               AND (?2 IS NULL OR requeue_reason LIKE ?2)
               AND (?3 IS NULL OR area = ?3)
             ORDER BY priority_rank DESC, address ASC
             LIMIT ?4",
        )?;
        let pattern = kind.map(|k| format!("%{k}%"));
        let mut rows = stmt.query(params![
            worktree,
            pattern.as_deref(),
            area,
            limit.min(i64::MAX as usize) as i64
        ])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(row_to_work_queue(r)??);
        }
        Ok(out)
    }

    /// Counts queued functions for `worktree`.
    pub fn count(&self, worktree: &str) -> Result<usize> {
        let n: i64 = self.db.conn.query_row(
            "SELECT COUNT(*) FROM cache.work_queue WHERE worktree = ?1",
            params![worktree],
            |r| r.get(0),
        )?;
        Ok(n.max(0) as usize)
    }
}

fn row_to_work_queue(r: &rusqlite::Row<'_>) -> rusqlite::Result<Result<WorkQueueRow>> {
    let worktree: String = r.get(0)?;
    let address = r.get::<_, i64>(1)?;
    let area: String = r.get(2)?;
    let stem: String = r.get(3)?;
    let bytes = r.get::<_, i64>(4)?;
    let state: String = r.get(5)?;
    let scc_id = r.get::<_, i64>(6)?;
    let scc_size = r.get::<_, i64>(7)?;
    let graph_level = r.get::<_, i64>(8)?;
    let unfinished_deps = r.get::<_, i64>(9)?;
    let unblocks_count = r.get::<_, i64>(10)?;
    let difficulty: f64 = r.get(11)?;
    let priority_rank: f64 = r.get(12)?;
    let lease_owner: Option<String> = r.get(13)?;
    let lease_batch_key: Option<String> = r.get(14)?;
    let lease_expires_at: Option<i64> = r.get(15)?;
    let park_reason: String = r.get(16)?;
    let generator_digest: String = r.get(17)?;
    let checker_digest: String = r.get(18)?;
    let requeue_reason: String = r.get(19)?;
    Ok((|| {
        Ok(WorkQueueRow {
            worktree,
            address: from_sql_u64(address, "work_queue.address")?,
            area,
            stem,
            bytes: from_sql_u64(bytes, "work_queue.bytes")?,
            state,
            scc_id: from_sql_u64(scc_id, "work_queue.scc_id")? as u32,
            scc_size: from_sql_u64(scc_size, "work_queue.scc_size")? as u32,
            graph_level: from_sql_u64(graph_level, "work_queue.graph_level")? as u32,
            unfinished_deps: from_sql_u64(unfinished_deps, "work_queue.unfinished_deps")? as u32,
            unblocks_count: from_sql_u64(unblocks_count, "work_queue.unblocks_count")? as u32,
            difficulty,
            priority_rank,
            lease_owner,
            lease_batch_key,
            lease_expires_at,
            park_reason,
            generator_digest,
            checker_digest,
            requeue_reason,
        })
    })())
}
