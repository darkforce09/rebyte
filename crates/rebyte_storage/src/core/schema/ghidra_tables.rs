//! SQLite table and index DDL for the read-only Ghidra & static-analysis database (`analysis.db`).

/// Complete v3 DDL for the read-only analysis database (`analysis.db`):
/// splits heavy `pseudo_c` bodies into `function_pseudoc`, indexes `vtable_slots(function_va)`,
/// and stores deterministically mined static veins (`strings`/`string_refs`, `rtti_inheritance`,
/// `rtti_lambdas`, `sqf_commands`, `extracted_fields`, `function_metrics`, `inlined_runs`).
pub(crate) const GHIDRA_DB_DDL: &str = r#"
CREATE TABLE meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) WITHOUT ROWID;

CREATE TABLE functions (
    address       INTEGER PRIMARY KEY,
    rva           INTEGER NOT NULL,
    name          TEXT NOT NULL,
    bytes         INTEGER NOT NULL,
    owner         TEXT NOT NULL DEFAULT '',
    attribution   TEXT NOT NULL DEFAULT '',
    file          TEXT NOT NULL DEFAULT '',
    status        TEXT NOT NULL DEFAULT '',
    callers_count INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX idx_export_fn_owner ON functions(owner);

CREATE TABLE function_pseudoc (
    address  INTEGER PRIMARY KEY,
    pseudo_c TEXT NOT NULL
);

CREATE TABLE callees (
    caller_address INTEGER NOT NULL,
    callee_address INTEGER NOT NULL,
    PRIMARY KEY (caller_address, callee_address)
) WITHOUT ROWID;
CREATE INDEX idx_export_callees_callee ON callees(callee_address);

CREATE TABLE vtables (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    class_name  TEXT NOT NULL,
    vftable_va  INTEGER NOT NULL,
    vftable_rva INTEGER NOT NULL,
    this_offset INTEGER NOT NULL,
    UNIQUE (class_name, this_offset, vftable_va)
);
CREATE INDEX idx_export_vtables_va ON vtables(vftable_va);

CREATE TABLE vtable_slots (
    vtable_id    INTEGER NOT NULL,
    slot         INTEGER NOT NULL,
    function_va  INTEGER NOT NULL,
    function_rva INTEGER NOT NULL,
    function     TEXT NOT NULL,
    PRIMARY KEY (vtable_id, slot),
    FOREIGN KEY (vtable_id) REFERENCES vtables(id) ON DELETE CASCADE
) WITHOUT ROWID;
CREATE INDEX idx_export_vtable_slots_fn ON vtable_slots(function_va);

CREATE TABLE rtti_classes (
    class_name           TEXT PRIMARY KEY,
    type_descriptor_va   INTEGER NOT NULL,
    num_bases            INTEGER NOT NULL,
    direct_bases         TEXT NOT NULL DEFAULT '',
    ancestors            INTEGER NOT NULL,
    vftables_summary     TEXT NOT NULL DEFAULT '',
    attributed_functions INTEGER NOT NULL,
    file                 TEXT NOT NULL DEFAULT ''
) WITHOUT ROWID;

CREATE TABLE rtti_tree (
    line_no INTEGER PRIMARY KEY,
    indent  INTEGER NOT NULL,
    text    TEXT NOT NULL
);

CREATE TABLE data_references (
    function_va INTEGER NOT NULL,
    referrer_va INTEGER NOT NULL,
    PRIMARY KEY (function_va, referrer_va)
) WITHOUT ROWID;

CREATE TABLE strings (
    rva    INTEGER PRIMARY KEY,
    va     INTEGER NOT NULL,
    kind   TEXT    NOT NULL,
    length INTEGER NOT NULL,
    text   TEXT    NOT NULL
);
CREATE INDEX idx_export_strings_va ON strings(va);

CREATE TABLE string_refs (
    string_rva INTEGER NOT NULL,
    ref_kind   TEXT    NOT NULL CHECK (ref_kind IN ('fn', 'data')),
    ref_va     INTEGER NOT NULL,
    PRIMARY KEY (string_rva, ref_kind, ref_va)
) WITHOUT ROWID;
CREATE INDEX idx_export_string_refs_va ON string_refs(ref_va, string_rva);

CREATE TABLE rtti_inheritance (
    class_name    TEXT    NOT NULL,
    ancestor_name TEXT    NOT NULL,
    depth         INTEGER NOT NULL,
    PRIMARY KEY (class_name, ancestor_name)
) WITHOUT ROWID;
CREATE INDEX idx_export_rtti_ancestor ON rtti_inheritance(ancestor_name);

CREATE TABLE rtti_lambdas (
    lambda_class    TEXT    PRIMARY KEY,
    enclosing_sig   TEXT    NOT NULL,
    enclosing_class TEXT    NOT NULL,
    is_const        INTEGER NOT NULL,
    is_template     INTEGER NOT NULL
) WITHOUT ROWID;
CREATE INDEX idx_export_rtti_lambdas_class ON rtti_lambdas(enclosing_class);

CREATE TABLE sqf_commands (
    command_name  TEXT    NOT NULL,
    arity_kind    TEXT    NOT NULL CHECK (arity_kind IN ('nular', 'unary', 'binary')),
    handler_va    INTEGER NOT NULL,
    ret_type_va   INTEGER,
    left_type_va  INTEGER,
    right_type_va INTEGER,
    docstring     TEXT    NOT NULL DEFAULT '',
    example       TEXT    NOT NULL DEFAULT '',
    category      TEXT    NOT NULL DEFAULT '',
    PRIMARY KEY (command_name, arity_kind, handler_va)
) WITHOUT ROWID;
CREATE INDEX idx_export_sqf_handler ON sqf_commands(handler_va);

CREATE TABLE extracted_fields (
    class_name    TEXT    NOT NULL,
    offset        INTEGER NOT NULL,
    field_name    TEXT    NOT NULL,
    field_type    TEXT    NOT NULL DEFAULT '',
    default_value TEXT    NOT NULL DEFAULT '',
    origin        TEXT    NOT NULL DEFAULT 'serialize_extract',
    source_va     INTEGER NOT NULL,
    PRIMARY KEY (class_name, offset, field_name)
) WITHOUT ROWID;
CREATE INDEX idx_export_fields_class ON extracted_fields(class_name, offset);

CREATE TABLE function_metrics (
    address       INTEGER PRIMARY KEY,
    pseudo_lines  INTEGER NOT NULL DEFAULT 0,
    branch_count  INTEGER NOT NULL DEFAULT 0,
    loop_count    INTEGER NOT NULL DEFAULT 0,
    vcall_count   INTEGER NOT NULL DEFAULT 0,
    lock_count    INTEGER NOT NULL DEFAULT 0,
    field_offsets INTEGER NOT NULL DEFAULT 0,
    has_float_sse INTEGER NOT NULL DEFAULT 0,
    has_rstringb  INTEGER NOT NULL DEFAULT 0,
    difficulty    REAL    NOT NULL DEFAULT 0.0
);

CREATE TABLE inlined_runs (
    function_va  INTEGER NOT NULL,
    pattern_name TEXT    NOT NULL,
    occurrences  INTEGER NOT NULL,
    PRIMARY KEY (function_va, pattern_name)
) WITHOUT ROWID;
CREATE INDEX idx_export_inlined_pattern ON inlined_runs(pattern_name);
"#;
