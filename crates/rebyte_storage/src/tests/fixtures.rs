//! Shared test fixtures and helpers for `rebyte_storage` tests.

use std::path::Path;

use tempfile::TempDir;

use crate::{Error, FunctionRow, FunctionState, UnitDoc};

pub(super) fn write_file(dir: &Path, rel: &str, content: &str) {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, content).unwrap();
}

pub(super) fn is_sql_error(err: &Error) -> bool {
    matches!(err, Error::Sql { .. })
}

pub(super) fn sample_unit() -> UnitDoc {
    UnitDoc {
        area: "ai-brain".to_string(),
        stem: "SuppressCache".to_string(),
        class_name: "SuppressCache".to_string(),
        rows: vec![
            FunctionRow {
                address: 0x1413ac8e0,
                bytes: 236,
                state: FunctionState::Equivalent,
                source: "src/ai-brain/SuppressCache.cpp".to_string(),
                symbol: "?FUN_1413ac8e0@SuppressCache@@QEAAXXZ".to_string(),
                flags: "".to_string(),
                waiver: vec![0x1413aca6b, 0x1413aca67, 0x1413aca67],
                updated_at: 1_700_000_000,
            },
            FunctionRow {
                address: 0x1413ab8ac,
                bytes: 9,
                state: FunctionState::Generated,
                source: "src/ai-brain/SuppressCache.cpp".to_string(),
                symbol: "".to_string(),
                flags: "".to_string(),
                waiver: vec![],
                updated_at: 1_700_000_000,
            },
        ],
    }
}

pub(super) fn build_synthetic_export_dir() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write_file(
        root,
        "functions.tsv",
        "rva\tname\tbytes\towner\tattribution\tfile\tstatus\n\
         0x22e9e0\tFUN_14022e9e0\t9\tObjectColored\tvtable\tclasses/ObjectColored.c\tok\n\
         0x22e9f0\tFUN_14022e9f0\t29\tObjectColored\tvtable\tclasses/ObjectColored.c\tok\n\
         0x1000\tFUN_140001000\t479\t\t\tunattributed/rva_0000000.c\tok\n",
    );
    write_file(
        root,
        "callgraph-functions.tsv",
        "rva\tname\towner\tbytes\tcallers\tcallees\tcallee_rvas\n\
         0x22e9e0\tFUN_14022e9e0\tObjectColored\t9\t4\t1\t0x22e9f0\n\
         0x22e9f0\tFUN_14022e9f0\tObjectColored\t29\t1\t0\t\n\
         0x1000\tFUN_140001000\t\t479\t2\t2\t0x22e9e0,0x22e9f0\n",
    );
    write_file(
        root,
        "vtables.tsv",
        "class\tvftable_rva\tthis_offset\tslot\tfunction_rva\tfunction\n\
         ObjectColored\t0x1ba5cb0\t0\t164\t0x22e9f0\tObjectColored::FUN_14022e9f0\n\
         ObjectColored\t0x1ba5cb0\t0\t165\t0x22e9e0\tObjectColored::FUN_14022e9e0\n\
         ObjectColored\t0x1ba5d00\t0x18\t0\t0x1000\tFUN_140001000\n",
    );
    write_file(
        root,
        "rtti-classes.tsv",
        "class\ttype_descriptor_rva\tnum_bases\tdirect_bases\tancestors\tvftables(rva:offset:slots)\tattributed_functions\tfile\n\
         ObjectColored\t0x21820f0\t2\tObject\t1\t0x1ba5cb0:0:2\t2\tclasses/ObjectColored.c\n",
    );
    write_file(
        root,
        "rtti-tree.txt",
        "Object\n  ObjectColored  [vftable 0x1ba5cb0 +0, 2 slots]\n",
    );
    write_file(
        root,
        "data-references.tsv",
        "function_rva\treferrer_rva\n\
         0x22e9e0\t0x18a429c\n\
         0x22e9e0\t0x18a42a0\n",
    );
    write_file(
        root,
        "classes/ObjectColored.c",
        "// arma3_x64.exe: 2 functions\n\n\
         // ---- ObjectColored::FUN_14022e9e0 | VA 0x14022e9e0 | RVA 0x22e9e0 | 9 bytes\n\n\
         uint ObjectColored::FUN_14022e9e0(void *this, uint p2) { return p2; }\n\n\
         // ---- ObjectColored::FUN_14022e9f0 | VA 0x14022e9f0 | RVA 0x22e9f0 | 29 bytes\n\n\
         uint ObjectColored::FUN_14022e9f0(void *this) { return 0; }\n",
    );
    write_file(
        root,
        "unattributed/rva_0000000.c",
        "// ---- FUN_140001000 | VA 0x140001000 | RVA 0x1000 | 479 bytes\n\n\
         void FUN_140001000(void) {}\n",
    );
    dir
}
