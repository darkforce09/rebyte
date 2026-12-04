//! SQLite table and index DDL for the split runtime databases:
//! - `state.db` (`main` schema): metadata, worktree registry, and signed operation log (`oplog`).
//! - `telemetry.db` (`telemetry` schema): permanent local `jobs`, `calls`, and call traces.
//! - `cache.db` (`cache` schema): disposable, rebuildable checkout and workstation caches.

/// Metadata and registered worktrees stored in `state.db` (`main` schema).
pub(super) const STATE_META_DDL: &str = r#"
CREATE TABLE IF NOT EXISTS main.meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS main.worktrees (
    worktree      TEXT PRIMARY KEY,
    checkout_path TEXT NOT NULL,
    branch        TEXT NOT NULL DEFAULT '',
    git_head      TEXT NOT NULL DEFAULT '',
    registered_at INTEGER NOT NULL,
    last_seen_at  INTEGER NOT NULL
) WITHOUT ROWID;
"#;

/// Permanent local telemetry tables stored in `telemetry.db` (`telemetry` schema):
/// NEVER deleted on worktree removal; NEVER dropped on schema upgrades.
pub(super) const TELEMETRY_DDL: &str = r#"
CREATE TABLE IF NOT EXISTS telemetry.telemetry_meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS telemetry.jobs (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    worktree       TEXT NOT NULL,
    checkout_path  TEXT NOT NULL,
    kind           TEXT NOT NULL,
    state          TEXT NOT NULL
                   CHECK (state IN ('queued', 'running', 'paused', 'cancelled', 'done')),
    params_json    TEXT NOT NULL,
    created_at     INTEGER NOT NULL,
    started_at     INTEGER,
    finished_at    INTEGER,
    app_pid        INTEGER,
    exit_code      INTEGER,
    summary        TEXT NOT NULL DEFAULT '',
    error_text     TEXT NOT NULL DEFAULT '',
    build_id       TEXT
);
CREATE INDEX IF NOT EXISTS telemetry.idx_jobs_state    ON jobs(state, created_at);
CREATE INDEX IF NOT EXISTS telemetry.idx_jobs_worktree ON jobs(worktree, state);
CREATE INDEX IF NOT EXISTS telemetry.idx_jobs_active   ON jobs(id) WHERE state IN ('queued', 'running', 'paused');

CREATE TABLE IF NOT EXISTS telemetry.calls (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    logged_at          INTEGER NOT NULL DEFAULT 0,
    worktree           TEXT NOT NULL DEFAULT '',
    job_id             INTEGER,
    class              TEXT NOT NULL,
    address            INTEGER,
    address_text       TEXT NOT NULL DEFAULT '',
    bytes              INTEGER,
    level              TEXT NOT NULL,
    try_no             INTEGER,
    model              TEXT NOT NULL,
    input_tokens       INTEGER,
    output_tokens      INTEGER,
    cache_read_tokens  INTEGER,
    cache_write_tokens INTEGER,
    cost_usd           REAL,
    model_seconds      REAL,
    check_seconds      REAL,
    outcome            TEXT NOT NULL,
    identical_bytes    INTEGER,
    unit_bytes         INTEGER,
    runs               INTEGER,
    coverage           REAL,
    provider           TEXT,
    effort             TEXT,
    ladder             TEXT,
    step_index         INTEGER,
    run_seq            INTEGER,
    session_kind       TEXT,
    error_kind         TEXT,
    error_text         TEXT,
    thinking_tokens    INTEGER,
    prompt_chars       INTEGER,
    profile_hash       TEXT,
    prompt_hash        TEXT,
    checker_digest     TEXT,
    divergence_kind    TEXT,
    sample_index       INTEGER,
    accepted           INTEGER,
    context_providers_json TEXT,
    match_pct          REAL,
    difficulty         REAL,
    diff_summary_json  TEXT
);
CREATE INDEX IF NOT EXISTS telemetry.idx_calls_job           ON calls(job_id);
CREATE INDEX IF NOT EXISTS telemetry.idx_calls_addr_time     ON calls(address, logged_at DESC, id DESC);
CREATE INDEX IF NOT EXISTS telemetry.idx_calls_worktree_time ON calls(worktree, logged_at DESC, id DESC);

CREATE TABLE IF NOT EXISTS telemetry.trace_blobs (
    sha256 TEXT PRIMARY KEY,
    bytes  BLOB NOT NULL
);

CREATE TABLE IF NOT EXISTS telemetry.call_trace (
    call_id INTEGER NOT NULL,
    kind    TEXT NOT NULL,
    sha256  TEXT NOT NULL,
    PRIMARY KEY (call_id, kind)
);
CREATE INDEX IF NOT EXISTS telemetry.idx_call_trace_sha ON call_trace(sha256);
"#;

/// History v1 -> v2 additive columns on `telemetry.jobs` and `telemetry.calls`.
pub(super) const HISTORY_V2_COLUMNS_SQL: &str = r#"
ALTER TABLE telemetry.jobs  ADD COLUMN build_id        TEXT;
ALTER TABLE telemetry.calls ADD COLUMN provider        TEXT;
ALTER TABLE telemetry.calls ADD COLUMN effort          TEXT;
ALTER TABLE telemetry.calls ADD COLUMN ladder          TEXT;
ALTER TABLE telemetry.calls ADD COLUMN step_index      INTEGER;
ALTER TABLE telemetry.calls ADD COLUMN run_seq         INTEGER;
ALTER TABLE telemetry.calls ADD COLUMN session_kind    TEXT;
ALTER TABLE telemetry.calls ADD COLUMN error_kind      TEXT;
ALTER TABLE telemetry.calls ADD COLUMN error_text      TEXT;
ALTER TABLE telemetry.calls ADD COLUMN thinking_tokens INTEGER;
ALTER TABLE telemetry.calls ADD COLUMN prompt_chars    INTEGER;
ALTER TABLE telemetry.calls ADD COLUMN profile_hash    TEXT;
ALTER TABLE telemetry.calls ADD COLUMN prompt_hash     TEXT;
ALTER TABLE telemetry.calls ADD COLUMN checker_digest  TEXT;
ALTER TABLE telemetry.calls ADD COLUMN divergence_kind TEXT;
ALTER TABLE telemetry.calls ADD COLUMN sample_index    INTEGER;
ALTER TABLE telemetry.calls ADD COLUMN accepted        INTEGER;
"#;

/// History v2 -> v3 additive columns on `telemetry.calls` (context provider attribution,
/// function-match percentage, difficulty score, and classified diff summary).
pub(super) const HISTORY_V3_COLUMNS_SQL: &str = r#"
ALTER TABLE telemetry.calls ADD COLUMN context_providers_json TEXT;
ALTER TABLE telemetry.calls ADD COLUMN match_pct              REAL;
ALTER TABLE telemetry.calls ADD COLUMN difficulty             REAL;
ALTER TABLE telemetry.calls ADD COLUMN diff_summary_json      TEXT;
"#;

/// Disposable per-checkout log projections and shared workstation caches stored in `cache.db`
/// (`cache` schema): dropped and recreated cleanly when `rebuildable_schema_version` bumps or
/// when `cache.db` is deleted.
pub(super) const CACHE_DDL: &str = r#"
CREATE TABLE IF NOT EXISTS cache.cache_meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS cache.units (
    worktree     TEXT NOT NULL,
    area         TEXT NOT NULL,
    stem         TEXT NOT NULL,
    class_name   TEXT NOT NULL,
    dirty_export INTEGER NOT NULL DEFAULT 0,
    updated_at   INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (worktree, area, stem)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS cache.idx_units_dirty ON units(worktree, area, stem) WHERE dirty_export != 0;
CREATE INDEX IF NOT EXISTS cache.idx_units_class ON units(worktree, class_name);
CREATE INDEX IF NOT EXISTS cache.idx_units_stem  ON units(worktree, stem);

CREATE TABLE IF NOT EXISTS cache.functions (
    worktree    TEXT NOT NULL,
    address     INTEGER NOT NULL,
    area        TEXT NOT NULL,
    stem        TEXT NOT NULL,
    bytes       INTEGER NOT NULL,
    state       TEXT NOT NULL
                CHECK (state IN ('open', 'identical', 'equivalent', 'generated', 'library', 'review', 'parked')),
    source      TEXT NOT NULL DEFAULT '',
    symbol      TEXT NOT NULL DEFAULT '',
    flags       TEXT NOT NULL DEFAULT '',
    waiver_json TEXT NOT NULL DEFAULT '[]',
    updated_at  INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (worktree, address),
    FOREIGN KEY (worktree, area, stem) REFERENCES units(worktree, area, stem) ON DELETE CASCADE
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS cache.idx_functions_area_state  ON functions(worktree, area, state);
CREATE INDEX IF NOT EXISTS cache.idx_functions_state_bytes ON functions(worktree, state, bytes);
CREATE INDEX IF NOT EXISTS cache.idx_functions_ui          ON functions(worktree, area, stem, address, bytes, state);

CREATE TABLE IF NOT EXISTS cache.claims (
    worktree  TEXT NOT NULL,
    owner     TEXT NOT NULL,
    area      TEXT NOT NULL,
    min_bytes INTEGER NOT NULL,
    max_bytes INTEGER NOT NULL,
    status    TEXT NOT NULL,
    note      TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (worktree, owner, area, min_bytes, max_bytes)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS cache.idx_claims_area ON claims(worktree, area, min_bytes, max_bytes);

CREATE TABLE IF NOT EXISTS cache.waivers (
    worktree          TEXT NOT NULL,
    address           INTEGER NOT NULL,
    unit              TEXT NOT NULL,
    instructions_json TEXT NOT NULL,
    signer            TEXT NOT NULL,
    date              TEXT NOT NULL,
    reason            TEXT NOT NULL,
    PRIMARY KEY (worktree, address, unit)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS cache.cache_stamps (
    worktree   TEXT PRIMARY KEY,
    log_stamp  TEXT NOT NULL,
    tree_stamp TEXT NOT NULL
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS cache.source_hashes (
    engine_dir TEXT NOT NULL,
    source     TEXT NOT NULL,
    deps       BLOB NOT NULL,
    hash       BLOB NOT NULL,
    PRIMARY KEY (engine_dir, source)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS cache.verdicts (
    fingerprint     TEXT PRIMARY KEY,
    address         INTEGER NOT NULL,
    checker_digest  TEXT NOT NULL,
    verdict         TEXT NOT NULL,
    seed            INTEGER NOT NULL,
    runs            INTEGER NOT NULL,
    skipped         INTEGER NOT NULL,
    coverage        REAL NOT NULL,
    missed_total    INTEGER NOT NULL,
    stopped         TEXT NOT NULL,
    seconds         REAL NOT NULL,
    signature       TEXT NOT NULL,
    detail_json     TEXT NOT NULL,
    missed_json     TEXT NOT NULL,
    statuses_json   TEXT NOT NULL,
    divergence_json TEXT,
    created_at      INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS cache.idx_verdicts_checker   ON verdicts(checker_digest);
CREATE INDEX IF NOT EXISTS cache.idx_verdicts_addr_time ON verdicts(address, created_at DESC);

CREATE TABLE IF NOT EXISTS cache.undname (
    decorated   TEXT PRIMARY KEY,
    undecorated TEXT NOT NULL
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS cache.embeddings (
    model       TEXT NOT NULL,
    address     INTEGER NOT NULL,
    dim         INTEGER NOT NULL,
    text_sha256 TEXT NOT NULL,
    vector_blob BLOB NOT NULL,
    updated_at  INTEGER NOT NULL,
    PRIMARY KEY (model, address)
);
CREATE INDEX IF NOT EXISTS cache.idx_embeddings_model_dim ON embeddings(model, dim, address);

CREATE TABLE IF NOT EXISTS cache.corpus_features (
    address              INTEGER PRIMARY KEY,
    area                 TEXT NOT NULL,
    unit_name            TEXT NOT NULL,
    size                 INTEGER NOT NULL,
    source_sha256        TEXT NOT NULL,
    cpp_code             TEXT NOT NULL,
    is_ctor_vftable      INTEGER NOT NULL,
    is_multi_vftable     INTEGER NOT NULL,
    has_virtual_call     INTEGER NOT NULL,
    has_float_sse        INTEGER NOT NULL,
    has_interlocked      INTEGER NOT NULL,
    has_string_or_alloc  INTEGER NOT NULL,
    has_autoarray        INTEGER NOT NULL,
    has_global_dat       INTEGER NOT NULL,
    has_dllimport        INTEGER NOT NULL,
    returns_this_or_ptr  INTEGER NOT NULL,
    callees_json         TEXT NOT NULL,
    field_offsets_json   TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS cache.idx_corpus_area ON corpus_features(area);

CREATE TABLE IF NOT EXISTS cache.skipped_addrs (
    address INTEGER PRIMARY KEY,
    reason  TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS cache.gemini_quota (
    key_index             INTEGER NOT NULL,
    model                 TEXT NOT NULL,
    exhausted_until_epoch INTEGER NOT NULL,
    updated_at            INTEGER NOT NULL,
    PRIMARY KEY (key_index, model)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS cache.work_queue (
    worktree         TEXT NOT NULL,
    address          INTEGER NOT NULL,
    area             TEXT NOT NULL,
    stem             TEXT NOT NULL,
    bytes            INTEGER NOT NULL DEFAULT 0,
    state            TEXT NOT NULL DEFAULT 'open',
    scc_id           INTEGER NOT NULL DEFAULT 0,
    scc_size         INTEGER NOT NULL DEFAULT 1,
    graph_level      INTEGER NOT NULL DEFAULT 0,
    unfinished_deps  INTEGER NOT NULL DEFAULT 0,
    unblocks_count   INTEGER NOT NULL DEFAULT 0,
    difficulty       REAL NOT NULL DEFAULT 0.0,
    priority_rank    REAL NOT NULL DEFAULT 0.0,
    lease_owner      TEXT,
    lease_batch_key  TEXT,
    lease_expires_at INTEGER,
    park_reason      TEXT NOT NULL DEFAULT '',
    generator_digest TEXT NOT NULL DEFAULT '',
    checker_digest   TEXT NOT NULL DEFAULT '',
    requeue_reason   TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (worktree, address)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS cache.idx_queue_ready
    ON work_queue(worktree, unfinished_deps, lease_expires_at, priority_rank DESC);
CREATE INDEX IF NOT EXISTS cache.idx_queue_batch
    ON work_queue(worktree, lease_batch_key, unfinished_deps);
CREATE INDEX IF NOT EXISTS cache.idx_queue_requeue
    ON work_queue(worktree, requeue_reason, priority_rank DESC) WHERE requeue_reason != '';

CREATE TABLE IF NOT EXISTS cache.canonical_signatures (
    address          INTEGER PRIMARY KEY,
    area             TEXT NOT NULL,
    unit_name        TEXT NOT NULL,
    size             INTEGER NOT NULL DEFAULT 0,
    cpp_signature    TEXT NOT NULL,
    extern_decl      TEXT,
    is_member        INTEGER NOT NULL DEFAULT 0,
    owner_class      TEXT NOT NULL DEFAULT '',
    source_file      TEXT NOT NULL DEFAULT '',
    one_line_summary TEXT NOT NULL DEFAULT '',
    updated_at       INTEGER NOT NULL DEFAULT 0
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS cache.idx_canon_sig_unit
    ON canonical_signatures(area, unit_name);

CREATE TABLE IF NOT EXISTS cache.kuna_cache (
    address             INTEGER NOT NULL,
    assertion_hash      TEXT NOT NULL,
    kuna_commit         TEXT NOT NULL,
    pseudo_c            TEXT NOT NULL,
    assertions_applied  INTEGER NOT NULL DEFAULT 0,
    assertions_rejected INTEGER NOT NULL DEFAULT 0,
    updated_at          INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (address, assertion_hash, kuna_commit)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS cache.c2_symbols (
    toolchain TEXT NOT NULL,
    rva       INTEGER NOT NULL,
    size      INTEGER NOT NULL DEFAULT 0,
    kind      TEXT NOT NULL,
    module    TEXT NOT NULL DEFAULT '',
    mangled   TEXT NOT NULL,
    PRIMARY KEY (toolchain, rva, mangled)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS cache.c2_traces (
    trace_key   TEXT PRIMARY KEY,
    toolchain   TEXT NOT NULL,
    source      TEXT NOT NULL,
    source_hash TEXT NOT NULL,
    flags       TEXT NOT NULL,
    function    TEXT NOT NULL,
    probe_kind  TEXT NOT NULL,
    config      TEXT NOT NULL,
    log         BLOB NOT NULL,
    obj         BLOB NOT NULL,
    obj_sha256  TEXT NOT NULL,
    seconds     REAL NOT NULL DEFAULT 0,
    updated_at  INTEGER NOT NULL DEFAULT 0
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS cache.c2_reports (
    trace_key  TEXT NOT NULL,
    probe_kind TEXT NOT NULL,
    rendered   TEXT NOT NULL,
    model_json TEXT NOT NULL,
    updated_at INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (trace_key, probe_kind)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS cache.compiler_insights (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    pattern_key        TEXT NOT NULL UNIQUE,
    divergence_kind    TEXT NOT NULL,
    msvc_pattern       TEXT NOT NULL,
    fix_hint           TEXT NOT NULL,
    support_count      INTEGER NOT NULL,
    confidence         REAL NOT NULL,
    example_addrs_json TEXT NOT NULL,
    updated_at         INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS cache.idx_compiler_insights_rank
    ON compiler_insights(support_count DESC, confidence DESC, pattern_key ASC);

CREATE TABLE IF NOT EXISTS cache.obj_cache_index (
    portable_key   TEXT PRIMARY KEY,
    obj_sha256     TEXT NOT NULL,
    size_bytes     INTEGER NOT NULL,
    checker_digest TEXT NOT NULL,
    verdict_json   TEXT,
    peer_id        TEXT,
    updated_at     INTEGER NOT NULL
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS cache.idx_obj_cache_updated
    ON obj_cache_index(updated_at DESC);
CREATE INDEX IF NOT EXISTS cache.idx_obj_cache_digest
    ON obj_cache_index(checker_digest);
"#;

/// Drop order for disposable `cache.*` tables (respecting `functions -> units` FK).
pub(super) const DROP_CACHE_SQL: &str = r#"
DROP TABLE IF EXISTS cache.c2_reports;
DROP TABLE IF EXISTS cache.c2_traces;
DROP TABLE IF EXISTS cache.c2_symbols;
DROP TABLE IF EXISTS cache.compiler_insights;
DROP TABLE IF EXISTS cache.obj_cache_index;
DROP TABLE IF EXISTS cache.kuna_cache;
DROP TABLE IF EXISTS cache.canonical_signatures;
DROP TABLE IF EXISTS cache.work_queue;
DROP TABLE IF EXISTS cache.functions;
DROP TABLE IF EXISTS cache.units;
DROP TABLE IF EXISTS cache.claims;
DROP TABLE IF EXISTS cache.waivers;
DROP TABLE IF EXISTS cache.cache_stamps;
DROP TABLE IF EXISTS cache.source_hashes;
DROP TABLE IF EXISTS cache.verdicts;
DROP TABLE IF EXISTS cache.undname;
DROP TABLE IF EXISTS cache.embeddings;
DROP TABLE IF EXISTS cache.corpus_features;
DROP TABLE IF EXISTS cache.skipped_addrs;
DROP TABLE IF EXISTS cache.gemini_quota;
DROP TABLE IF EXISTS cache.cache_meta;
"#;
