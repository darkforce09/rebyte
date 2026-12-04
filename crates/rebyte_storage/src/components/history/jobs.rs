//! Scoped handle (`Jobs`) for permanent history operations on the `jobs` table.
//!
//! Rows in this table are NEVER deleted when a worktree is removed and NEVER dropped on
//! schema version upgrades.

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::core::Database;
use crate::error::{Error, Result};

/// Allowed job states matching `jobs.state CHECK (...)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobState {
    Queued,
    Running,
    Paused,
    Cancelled,
    Done,
}

impl JobState {
    /// Returns the canonical lowercase string stored in `jobs.state`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Cancelled => "cancelled",
            Self::Done => "done",
        }
    }

    /// Parses a stored `jobs.state` string into a [`JobState`].
    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "queued" => Ok(Self::Queued),
            "running" => Ok(Self::Running),
            "paused" => Ok(Self::Paused),
            "cancelled" => Ok(Self::Cancelled),
            "done" => Ok(Self::Done),
            other => Err(Error::InvalidArgument(format!(
                "unknown job state `{other}`"
            ))),
        }
    }
}

/// Input parameters for enqueueing a new persistent job (`jobs`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewJob {
    pub worktree: String,
    pub checkout_path: String,
    pub kind: String,
    pub state: JobState,
    pub params_json: String,
    pub created_at: i64,
    pub app_pid: Option<i64>,
}

/// Active non-terminal job counts from `jobs` (`queued`, `running`, `paused`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ActiveJobCounts {
    pub queued: usize,
    pub running: usize,
    pub paused: usize,
}

/// Stored row from `jobs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobRecord {
    pub id: i64,
    pub worktree: String,
    pub checkout_path: String,
    pub kind: String,
    pub state: JobState,
    pub params_json: String,
    pub created_at: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
    pub app_pid: Option<i64>,
    pub exit_code: Option<i64>,
    pub summary: String,
    pub error_text: String,
    /// SHA-256 of the `rebyte` binary that last started the job.
    pub build_id: Option<String>,
}

const SELECT_JOB_BY_ID_SQL: &str = "\
SELECT id, worktree, checkout_path, kind, state, params_json,
       created_at, started_at, finished_at, app_pid, exit_code,
       summary, error_text, build_id
FROM telemetry.jobs WHERE id = ?1";

const SELECT_JOBS_BOTH_SQL: &str = "\
SELECT id, worktree, checkout_path, kind, state, params_json,
       created_at, started_at, finished_at, app_pid, exit_code,
       summary, error_text, build_id
FROM telemetry.jobs WHERE worktree = ?1 AND state = ?2 ORDER BY id ASC";

const SELECT_JOBS_WORKTREE_SQL: &str = "\
SELECT id, worktree, checkout_path, kind, state, params_json,
       created_at, started_at, finished_at, app_pid, exit_code,
       summary, error_text, build_id
FROM telemetry.jobs WHERE worktree = ?1 ORDER BY id ASC";

const SELECT_JOBS_STATE_SQL: &str = "\
SELECT id, worktree, checkout_path, kind, state, params_json,
       created_at, started_at, finished_at, app_pid, exit_code,
       summary, error_text, build_id
FROM telemetry.jobs WHERE state = ?1 ORDER BY id ASC";

const SELECT_JOBS_ALL_SQL: &str = "\
SELECT id, worktree, checkout_path, kind, state, params_json,
       created_at, started_at, finished_at, app_pid, exit_code,
       summary, error_text, build_id
FROM telemetry.jobs ORDER BY id ASC";

const SELECT_JOBS_ACTIVE_SQL: &str = "\
SELECT id, worktree, checkout_path, kind, state, params_json,
       created_at, started_at, finished_at, app_pid, exit_code,
       summary, error_text, build_id
FROM telemetry.jobs
WHERE state IN ('queued', 'running', 'paused')
ORDER BY id ASC";

const SELECT_JOBS_ACTIVE_WORKTREE_SQL: &str = "\
SELECT id, worktree, checkout_path, kind, state, params_json,
       created_at, started_at, finished_at, app_pid, exit_code,
       summary, error_text, build_id
FROM telemetry.jobs
WHERE worktree = ?1 AND state IN ('queued', 'running', 'paused')
ORDER BY id ASC";

const SELECT_JOBS_RECENT_TERMINAL_SQL: &str = "\
SELECT id, worktree, checkout_path, kind, state, params_json,
       created_at, started_at, finished_at, app_pid, exit_code,
       summary, error_text, build_id
FROM telemetry.jobs
WHERE state IN ('done', 'cancelled')
ORDER BY id DESC
LIMIT ?1";

const SELECT_JOBS_RECENT_TERMINAL_WORKTREE_SQL: &str = "\
SELECT id, worktree, checkout_path, kind, state, params_json,
       created_at, started_at, finished_at, app_pid, exit_code,
       summary, error_text, build_id
FROM (
    SELECT * FROM (
        SELECT id, worktree, checkout_path, kind, state, params_json,
               created_at, started_at, finished_at, app_pid, exit_code,
               summary, error_text, build_id
        FROM telemetry.jobs
        WHERE worktree = ?1 AND state = 'done'
        ORDER BY id DESC
        LIMIT ?2
    )
    UNION ALL
    SELECT * FROM (
        SELECT id, worktree, checkout_path, kind, state, params_json,
               created_at, started_at, finished_at, app_pid, exit_code,
               summary, error_text, build_id
        FROM telemetry.jobs
        WHERE worktree = ?1 AND state = 'cancelled'
        ORDER BY id DESC
        LIMIT ?2
    )
)
ORDER BY id DESC
LIMIT ?2";

/// Scoped handle for permanent persistent job history in `telemetry.jobs`.
#[derive(Clone, Copy)]
pub struct Jobs<'a> {
    db: &'a Database,
}

impl<'a> Jobs<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Inserts a new job row and returns its autoincrement `id`.
    pub fn insert(&self, job: &NewJob) -> Result<i64> {
        let mut stmt = self.db.conn.prepare_cached(
            "INSERT INTO telemetry.jobs (worktree, checkout_path, kind, state, params_json, created_at, app_pid)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?;
        stmt.execute(params![
            job.worktree,
            job.checkout_path,
            job.kind,
            job.state.as_str(),
            job.params_json,
            job.created_at,
            job.app_pid,
        ])?;
        Ok(self.db.conn.last_insert_rowid())
    }

    /// Fetches one job by `id`.
    pub fn get(&self, id: i64) -> Result<Option<JobRecord>> {
        let mut stmt = self.db.conn.prepare_cached(SELECT_JOB_BY_ID_SQL)?;
        stmt.query_row(params![id], row_to_job)
            .optional()
            .map_err(Error::from)
    }

    /// Lists jobs filtered optionally by `worktree` and/or `state`, ordered by `id ASC`.
    pub fn list(&self, worktree: Option<&str>, state: Option<JobState>) -> Result<Vec<JobRecord>> {
        match (worktree, state) {
            (Some(wt), Some(st)) => {
                let mut stmt = self.db.conn.prepare_cached(SELECT_JOBS_BOTH_SQL)?;
                collect_jobs(stmt.query(params![wt, st.as_str()])?)
            }
            (Some(wt), None) => {
                let mut stmt = self.db.conn.prepare_cached(SELECT_JOBS_WORKTREE_SQL)?;
                collect_jobs(stmt.query(params![wt])?)
            }
            (None, Some(st)) => {
                let mut stmt = self.db.conn.prepare_cached(SELECT_JOBS_STATE_SQL)?;
                collect_jobs(stmt.query(params![st.as_str()])?)
            }
            (None, None) => {
                let mut stmt = self.db.conn.prepare_cached(SELECT_JOBS_ALL_SQL)?;
                collect_jobs(stmt.query([])?)
            }
        }
    }

    /// Replaces the parameters of paused job `id`; `false` when it is not paused.
    pub fn set_paused_params(&self, id: i64, params_json: &str) -> Result<bool> {
        let mut stmt = self.db.conn.prepare_cached(
            "UPDATE telemetry.jobs SET params_json = ?2 WHERE id = ?1 AND state = 'paused'",
        )?;
        Ok(stmt.execute(params![id, params_json])? > 0)
    }

    /// Transitions a job's state and optional lifecycle metadata.
    #[allow(clippy::too_many_arguments)]
    pub fn update_state(
        &self,
        id: i64,
        state: JobState,
        started_at: Option<i64>,
        finished_at: Option<i64>,
        app_pid: Option<i64>,
        exit_code: Option<i64>,
        summary: Option<&str>,
        error_text: Option<&str>,
    ) -> Result<bool> {
        let mut stmt = self.db.conn.prepare_cached(
            "UPDATE telemetry.jobs
             SET state       = ?2,
                 started_at  = COALESCE(?3, started_at),
                 finished_at = COALESCE(?4, finished_at),
                 app_pid     = COALESCE(?5, app_pid),
                 exit_code   = COALESCE(?6, exit_code),
                 summary     = COALESCE(?7, summary),
                 error_text  = COALESCE(?8, error_text)
             WHERE id = ?1",
        )?;
        let changed = stmt.execute(params![
            id,
            state.as_str(),
            started_at,
            finished_at,
            app_pid,
            exit_code,
            summary,
            error_text,
        ])?;
        Ok(changed > 0)
    }

    /// Conditionally transitions a job's state only if its current state equals `expected`.
    /// Returns `true` when the row matched `expected` and was updated.
    #[allow(clippy::too_many_arguments)]
    pub fn transition_from(
        &self,
        id: i64,
        expected: JobState,
        next: JobState,
        started_at: Option<i64>,
        finished_at: Option<i64>,
        app_pid: Option<i64>,
        exit_code: Option<i64>,
        summary: Option<&str>,
        error_text: Option<&str>,
    ) -> Result<bool> {
        let mut stmt = self.db.conn.prepare_cached(
            "UPDATE telemetry.jobs
             SET state       = ?3,
                 started_at  = COALESCE(?4, started_at),
                 finished_at = COALESCE(?5, finished_at),
                 app_pid     = COALESCE(?6, app_pid),
                 exit_code   = COALESCE(?7, exit_code),
                 summary     = COALESCE(?8, summary),
                 error_text  = COALESCE(?9, error_text)
             WHERE id = ?1 AND state = ?2",
        )?;
        let changed = stmt.execute(params![
            id,
            expected.as_str(),
            next.as_str(),
            started_at,
            finished_at,
            app_pid,
            exit_code,
            summary,
            error_text,
        ])?;
        Ok(changed > 0)
    }

    /// Counts non-terminal jobs (`queued`, `running`, `paused`) using `idx_jobs_active` without
    /// reading `params_json` or terminal history rows.
    pub fn count_active(&self) -> Result<ActiveJobCounts> {
        let mut stmt = self.db.conn.prepare_cached(
            "SELECT state, COUNT(*) FROM telemetry.jobs
             WHERE state IN ('queued', 'running', 'paused')
             GROUP BY state",
        )?;
        let mut rows = stmt.query([])?;
        let mut counts = ActiveJobCounts::default();
        while let Some(r) = rows.next()? {
            let state: String = r.get(0)?;
            let n = usize::try_from(r.get::<_, i64>(1)?.max(0)).unwrap_or(0);
            match state.as_str() {
                "queued" => counts.queued = n,
                "running" => counts.running = n,
                "paused" => counts.paused = n,
                _ => {}
            }
        }
        Ok(counts)
    }

    /// Lists all active jobs (`queued`, `running`, `paused`, `id ASC`) followed by up to
    /// `recent_limit` most recent terminal jobs (`done`, `cancelled`, ordered `id ASC`),
    /// optionally filtered by `worktree`, without scanning old terminal history.
    pub fn list_active_and_recent(
        &self,
        worktree: Option<&str>,
        recent_limit: usize,
    ) -> Result<Vec<JobRecord>> {
        let mut active = match worktree {
            Some(wt) => {
                let mut stmt = self
                    .db
                    .conn
                    .prepare_cached(SELECT_JOBS_ACTIVE_WORKTREE_SQL)?;
                collect_jobs(stmt.query(params![wt])?)?
            }
            None => {
                let mut stmt = self.db.conn.prepare_cached(SELECT_JOBS_ACTIVE_SQL)?;
                collect_jobs(stmt.query([])?)?
            }
        };
        if recent_limit == 0 {
            return Ok(active);
        }
        let limit_i64 = i64::try_from(recent_limit).unwrap_or(i64::MAX);
        let mut recent = match worktree {
            Some(wt) => {
                let mut stmt = self
                    .db
                    .conn
                    .prepare_cached(SELECT_JOBS_RECENT_TERMINAL_WORKTREE_SQL)?;
                collect_jobs(stmt.query(params![wt, limit_i64])?)?
            }
            None => {
                let mut stmt = self
                    .db
                    .conn
                    .prepare_cached(SELECT_JOBS_RECENT_TERMINAL_SQL)?;
                collect_jobs(stmt.query(params![limit_i64])?)?
            }
        };
        recent.reverse();
        active.extend(recent);
        Ok(active)
    }

    /// Lists all non-terminal jobs (`queued`, `running`, `paused`), ordered by `id ASC`.
    pub fn list_active(&self) -> Result<Vec<JobRecord>> {
        let mut stmt = self.db.conn.prepare_cached(SELECT_JOBS_ACTIVE_SQL)?;
        collect_jobs(stmt.query([])?)
    }

    /// Stores the SHA-256 of the binary that starts running the job.
    pub fn set_build_id(&self, id: i64, build_id: &str) -> Result<()> {
        let mut stmt = self
            .db
            .conn
            .prepare_cached("UPDATE telemetry.jobs SET build_id = ?2 WHERE id = ?1")?;
        stmt.execute(params![id, build_id])?;
        Ok(())
    }

    /// Resumes a `paused` job back to `queued`, clearing prior crash/pause error metadata.
    pub fn reset_for_resume(&self, id: i64) -> Result<bool> {
        let mut stmt = self.db.conn.prepare_cached(
            "UPDATE telemetry.jobs
             SET state = 'queued',
                 started_at = NULL,
                 finished_at = NULL,
                 app_pid = NULL,
                 exit_code = NULL,
                 error_text = ''
             WHERE id = ?1 AND state = 'paused'",
        )?;
        let changed = stmt.execute(params![id])?;
        Ok(changed > 0)
    }

    /// Startup crash reconciliation: atomically transitions every `running` job whose `app_pid`
    /// does not match `current_app_pid` to `paused` with `"interrupted by app crash (pid <old>)"`
    /// in a single `UPDATE ... RETURNING id` statement.
    pub fn reconcile_crashed(&self, current_app_pid: i64) -> Result<Vec<i64>> {
        let mut stmt = self.db.conn.prepare_cached(
            "UPDATE telemetry.jobs
             SET state = 'paused',
                 error_text = CASE
                     WHEN app_pid IS NOT NULL THEN 'interrupted by app crash (pid ' || app_pid || ')'
                     ELSE 'interrupted by app crash (pid unknown)'
                 END
             WHERE state = 'running' AND (app_pid IS NULL OR app_pid != ?1)
             RETURNING id",
        )?;
        let mut rows = stmt.query(params![current_app_pid])?;
        let mut ids = Vec::new();
        while let Some(r) = rows.next()? {
            ids.push(r.get(0)?);
        }
        ids.sort_unstable();
        Ok(ids)
    }
}

fn collect_jobs(mut rows: rusqlite::Rows<'_>) -> Result<Vec<JobRecord>> {
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        out.push(row_to_job(r)?);
    }
    Ok(out)
}

fn row_to_job(r: &rusqlite::Row<'_>) -> rusqlite::Result<JobRecord> {
    let state_raw = r.get_ref(4)?.as_str().map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Text, Box::new(e))
    })?;
    let state = JobState::parse(state_raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Text, Box::new(e))
    })?;
    Ok(JobRecord {
        id: r.get(0)?,
        worktree: r.get(1)?,
        checkout_path: r.get(2)?,
        kind: r.get(3)?,
        state,
        params_json: r.get(5)?,
        created_at: r.get(6)?,
        started_at: r.get(7)?,
        finished_at: r.get(8)?,
        app_pid: r.get(9)?,
        exit_code: r.get(10)?,
        summary: r.get(11)?,
        error_text: r.get(12)?,
        build_id: r.get(13)?,
    })
}
