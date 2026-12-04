//! Unit tests for Ghidra metadata loading, call-graph ordering, field tables, and callee formatting.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use super::callee_context::{return_param, strip_ghidra_block_comments};
use super::class_layout::rtti_line_matches;
use super::*;
use rebyte_core::project::DEFAULT_X64_IMAGE_BASE as IMAGE_BASE;
use rebyte_core::units as recipe;

#[test]
fn helpers_come_first_then_smallest_first() {
    let rows = vec![
        recipe::UnitFunction {
            address: 0x100,
            bytes: 50,
            ..recipe::UnitFunction::default()
        },
        recipe::UnitFunction {
            address: 0x200,
            bytes: 10,
            ..recipe::UnitFunction::default()
        },
        recipe::UnitFunction {
            address: 0x300,
            bytes: 30,
            ..recipe::UnitFunction::default()
        },
    ];
    let graph: HashMap<u64, BTreeSet<u64>> = HashMap::from([
        (0x100, BTreeSet::from([0x200, 0x300])),
        (0x200, BTreeSet::new()),
        (0x300, BTreeSet::from([0x200])),
    ]);
    let order: Vec<u64> = ordered(&rows, &graph)
        .iter()
        .map(|i| rows[*i].address)
        .collect();
    assert_eq!(order, vec![0x200, 0x300, 0x100]);
    let plain: Vec<u64> = ordered(&rows, &HashMap::new())
        .iter()
        .map(|i| rows[*i].address)
        .collect();
    assert_eq!(plain, vec![0x200, 0x300, 0x100]);
}

#[test]
fn identifier_strips_namespaces_and_rejects_templates() {
    assert_eq!(identifier("Light"), "Light");
    assert_eq!(identifier("ns::deep::Thing2"), "Thing2");
    assert_eq!(identifier("_x"), "_x");
    assert_eq!(identifier("Thing<int>"), "");
    assert_eq!(identifier("123"), "");
    assert_eq!(identifier(""), "");
}

#[test]
fn pseudo_c_reads_from_export_db() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("export_src");
    std::fs::create_dir_all(src.join("classes")).unwrap();
    std::fs::write(
        src.join("functions.tsv"),
        "address\trva\tname\tbytes\towner\tattribution\tfile\tstatus\tcallers\n0x140001000\t0x1000\tFUN_140001000\t10\tA\trtti\tclasses/A.c\tok\t0\n",
    )
    .unwrap();
    std::fs::write(src.join("callgraph-functions.tsv"), "caller\tcallees\n").unwrap();
    std::fs::write(
        src.join("vtables.tsv"),
        "class\tvftable_rva\tthis_offset\tslot\tfunction_rva\tfunction\n",
    )
    .unwrap();
    std::fs::write(
        src.join("rtti-classes.tsv"),
        "class\ttype_descriptor_va\tnum_bases\tdirect_bases\tancestors\tvftables\tattributed_functions\tfile\n",
    )
    .unwrap();
    std::fs::write(src.join("rtti-tree.txt"), "").unwrap();
    std::fs::write(src.join("data-references.tsv"), "function_va\treferrers\n").unwrap();
    std::fs::write(
        src.join("classes").join("A.c"),
        "// game: 2 functions\n\n// ---- A::FUN_140001000 | VA 0x140001000 | RVA 0x1000 | 9 bytes\n\nint f() { return 1; }\n\n// ---- A::FUN_140002000 | VA 0x140002000 | RVA 0x2000 | 9 bytes\n\nint g() { return 2; }\n",
    )
    .unwrap();
    let export_db = dir.path().join("ghidra.db");
    rebyte_storage::build_ghidra_db(&src, &export_db, "test-pin", IMAGE_BASE).unwrap();
    let files = load_ghidra_functions(&export_db).unwrap();
    assert_eq!(files[&0x140001000].file, "classes/A.c");
    assert_eq!(
        pseudo_c_in(&export_db, 0x140001000).unwrap(),
        "// ---- A::FUN_140001000 | VA 0x140001000 | RVA 0x1000 | 9 bytes\n\nint f() { return 1; }"
    );
    assert_eq!(
        pseudo_c_in(&export_db, 0x140009000).unwrap(),
        "(no pseudo-C)"
    );
    let batch = pseudo_c_batch_in(&export_db, &[0x140001000, 0x140009000, 0x140001000]).unwrap();
    assert_eq!(
        batch.get(&0x140001000).map(String::as_str),
        Some(
            "// ---- A::FUN_140001000 | VA 0x140001000 | RVA 0x1000 | 9 bytes\n\nint f() { return 1; }"
        )
    );
    assert_eq!(
        batch.get(&0x140009000).map(String::as_str),
        Some("(no pseudo-C)")
    );
    assert!(pseudo_c_batch_in(&export_db, &[]).unwrap().is_empty());
}

#[test]
fn field_table_counts_offsets_and_marks_known_entity_fields() {
    let bodies = ["*(float *)((this + 0xa4)) = 1.0;\n*(int *)(this + 164) = 2;".to_string()];
    let table = field_table_for(false, &bodies, "Entity\n  Object [vtable]");
    assert!(table.contains("0xa4"), "{table:?}");
    assert!(table.contains("(2x)"), "{table:?}");
    assert!(
        table.contains("[known: int (Object::visitorId)]"),
        "{table:?}"
    );
    assert_eq!(
        field_table_for(false, &["return 1;".to_string()], "Entity"),
        "(none seen)"
    );
    let free = field_table_for(true, &["x = *(int*)(param_2 + 0x20);".to_string()], "");
    assert!(free.contains("param_2 + 0x20"), "{free:?}");
}

#[test]
fn return_param_finds_the_write_through_parameter() {
    assert_eq!(
        return_param("*param_1 = x; return param_1;").as_deref(),
        Some("param_1")
    );
    assert_eq!(return_param("nothing here"), None);
    assert_eq!(fun_refs("call FUN_140002000();"), vec![0x140002000u64]);
    assert!(fun_refs("call FUN_999;").is_empty());
    assert!(rtti_line_matches("  Soldier [vtable 0x3]", "Soldier"));
    assert!(rtti_line_matches("Soldier", "Soldier"));
    assert!(!rtti_line_matches("  SoldierX [v]", "Soldier"));
    assert!(!rtti_line_matches("  Other [v]", "Soldier"));
    // Multi-byte UTF-8 replacement characters in Ghidra strings must not panic `field_table_for`.
    let utf8_body = "const char* s = \"bad\u{fffd}bytes\"; *(int *)(this + 0x10) = 1; *(int *)(param_1 + 0x20) = 2;";
    assert!(field_table_for(false, &[utf8_body.to_string()], "").contains("0x10"));
    assert!(field_table_for(true, &[utf8_body.to_string()], "").contains("param_1 + 0x20"));
}

#[test]
fn strip_ghidra_block_comments_removes_guard_check_icall_wall() {
    let mut big = String::from(
        "// ---- _guard_check_icall\nvoid _guard_check_icall(void)\n{\n/* 0x12c3a0 107\n",
    );
    for i in 0..400 {
        big.push_str(&format!("   0x12c3a0 {i}\n"));
    }
    big.push_str("*/\n  return;\n}\n");
    let stripped = strip_ghidra_block_comments(&big);
    assert!(stripped.len() < 80, "{stripped}");
    assert!(stripped.contains("void _guard_check_icall(void)"));
    assert!(stripped.contains("return;"));
    assert!(!stripped.contains("0x12c3a0"));
}

fn build_test_export_db(dir: &Path, vtables_tsv: &str) -> PathBuf {
    let src = dir.join("export_src");
    std::fs::create_dir_all(&src).expect("export src dir");
    std::fs::write(
        src.join("functions.tsv"),
        "address\trva\tname\tbytes\towner\tattribution\tfile\tstatus\tcallers\n",
    )
    .expect("functions.tsv");
    std::fs::write(src.join("callgraph-functions.tsv"), "caller\tcallees\n").expect("cg");
    std::fs::write(src.join("vtables.tsv"), vtables_tsv).expect("vtables");
    std::fs::write(
        src.join("rtti-classes.tsv"),
        "class\ttype_descriptor_va\tnum_bases\tdirect_bases\tancestors\tvftables\tattributed_functions\tfile\n",
    )
    .expect("rtti-classes");
    std::fs::write(src.join("rtti-tree.txt"), "").expect("rtti-tree");
    std::fs::write(src.join("data-references.tsv"), "function_va\treferrers\n").expect("data-refs");
    let db_path = dir.join("ghidra.db");
    rebyte_storage::build_ghidra_db(&src, &db_path, "test-pin", IMAGE_BASE)
        .expect("build ghidra.db");
    db_path
}

#[test]
fn load_vftables_indexes_and_reloads_on_change() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = build_test_export_db(
        dir.path(),
        "class\tvftable_rva\tthis_offset\tslot\tfunction_rva\tfunction\nAlpha\t0x2000\t0\t0\t0x1000\tfn0\nAlpha\t0x2000\t0\t1\t0x1010\tfn1\nBeta\t0x3000\t0\t0\t0x1020\tfn2\n",
    );
    let alpha = load_vftables(&db_path, "Alpha").expect("load Alpha");
    assert_eq!(alpha.len(), 1);
    assert_eq!(alpha[0].address, IMAGE_BASE + 0x2000);
    assert_eq!(alpha[0].slots.get(&0), Some(&(IMAGE_BASE + 0x1000)));
    assert_eq!(alpha[0].slots.get(&1), Some(&(IMAGE_BASE + 0x1010)));
    let beta = load_vftables(&db_path, "Beta").expect("load Beta");
    assert_eq!(beta.len(), 1);
    assert_eq!(beta[0].address, IMAGE_BASE + 0x3000);
    assert!(
        load_vftables(&db_path, "Missing")
            .expect("missing")
            .is_empty()
    );
    // Rebuilding ghidra.db with new content and a distinct timestamp invalidates the cache.
    #[cfg(windows)]
    super::database_access::clear_thread_ghidra_db_cache();
    std::thread::sleep(std::time::Duration::from_millis(20));
    let db_path = build_test_export_db(
        dir.path(),
        "class\tvftable_rva\tthis_offset\tslot\tfunction_rva\tfunction\nAlpha\t0x2000\t0\t0\t0x1000\tfn0\nGamma\t0x4000\t0\t0\t0x1030\tfn3\nDelta\t0x5000\t0\t0\t0x1040\tfn4\n",
    );
    let gamma = load_vftables(&db_path, "Gamma").expect("load Gamma");
    assert_eq!(gamma.len(), 1);
    assert_eq!(gamma[0].address, IMAGE_BASE + 0x4000);
    let layout = class_layout_in(&db_path, "Gamma", &BTreeSet::new()).expect("class_layout_in");
    assert!(layout.contains("fn3"), "{layout}");
}

#[test]
fn known_entity_fields_are_strictly_sorted() {
    assert!(
        KNOWN_ENTITY_FIELDS
            .windows(2)
            .all(|pair| pair[0].0 < pair[1].0)
    );
}

#[test]
fn synthetic_reasons_batch_short_circuits_import_thunks_and_batches_pseudo() {
    use crate::engines::binary::orig_image::OrigImage;

    let mut pe = vec![0u8; 0x600];
    pe[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    pe[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
    pe[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    let at = 0x80 + 24 + 0xf0;
    pe[at + 8..at + 12].copy_from_slice(&0x100u32.to_le_bytes());
    pe[at + 12..at + 16].copy_from_slice(&0x1000u32.to_le_bytes());
    pe[at + 16..at + 20].copy_from_slice(&0x100u32.to_le_bytes());
    pe[at + 20..at + 24].copy_from_slice(&0x400u32.to_le_bytes());
    pe[at + 36..at + 40].copy_from_slice(&0x6000_0020u32.to_le_bytes());
    // 0x140001000: 6-byte import thunk (ff 25 ...)
    pe[0x400..0x406].copy_from_slice(&[0xff, 0x25, 0, 0, 0, 0]);
    let image = OrigImage::from_bytes(pe).expect("parse fixture");

    let dir = tempfile::tempdir().expect("tempdir");
    let src = dir.path().join("export_src");
    std::fs::create_dir_all(src.join("classes")).expect("classes dir");
    std::fs::write(
        src.join("functions.tsv"),
        concat!(
            "address\trva\tname\tbytes\towner\tattribution\tfile\tstatus\tcallers\n",
            "0x140001010\t0x1010\tFUN_140001010\t32\tA\trtti\tclasses/A.c\tok\t0\n",
            "0x140001040\t0x1040\tFUN_140001040\t12\tA\trtti\tclasses/A.c\tok\t0\n",
            "0x140001060\t0x1060\tFUN_140001060\t20\tA\trtti\tclasses/A.c\tok\t0\n",
        ),
    )
    .expect("functions.tsv");
    std::fs::write(src.join("callgraph-functions.tsv"), "caller\tcallees\n").expect("cg");
    std::fs::write(
        src.join("vtables.tsv"),
        "class\tvftable_rva\tthis_offset\tslot\tfunction_rva\tfunction\n",
    )
    .expect("vtables");
    std::fs::write(
        src.join("rtti-classes.tsv"),
        "class\ttype_descriptor_va\tnum_bases\tdirect_bases\tancestors\tvftables\tattributed_functions\tfile\n",
    )
    .expect("rtti-classes");
    std::fs::write(src.join("rtti-tree.txt"), "").expect("rtti-tree");
    std::fs::write(src.join("data-references.tsv"), "function_va\treferrers\n").expect("refs");
    std::fs::write(
        src.join("classes").join("A.c"),
        concat!(
            "// game: 3 functions\n\n",
            "// ---- A::FUN_140001010 | VA 0x140001010 | RVA 0x1010 | 32 bytes\n\n",
            "void dtor() { if ((param_2 & 1) != 0) delete(this); }\n\n",
            "// ---- A::FUN_140001040 | VA 0x140001040 | RVA 0x1040 | 12 bytes\n\n",
            "void adj() { FUN_140001060(this + -8); }\n\n",
            "// ---- A::FUN_140001060 | VA 0x140001060 | RVA 0x1060 | 20 bytes\n\n",
            "int normal() { return 42; }\n",
        ),
    )
    .expect("A.c");
    let db_path = dir.path().join("ghidra.db");
    rebyte_storage::build_ghidra_db(&src, &db_path, "test-pin", IMAGE_BASE).expect("build db");

    let reasons = super::synthetic_functions::synthetic_reasons_batch_in(
        &db_path,
        &image,
        &[
            (IMAGE_BASE + 0x1000, 6),
            (IMAGE_BASE + 0x1010, 32),
            (IMAGE_BASE + 0x1040, 12),
            (IMAGE_BASE + 0x1060, 20),
        ],
    )
    .expect("batch");
    assert_eq!(reasons.get(&(IMAGE_BASE + 0x1000)), Some(&"import thunk"));
    assert_eq!(
        reasons.get(&(IMAGE_BASE + 0x1010)),
        Some(&"deleting destructor")
    );
    assert_eq!(reasons.get(&(IMAGE_BASE + 0x1040)), Some(&"adjustor thunk"));
    assert!(!reasons.contains_key(&(IMAGE_BASE + 0x1060)));
}

#[test]
fn verified_callee_parser_extracts_free_and_member_signatures() {
    let free_cpp = "// ---- 0x140141280\nextern void* DAT_141a00000;\nvoid* FUN_140141280(void* table, const char** key) {\n  return table;\n}\n";
    let free = build_verified_callee(0x140141280, "core", "free_140141280", 48, free_cpp)
        .expect("free callee");
    assert!(!free.is_member);
    assert_eq!(free.owner_class, None);
    assert_eq!(
        free.cpp_signature,
        "void* FUN_140141280(void* table, const char** key)"
    );
    assert_eq!(
        free.extern_decl.as_deref(),
        Some("extern void* FUN_140141280(void* table, const char** key);")
    );
    assert!(free.compact_body.is_some());

    let member_cpp = "int Entity::FUN_140200100(float dt) const\n{\n  return 1;\n}\n";
    let member = build_verified_callee(0x140200100, "world", "Entity", 300, member_cpp)
        .expect("member callee");
    assert!(member.is_member);
    assert_eq!(member.owner_class.as_deref(), Some("Entity"));
    assert_eq!(member.extern_decl, None);
    assert!(member.compact_body.is_none());
}

#[test]
fn names_as_data_filters_placeholder_symbols() {
    assert!(!is_meaningful_symbol_name(""));
    assert!(!is_meaningful_symbol_name("FUN_140001000"));
    assert!(!is_meaningful_symbol_name("Entity::FUN_140001000"));
    assert!(!is_meaningful_symbol_name("thunk_FUN_140001000"));
    assert!(!is_meaningful_symbol_name("vfunc_12"));
    assert!(is_meaningful_symbol_name("Entity::Simulate"));
    assert!(is_meaningful_symbol_name("MaintainMainThread"));
}

#[test]
fn rtti_vtable_slots_scope_names_and_exemplars_by_lineage() {
    use super::class_layout::parse_direct_bases;
    use super::names_as_data::build_names_map;
    use super::verified_callees::VerifiedCalleeIndex;

    assert_eq!(
        parse_direct_bases("AI, ComponentHolder<AIBrain,Component>, SideInfo"),
        vec!["AI", "ComponentHolder<AIBrain,Component>", "SideInfo"]
    );

    let dir = tempfile::tempdir().expect("tempdir");
    let src = dir.path().join("export_src");
    std::fs::create_dir_all(&src).expect("export src");
    std::fs::write(
        src.join("functions.tsv"),
        "address\trva\tname\tbytes\towner\tattribution\tfile\tstatus\tcallers\n",
    )
    .expect("functions.tsv");
    std::fs::write(src.join("callgraph-functions.tsv"), "caller\tcallees\n").expect("cg");
    std::fs::write(
        src.join("rtti-classes.tsv"),
        concat!(
            "class\ttype_descriptor_va\tnum_bases\tdirect_bases\tancestors\tvftables\tattributed_functions\tfile\n",
            "BaseRefCount<1>\t0x141000010\t1\t\t0\t\t0\t\n",
            "OALBuffer\t0x141000020\t2\tBaseRefCount<1>, NoCopy\t1\t\t0\t\n",
            "RemoveSoftLinks<T>\t0x141000030\t2\tBaseRefCount<1>\t1\t\t0\t\n",
            "NetworkObject\t0x141000040\t3\tRemoveSoftLinks<T>, NetworkSimpleObject\t2\t\t0\t\n",
            "AI\t0x141000050\t4\tNetworkObject\t3\t\t0\t\n",
            "AIBrain\t0x141000060\t5\tAI, ComponentHolder<AIBrain,Component>\t4\t\t0\t\n",
            "AIAgent\t0x141000070\t6\tAIBrain\t5\t\t0\t\n",
            "AIGroup\t0x141000080\t5\tAI\t4\t\t0\t\n",
            "AISubgroup\t0x141000090\t5\tAI\t4\t\t0\t\n",
            "Sound::BaseBank<Sound::SoundCurve>\t0x1410000a0\t1\tNoCopy\t0\t\t0\t\n",
            "Sound::SoundCurveBank\t0x1410000b0\t2\tSound::BaseBank<Sound::SoundCurve>\t1\t\t0\t\n",
        ),
    )
    .expect("rtti-classes.tsv");
    std::fs::write(
        src.join("vtables.tsv"),
        concat!(
            "class\tvftable_rva\tthis_offset\tslot\tfunction_rva\tfunction\n",
            "BaseRefCount<1>\t0x2000\t0\t0\t0x10000\tBaseRefCount<1>::FUN_140010000\n",
            "BaseRefCount<1>\t0x2000\t0\t1\t0x10010\tBaseRefCount<1>::OnUnused\n",
            "OALBuffer\t0x2100\t0\t0\t0x11000\tOALBuffer::FUN_140011000\n",
            "OALBuffer\t0x2100\t0\t1\t0x11010\tOALBuffer::FUN_140011010\n",
            "NetworkObject\t0x2200\t0\t0\t0x12000\tNetworkObject::FUN_140012000\n",
            "NetworkObject\t0x2200\t0\t1\t0x12010\tNetworkObject::FUN_140012010\n",
            "NetworkObject\t0x2200\t0\t2\t0x12020\tNetworkObject::FUN_140012020\n",
            "AI\t0x2300\t0\t0\t0x13000\tAI::FUN_140013000\n",
            "AI\t0x2300\t0\t1\t0x13010\tAI::FUN_140013010\n",
            "AI\t0x2300\t0\t2\t0x13020\tAI::FUN_140013020\n",
            "AI\t0x2300\t0\t3\t0x13030\tAI::Think\n",
            "AIBrain\t0x2400\t0\t0\t0x14000\tAIBrain::FUN_140014000\n",
            "AIBrain\t0x2400\t0\t3\t0x14030\tAIBrain::FUN_140014030\n",
            "AIBrain\t0x2400\t0\t4\t0x14040\tAIBrain::Plan\n",
            "AIAgent\t0x2500\t0\t0\t0x15000\tAIAgent::FUN_140015000\n",
            "AIAgent\t0x2500\t0\t3\t0x15030\tAIAgent::FUN_140015030\n",
            "AIAgent\t0x2500\t0\t4\t0x15040\tAIAgent::FUN_140015040\n",
            "AIGroup\t0x2600\t0\t3\t0x16030\tAIGroup::FUN_140016030\n",
            "AISubgroup\t0x2700\t0\t3\t0x17030\tAISubgroup::FUN_140017030\n",
            "Sound::BaseBank<Sound::SoundCurve>\t0x2800\t0\t0\t0x18000\tSound::BaseBank::FUN_140018000\n",
            "Sound::SoundCurveBank\t0x2900\t0\t0\t0x19000\tSound::SoundCurveBank::FUN_140019000\n",
        ),
    )
    .expect("vtables.tsv");
    std::fs::write(src.join("rtti-tree.txt"), "").expect("rtti-tree");
    std::fs::write(src.join("data-references.tsv"), "function_va\treferrers\n").expect("refs");

    let db_path = dir.path().join("ghidra.db");
    rebyte_storage::build_ghidra_db(&src, &db_path, "test-pin", IMAGE_BASE).expect("build db");

    // 1. Names-as-Data propagates within the defining RTTI hierarchy only.
    let hints = build_names_map(&db_path, Some(&HashMap::new()));
    assert_eq!(
        hints.get(&(IMAGE_BASE + 0x11010)).map(|h| h.name.as_str()),
        Some("OnUnused"),
        "OALBuffer inherits slot 1 from BaseRefCount<1>"
    );
    assert_eq!(
        hints.get(&(IMAGE_BASE + 0x15030)).map(|h| h.name.as_str()),
        Some("Think"),
        "AIAgent inherits slot 3 from AI"
    );
    assert_eq!(
        hints.get(&(IMAGE_BASE + 0x15040)).map(|h| h.name.as_str()),
        Some("Plan"),
        "AIAgent inherits slot 4 from AIBrain"
    );
    assert!(
        !hints.contains_key(&(IMAGE_BASE + 0x19000)),
        "Sound::SoundCurveBank must not inherit unrelated slot names"
    );

    // 2. Verified vtable-slot exemplars never leak AIBrain into OALBuffer or SoundCurveBank,
    //    while matching true siblings (AIGroup <-> AISubgroup under AI).
    let layout = load_ghidra_layout_index(&db_path).expect("layout");
    let mut idx = VerifiedCalleeIndex::with_layout(layout);
    idx.insert(
        build_verified_callee(
            IMAGE_BASE + 0x14000,
            "ai",
            "AIBrain",
            40,
            "void AIBrain::FUN_140014000() {}",
        )
        .unwrap(),
    );
    idx.insert(
        build_verified_callee(
            IMAGE_BASE + 0x16030,
            "ai",
            "AIGroup",
            40,
            "void AIGroup::FUN_140016030() {}",
        )
        .unwrap(),
    );

    assert!(
        idx.exemplars_for(IMAGE_BASE + 0x11000, 2).is_empty(),
        "AIBrain must not leak as sibling exemplar into OALBuffer"
    );
    assert!(
        idx.exemplars_for(IMAGE_BASE + 0x19000, 2).is_empty(),
        "AIBrain must not leak as sibling exemplar into Sound::SoundCurveBank"
    );
    let ai_sibs = idx.exemplars_for(IMAGE_BASE + 0x17030, 2);
    assert_eq!(ai_sibs.len(), 1);
    assert_eq!(ai_sibs[0].unit_name, "AIGroup");
}

#[test]
fn callee_context_keeps_all_signatures_beyond_28_and_prioritizes_verified() {
    use super::callee_context::{CalleeEntry, render_callee_context};

    let mut entries = Vec::new();
    for i in 0..35u64 {
        let addr = IMAGE_BASE + 0x10000 + i * 0x10;
        let is_verified = i >= 33;
        entries.push(CalleeEntry {
            address: addr,
            size: 64,
            owner: "Core".to_string(),
            name_comment: None,
            verified: is_verified.then(|| VerifiedCallee {
                address: addr,
                area: "core".to_string(),
                unit_name: "Core".to_string(),
                size: 64,
                cpp_signature: format!("int FUN_{addr:x}(int x)"),
                extern_decl: Some(format!("extern int FUN_{addr:x}(int x);")),
                is_member: false,
                owner_class: None,
                compact_body: Some(format!("int FUN_{addr:x}(int x) {{ return x + 1; }}")),
                one_line_summary: "returns `x + 1`".to_string(),
            }),
            body: format!("int FUN_{addr:x}(int x)\n{{\n  return x;\n}}"),
            arity_hint: None,
        });
    }
    entries.sort_by_key(|e| (e.verified.is_none(), e.address));
    let rendered = render_callee_context(&entries);
    // All 35 callees (including > #28) must have their signature rendered.
    for i in 0..35u64 {
        let addr = IMAGE_BASE + 0x10000 + i * 0x10;
        assert!(
            rendered.contains(&format!("{addr:#x}")),
            "missing callee #{i} ({addr:#x})"
        );
    }
    // Verified callees appear before unverified ones and emit a canonical declaration kit block.
    assert!(
        rendered.contains("### Canonical Verified Declarations"),
        "{rendered}"
    );
    assert!(
        rendered.contains(&format!(
            "extern int FUN_{:x}(int x);",
            IMAGE_BASE + 0x10000 + 33 * 0x10
        )),
        "{rendered}"
    );
    let verified_pos = rendered
        .find(&format!("{:#x}", IMAGE_BASE + 0x10000 + 33 * 0x10))
        .unwrap();
    let unverified_pos = rendered
        .find(&format!("{:#x}", IMAGE_BASE + 0x10000))
        .unwrap();
    assert!(verified_pos < unverified_pos);
}

#[test]
fn names_as_data_and_mined_context_cover_all_six_provenance_tiers() {
    use super::mined_context::format_mined_context_in;
    use super::names_as_data::build_names_map;

    let dir = tempfile::tempdir().expect("tempdir");
    let src = dir.path().join("export_src");
    std::fs::create_dir_all(src.join("classes")).unwrap();
    std::fs::write(
        src.join("functions.tsv"),
        concat!(
            "address\trva\tname\tbytes\towner\tattribution\tfile\tstatus\tcallers\n",
            "0x140001000\t0x1000\tInitSqf\t48\tInitModule\trtti\tclasses/Init.c\tok\t0\n",
            "0x140002000\t0x2000\tFUN_140002000\t32\t\t\tclasses/Init.c\tok\t1\n",
            "0x140003000\t0x3000\tFUN_140003000\t32\tForEachF<`public:_void___cdecl_Tank::Fire(int)___ptr64'::`9'::<lambda_1>_>\trtti\tclasses/Tank.c\tok\t1\n",
            "0x140004000\t0x4000\tFUN_140004000\t32\tTank\trtti\tclasses/Tank.c\tok\t1\n",
            "0x140005000\t0x5000\tFUN_140005000\t32\tTank\trtti\tclasses/Tank.c\tok\t1\n",
        ),
    )
    .unwrap();
    std::fs::write(src.join("callgraph-functions.tsv"), "caller\tcallees\n").unwrap();
    std::fs::write(
        src.join("vtables.tsv"),
        "class\tvftable_rva\tthis_offset\tslot\tfunction_rva\tfunction\n",
    )
    .unwrap();
    std::fs::write(
        src.join("rtti-classes.tsv"),
        concat!(
            "class\ttype_descriptor_va\tnum_bases\tdirect_bases\tancestors\tvftables\tattributed_functions\tfile\n",
            "Tank\t0x141000010\t0\t\t0\t\t2\t\n",
            "ForEachF<`public:_void___cdecl_Tank::Fire(int)___ptr64'::`9'::<lambda_1>_>\t0x141000020\t0\t\t0\t\t1\t\n",
        ),
    )
    .unwrap();
    std::fs::write(src.join("rtti-tree.txt"), "").unwrap();
    std::fs::write(src.join("data-references.tsv"), "function_va\treferrers\n").unwrap();
    std::fs::write(
        src.join("strings.tsv"),
        concat!(
            "rva\ttype\tlength\treferencing_functions\tstring\n",
            "0x20000\tascii\t26\tFUN_140004000@0x4000\tW:\\C_branch\\lib\\tank.cpp\n",
            "0x20040\tascii\t17\tFUN_140005000@0x5000\tTurretStabilizer\n",
        ),
    )
    .unwrap();
    std::fs::write(
        src.join("classes/Init.c"),
        "// ---- InitModule::InitSqf | VA 0x140001000\n\
         void InitSqf() { FUN_1402e74a0(&b, &DAT_141000000, \"allUnits\", FUN_140002000, \"Lists all units\", \"allUnits\", \"1.0\", \"\", \"Groups\", 0); }\n\
         // ---- FUN_140002000 | VA 0x140002000\n\
         void FUN_140002000() {}\n",
    )
    .unwrap();
    std::fs::write(
        src.join("classes/Tank.c"),
        "// ---- FUN_140003000 | VA 0x140003000\n\
         void FUN_140003000() {}\n\
         // ---- Tank::FUN_140004000 | VA 0x140004000\n\
         void FUN_140004000(Tank *this) { FUN_140146520(&k, \"fuelCapacity\"); FUN_14037ffd0(ar, &k, (float *)(this + 0x30)); }\n\
         // ---- Tank::FUN_140005000 | VA 0x140005000\n\
         void FUN_140005000() {}\n",
    )
    .unwrap();

    let db_path = dir.path().join("analysis.db");
    rebyte_storage::build_ghidra_db(&src, &db_path, "pin", IMAGE_BASE).unwrap();

    let hints = build_names_map(&db_path, None);
    assert_eq!(hints[&0x140001000].origin, NameOrigin::GhidraSymbol);
    assert_eq!(hints[&0x140002000].origin, NameOrigin::SqfCommand);
    assert_eq!(hints[&0x140002000].name, "sqf::allUnits");
    assert_eq!(hints[&0x140003000].origin, NameOrigin::RttiLambdaOwner);
    assert_eq!(hints[&0x140003000].name, "public: void Tank::Fire(int)");
    assert_eq!(hints[&0x140004000].origin, NameOrigin::SourceFile);
    assert_eq!(hints[&0x140004000].name, "lib/tank.cpp");
    assert_eq!(hints[&0x140005000].origin, NameOrigin::UniqueString);
    assert_eq!(hints[&0x140005000].name, "\"TurretStabilizer\"");

    let sqf_ctx = format_mined_context_in(&db_path, 0x140002000, "");
    assert!(sqf_ctx.contains("allUnits"), "{sqf_ctx}");
    assert!(sqf_ctx.contains("Lists all units"), "{sqf_ctx}");

    let tank_ctx = format_mined_context_in(&db_path, 0x140004000, "Tank");
    assert!(
        tank_ctx.contains("W:\\C_branch\\lib\\tank.cpp"),
        "{tank_ctx}"
    );
    assert!(tank_ctx.contains("Tank::Fire(int)"), "{tank_ctx}");
    assert!(tank_ctx.contains("fuelCapacity"), "{tank_ctx}");
}

#[test]
fn call_arity_census_detects_win64_arg_registers_and_callee_summary_extracts_traits() {
    // Caller bytes at 0x140001000:
    //   mov rcx, rdi          (48 89 f9)
    //   mov edx, 5            (ba 05 00 00 00)
    //   movss xmm2, xmm0      (f3 0f 10 d0)
    //   call 0x140002000      (e8 <rel32>)
    //   ret                   (c3)
    let caller_va = 0x140001000u64;
    let target_va = 0x140002000u64;
    let mut code = vec![
        0x48, 0x89, 0xf9, // mov rcx, rdi
        0xba, 0x05, 0x00, 0x00, 0x00, // mov edx, 5
        0xf3, 0x0f, 0x10, 0xd0, // movss xmm2, xmm0
        0xe8, // call rel32
    ];
    let next_rip = caller_va + code.len() as u64 + 4;
    let rel = (target_va as i64 - next_rip as i64) as i32;
    code.extend_from_slice(&rel.to_le_bytes());
    code.push(0xc3);

    let mut census = ArityCensus::default();
    scan_caller_bytes(caller_va, &code, target_va, &mut census);
    assert_eq!(census.sites, 1);
    assert!(census.int_slots.contains(&0) && census.int_slots.contains(&1)); // RCX, RDX
    assert!(census.float_slots.contains(&2)); // XMM2
    assert!(!census.uses_stack_args);

    let hint = census.format_hint().expect("arity hint");
    assert!(hint.contains("1 site"), "{hint}");
    assert!(hint.contains("RCX, RDX"), "{hint}");
    assert!(hint.contains("XMM2"), "{hint}");

    let summary = summarize_verified_body(
        "int Foo::FUN_140009000(int n)",
        "int Foo::FUN_140009000(int n) {\n  for (int i = 0; i < n; ++i) {\n    _InterlockedIncrement(&DAT_141234560);\n    FUN_140008000(i);\n  }\n  return n + 1;\n}",
        0x140009000,
    );
    assert!(summary.contains("atomic"), "{summary}");
    assert!(summary.contains("loop"), "{summary}");
    assert!(summary.contains("FUN_140008000"), "{summary}");
    assert!(summary.contains("DAT_141234560"), "{summary}");
    assert!(summary.contains("returns `n + 1`"), "{summary}");
}

#[test]
fn format_inlined_helpers_surfaces_inlined_runs_from_analysis_db() {
    let dir = tempfile::tempdir().expect("tempdir");
    let src = dir.path().join("export_src");
    std::fs::create_dir_all(src.join("classes")).unwrap();
    std::fs::write(
        src.join("functions.tsv"),
        concat!(
            "address\trva\tname\tbytes\towner\tattribution\tfile\tstatus\tcallers\n",
            "0x140007000\t0x7000\tFUN_140007000\t1200\tFoo\trtti\tclasses/Foo.c\tok\t1\n",
        ),
    )
    .unwrap();
    std::fs::write(src.join("callgraph-functions.tsv"), "caller\tcallees\n").unwrap();
    std::fs::write(
        src.join("vtables.tsv"),
        "class\tvftable_rva\tthis_offset\tslot\tfunction_rva\tfunction\n",
    )
    .unwrap();
    std::fs::write(
        src.join("rtti-classes.tsv"),
        "class\ttype_descriptor_va\tnum_bases\tdirect_bases\tancestors\tvftables\tattributed_functions\tfile\n",
    )
    .unwrap();
    std::fs::write(src.join("rtti-tree.txt"), "").unwrap();
    std::fs::write(src.join("data-references.tsv"), "function_va\treferrers\n").unwrap();
    std::fs::write(
        src.join("strings.tsv"),
        "rva\ttype\tlength\treferencing_functions\tstring\n",
    )
    .unwrap();
    std::fs::write(
        src.join("classes/Foo.c"),
        "// ---- Foo::FUN_140007000 | VA 0x140007000\n\
         void FUN_140007000(void *p) {\n\
           LOCK(); FUN_140141280(p); FUN_1401437e0(p, 8);\n\
         }\n",
    )
    .unwrap();

    let db_path = dir.path().join("analysis.db");
    rebyte_storage::build_ghidra_db(&src, &db_path, "pin", IMAGE_BASE).unwrap();

    let hints = format_inlined_helpers_in(&db_path, 0x140007000);
    assert!(hints.contains("Inlined Engine Primitives"), "{hints}");
    assert!(
        hints.contains("~RStringB") && hints.contains("engine/primitives.h"),
        "{hints}"
    );
    assert!(
        hints.contains("LOCK_refcount") && hints.contains("AutoArray_realloc"),
        "{hints}"
    );
    assert!(format_inlined_helpers_in(&db_path, 0x140009999).is_empty());
}
