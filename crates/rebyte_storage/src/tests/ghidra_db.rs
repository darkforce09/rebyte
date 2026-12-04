//! Tests for Ghidra database building, read-only attachment, vtable ordering,
//! batch pseudo-C lookups, pin validation, joins, and write blocking.

use rusqlite::{Connection, params};

use super::fixtures::{build_synthetic_export_dir, is_sql_error, write_file};
use crate::*;

const TEST_IMAGE_BASE: u64 = 0x1_4000_0000;

#[test]
fn ghidra_db_builder_and_readonly_attach_work_and_block_writes() {
    let exp_dir = build_synthetic_export_dir();
    let out_dir = tempfile::tempdir().unwrap();
    let ghidra_db_path = out_dir.path().join("ghidra.db");
    let rebyte_db_path = out_dir.path().join("rebyte.db");

    let stats = build_ghidra_db(
        exp_dir.path(),
        &ghidra_db_path,
        "pin_digest_123",
        TEST_IMAGE_BASE,
    )
    .unwrap();
    assert_eq!(stats.functions, 3);
    assert_eq!(stats.pseudo_c_attached, 3);
    assert_eq!(stats.callees, 3);
    assert_eq!(stats.vtables, 2);
    assert_eq!(stats.vtable_slots, 3);
    assert_eq!(stats.rtti_classes, 1);
    assert_eq!(stats.rtti_tree_lines, 2);
    assert_eq!(stats.data_references, 2);
    assert!(ghidra_db_matches_pin(&ghidra_db_path, "pin_digest_123").unwrap());
    assert!(!ghidra_db_matches_pin(&ghidra_db_path, "other_digest").unwrap());

    let db = Database::open_rw(&rebyte_db_path).unwrap();
    db.attach_ghidra(&ghidra_db_path).unwrap();

    let f = db.ghidra().function(0x14022e9e0).unwrap().unwrap();
    assert_eq!(f.name, "FUN_14022e9e0");
    assert_eq!(f.bytes, 9);
    assert_eq!(f.callers_count, 4);
    assert!(f.pseudo_c.contains("return p2;"));

    assert_eq!(
        db.ghidra().callees(0x140001000).unwrap(),
        vec![0x14022e9e0, 0x14022e9f0]
    );

    let vtables = db.ghidra().vtables_for_class("ObjectColored").unwrap();
    assert_eq!(vtables.len(), 2);
    assert_eq!(vtables[0].this_offset, 0);
    assert_eq!(vtables[0].slots.len(), 2);
    assert_eq!(vtables[0].slots[0].slot, 164);
    assert_eq!(vtables[1].this_offset, 0x18);
    assert_eq!(
        db.ghidra()
            .vtable_class_by_va(TEST_IMAGE_BASE + 0x1ba5cb0)
            .unwrap()
            .as_deref(),
        Some("ObjectColored")
    );

    let rtti = db.ghidra().rtti_class("ObjectColored").unwrap().unwrap();
    assert_eq!(rtti.direct_bases, "Object");
    assert_eq!(rtti.type_descriptor_va, TEST_IMAGE_BASE + 0x21820f0);

    let tree = db.ghidra().rtti_tree().unwrap();
    assert_eq!(tree.len(), 2);
    assert_eq!(tree[0].indent, 0);
    assert_eq!(tree[1].indent, 2);

    assert_eq!(
        db.ghidra().data_references(0x14022e9e0).unwrap(),
        vec![TEST_IMAGE_BASE + 0x18a429c, TEST_IMAGE_BASE + 0x18a42a0]
    );

    // Cross-DB JOIN between main.functions and ghidra.functions works.
    db.units()
        .upsert_doc(
            "main",
            &UnitDoc {
                area: "shape".to_string(),
                stem: "ObjectColored".to_string(),
                class_name: "ObjectColored".to_string(),
                rows: vec![FunctionRow {
                    address: 0x14022e9e0,
                    bytes: 9,
                    state: FunctionState::Open,
                    source: String::new(),
                    symbol: String::new(),
                    flags: String::new(),
                    waiver: vec![],
                    updated_at: 0,
                }],
            },
            false,
            1,
        )
        .unwrap();
    // Cross-DB JOIN between cache.functions and ghidra.functions works, and v2 analysis.db
    // splits pseudo_c into function_pseudoc and indexes vtable_slots(function_va).
    let joined_name: String = db
        .conn
        .query_row(
            "SELECT e.name FROM cache.functions f JOIN ghidra.functions e ON e.address = f.address WHERE f.worktree = 'main'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(joined_name, "FUN_14022e9e0");
    let vtable_fn_idx: Option<String> = db
        .conn
        .query_row(
            "SELECT name FROM ghidra.sqlite_master WHERE type = 'index' AND name = 'idx_export_vtable_slots_fn'",
            [],
            |r| r.get(0),
        )
        .ok();
    assert_eq!(vtable_fn_idx.as_deref(), Some("idx_export_vtable_slots_fn"));

    // Read-only enforcement: writing to attached `ghidra` MUST fail.
    let write_attempt = db.conn.execute(
        "UPDATE ghidra.functions SET name = 'tampered' WHERE address = ?1",
        params![0x14022e9e0i64],
    );
    assert!(write_attempt.is_err());
    assert!(is_sql_error(&Error::from(write_attempt.unwrap_err())));

    db.detach_ghidra().unwrap();
}

#[test]
fn ghidra_vtables_for_class_preserves_this_offset_and_va_order_when_id_order_differs() {
    let exp_dir = build_synthetic_export_dir();
    // Overwrite `vtables.tsv` so insertion (`v.id`) order is the exact reverse of
    // `(this_offset ASC, vftable_va ASC)` order.
    write_file(
        exp_dir.path(),
        "vtables.tsv",
        "class\tvftable_rva\tthis_offset\tslot\tfunction_rva\tfunction\n\
         MultiInherit\t0x1ba5d20\t0x20\t2\t0x1000\tMultiInherit::FnHighOffset2\n\
         MultiInherit\t0x1ba5d20\t0x20\t0\t0x22e9e0\tMultiInherit::FnHighOffset0\n\
         MultiInherit\t0x1ba5cf0\t0\t1\t0x22e9f0\tMultiInherit::FnZeroHighVa\n\
         MultiInherit\t0x1ba5cb0\t0\t5\t0x22e9e0\tMultiInherit::FnZeroLowVa5\n\
         MultiInherit\t0x1ba5cb0\t0\t1\t0x22e9f0\tMultiInherit::FnZeroLowVa1\n",
    );

    let out_dir = tempfile::tempdir().unwrap();
    let ghidra_db_path = out_dir.path().join("ghidra.db");
    build_ghidra_db(
        exp_dir.path(),
        &ghidra_db_path,
        "pin_multi",
        TEST_IMAGE_BASE,
    )
    .unwrap();

    let db = Database::open_ghidra_ro(&ghidra_db_path).unwrap();
    assert!(db.is_read_only());

    let vtables = db.ghidra().vtables_for_class("MultiInherit").unwrap();
    assert_eq!(vtables.len(), 3);
    // Ordered strictly by `(this_offset ASC, vftable_va ASC)`, NOT by `v.id`.
    assert_eq!(vtables[0].this_offset, 0);
    assert_eq!(vtables[0].vftable_rva, 0x1ba5cb0);
    assert_eq!(
        vtables[0].slots.iter().map(|s| s.slot).collect::<Vec<_>>(),
        vec![1, 5]
    );

    assert_eq!(vtables[1].this_offset, 0);
    assert_eq!(vtables[1].vftable_rva, 0x1ba5cf0);
    assert_eq!(
        vtables[1].slots.iter().map(|s| s.slot).collect::<Vec<_>>(),
        vec![1]
    );

    assert_eq!(vtables[2].this_offset, 0x20);
    assert_eq!(vtables[2].vftable_rva, 0x1ba5d20);
    assert_eq!(
        vtables[2].slots.iter().map(|s| s.slot).collect::<Vec<_>>(),
        vec![0, 2]
    );
    assert!(vtables[0].id > vtables[1].id && vtables[1].id > vtables[2].id);

    // `all_vtables` returns every vtable grouped linearly by `v.id ASC` with slots sorted.
    let all = db.ghidra().all_vtables().unwrap();
    assert_eq!(all.len(), 3);
    assert!(all[0].id < all[1].id && all[1].id < all[2].id);
    assert_eq!(all[0].slots.len(), 2);

    // `pseudo_c_batch` handles present, missing, and duplicate addresses in one pass.
    let batch = db
        .ghidra()
        .pseudo_c_batch(&[0x14022e9e0, 0x140001000, 0x149999999, 0x14022e9e0])
        .unwrap();
    assert_eq!(batch.len(), 2);
    assert!(batch[&0x14022e9e0].contains("return p2"));
    assert!(batch[&0x140001000].contains("FUN_140001000"));
    assert!(db.ghidra().pseudo_c_batch(&[]).unwrap().is_empty());

    // `ghidra_db_matches_pin` returns Ok(false) for missing file and DB without `meta`,
    // and surfaces Err for corrupt non-SQLite files.
    assert!(!ghidra_db_matches_pin(&out_dir.path().join("missing.db"), "pin").unwrap());

    let no_meta_path = out_dir.path().join("no_meta.db");
    {
        let conn = Connection::open(&no_meta_path).unwrap();
        conn.execute("CREATE TABLE other (x INTEGER)", []).unwrap();
    }
    assert!(!ghidra_db_matches_pin(&no_meta_path, "pin").unwrap());

    let corrupt_path = out_dir.path().join("corrupt.db");
    std::fs::write(&corrupt_path, b"not a valid sqlite file header!!").unwrap();
    assert!(ghidra_db_matches_pin(&corrupt_path, "pin").is_err());
}

#[test]
fn static_miners_populate_strings_rtti_sqf_fields_metrics_and_inlined_runs() {
    let exp_dir = tempfile::tempdir().unwrap();
    let root = exp_dir.path();
    write_file(
        root,
        "functions.tsv",
        "address\trva\tname\tbytes\towner\tattribution\tfile\tstatus\tcallers\n\
         0x140001000\t0x1000\tFUN_140001000\t80\tInitModuleGameState\trtti\tclasses/Init.c\tok\t1\n\
         0x140002000\t0x2000\tFUN_140002000\t64\tSoldier\trtti\tclasses/Soldier.c\tok\t2\n\
         0x140003000\t0x3000\tFUN_140003000\t48\t\t\tfree/f.c\tok\t0\n",
    );
    write_file(root, "callgraph-functions.tsv", "caller\tcallees\n");
    write_file(
        root,
        "vtables.tsv",
        "class\tvftable_rva\tthis_offset\tslot\tfunction_rva\tfunction\n",
    );
    write_file(
        root,
        "rtti-classes.tsv",
        "class\ttype_descriptor_va\tnum_bases\tdirect_bases\tancestors\tvftables\tattributed_functions\tfile\n\
         Entity\t0x141000010\t0\t\t0\t\t0\t\n\
         Person\t0x141000020\t1\tEntity\t1\t\t0\t\n\
         Soldier\t0x141000030\t2\tPerson, Holder<A,B>\t2\t\t1\t\n\
         ForEachF<`public:_virtual_void___cdecl_Soldier::Simulate(float,bool)_const___ptr64'::`42'::<lambda_1>_>\t0x141000040\t0\t\t0\t\t0\t\n",
    );
    write_file(root, "rtti-tree.txt", "Entity\n");
    write_file(root, "data-references.tsv", "function_va\treferrers\n");
    write_file(
        root,
        "strings.tsv",
        "rva\ttype\tlength\treferencing_functions\tstring\n\
         0x10000\tascii\t9\tFUN_140001000@0x1000; data@0x5000\tgetDamage\n\
         0x10020\tascii\t19\tFUN_140001000@0x1000\tReturns unit damage\n\
         0x10040\tascii\t11\tFUN_140002000@0x2000\tSoldier.cpp\n\
         0x10060\tascii\t6\tFUN_140002000@0x2000; FUN_140003000@0x3000\tshared\n\
         0x10080\tascii\t13\tFUN_140002000@0x2000\tarmorModifier\n",
    );
    write_file(
        root,
        "classes/Init.c",
        "// ---- InitModuleGameState::FUN_140001000 | VA 0x140001000\n\
         void FUN_140001000(void) {\n\
           FUN_1402e6e30(&buf, &DAT_141100000, &DAT_140010000, FUN_140003000, &DAT_141100008, \"unit\", &DAT_140010020, \"getDamage player\", \"1.0\", \"\", \"Object\", 0);\n\
         }\n",
    );
    write_file(
        root,
        "classes/Soldier.c",
        "// ---- Soldier::FUN_140002000 | VA 0x140002000\n\
         void FUN_140002000(Soldier *this) {\n\
           if (*(int *)(this + 0x10) > 0) {\n\
             LOCK();\n\
             FUN_140146520(&local_name, &DAT_140010080);\n\
             FUN_14037ffd0(archive, &local_name, (float *)(this + 0x48), 1.0f);\n\
             FUN_140141280(&local_name);\n\
           }\n\
         }\n",
    );
    write_file(
        root,
        "free/f.c",
        "// ---- FUN_140003000 | VA 0x140003000\n\
         float FUN_140003000(void) { return 0.0f; }\n",
    );

    let out_dir = tempfile::tempdir().unwrap();
    let db_path = out_dir.path().join("analysis.db");
    let stats = build_ghidra_db(root, &db_path, "pin_v3", TEST_IMAGE_BASE).unwrap();
    assert_eq!(stats.strings, 5);
    assert_eq!(stats.string_refs, 7);
    assert!(stats.rtti_inheritance >= 3);
    assert_eq!(stats.rtti_lambdas, 1);
    assert_eq!(stats.sqf_commands, 1);
    assert_eq!(stats.extracted_fields, 1);
    assert_eq!(stats.function_metrics, 3);
    assert!(stats.inlined_runs >= 3);

    let db = Database::open_ghidra_ro(&db_path).unwrap();
    let g = db.ghidra();

    // Strings + unique counts.
    let s2 = g.strings_for_function(0x140002000).unwrap();
    assert_eq!(s2.len(), 3);
    assert_eq!(s2[0].fn_ref_count, 1);
    assert_eq!(s2.last().unwrap().text, "shared");
    assert_eq!(s2.last().unwrap().fn_ref_count, 2);

    // SQF command with &DAT_... resolution from strings.tsv.
    let sqf = g.sqf_commands_for_handler(0x140003000).unwrap();
    assert_eq!(sqf.len(), 1);
    assert_eq!(sqf[0].command_name, "getDamage");
    assert_eq!(sqf[0].arity_kind, "unary");
    assert_eq!(sqf[0].docstring, "Returns unit damage");
    assert_eq!(sqf[0].example, "getDamage player");
    assert_eq!(sqf[0].category, "Object");

    // RTTI lambda enclosing signature parsing.
    let lambdas = g.rtti_lambdas_for_class("Soldier").unwrap();
    assert_eq!(lambdas.len(), 1);
    assert_eq!(
        lambdas[0].enclosing_sig,
        "public: virtual void Soldier::Simulate(float,bool) const"
    );
    assert!(lambdas[0].is_const);

    // Extracted serialization field.
    let fields = g.extracted_fields_for_class("Soldier").unwrap();
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].offset, 0x48);
    assert_eq!(fields[0].field_name, "armorModifier");
    assert_eq!(fields[0].field_type, "float");

    // Function metrics & inlined runs.
    let m2 = g.function_metrics(0x140002000).unwrap().unwrap();
    assert_eq!(m2.branch_count, 1);
    assert_eq!(m2.lock_count, 1);
    assert!(m2.has_float_sse);
    assert!(m2.has_rstringb);
    assert!(m2.difficulty > 10.0);
    let runs = g.inlined_runs_for_function(0x140002000).unwrap();
    assert!(runs.iter().any(|(name, c)| name == "~RStringB" && *c == 1));
    assert!(
        runs.iter()
            .any(|(name, c)| name == "LOCK_refcount" && *c == 1)
    );
}
