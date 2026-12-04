use super::*;
use crate::engines::binary::object_file::{Reloc, Section, Symbol, write_coff};

fn object(code: &[u8], debug: &[u8], reloc_symbol: &str) -> Vec<u8> {
    let sections = vec![
        Section {
            name: ".text$mn".to_string(),
            data: code.to_vec(),
            flags: 0x6050_0020,
            relocs: vec![Reloc {
                offset: 1,
                symbol: 1,
                kind: 4,
            }],
        },
        Section {
            name: ".debug$S".to_string(),
            data: debug.to_vec(),
            flags: 0x4210_0040,
            relocs: Vec::new(),
        },
    ];
    let symbols = vec![
        Symbol {
            name: "f".to_string(),
            value: 0,
            section: 1,
            kind: 0x20,
            storage: 2,
        },
        Symbol {
            name: reloc_symbol.to_string(),
            value: 0,
            section: 0,
            kind: 0x20,
            storage: 2,
        },
    ];
    write_coff(&sections, &symbols)
}

#[test]
fn identity_ignores_debug_sections_only() {
    let stock = object(&[0xe8, 0, 0, 0, 0, 0xc3], b"Z:\\stock\\cl.exe", "g");
    let traced = object(&[0xe8, 0, 0, 0, 0, 0xc3], b"Z:\\staged\\cl.exe", "g");
    let identity = compare_objects(&stock, &traced).unwrap();
    assert_eq!(identity.sections_checked, 1);
    assert_eq!(identity.code_bytes, 6);
}

#[test]
fn identity_reports_code_and_relocation_differences() {
    let stock = object(&[0xe8, 0, 0, 0, 0, 0xc3], b"", "g");
    let changed_code = object(&[0xe8, 0, 0, 0, 0, 0x90], b"", "g");
    let error = compare_objects(&stock, &changed_code).unwrap_err();
    assert!(error.contains("bytes differ at +0x5"), "{error}");
    let changed_reloc = object(&[0xe8, 0, 0, 0, 0, 0xc3], b"", "h");
    assert!(compare_objects(&stock, &changed_reloc).is_err());
}

#[test]
fn traced_compiles_always_run_single_threaded() {
    let input = CompileInput {
        source: PathBuf::from("/tmp/x.cpp"),
        includes: Vec::new(),
        flags: "/O2 /GS- /fp:fast".to_string(),
    };
    let native = compile_arguments(&input, Path::new("/tmp/x.obj"), false);
    assert_eq!(native.iter().filter(|a| *a == "/cgthreads1").count(), 1);
    let wine = compile_arguments(&input, Path::new("/tmp/x.obj"), true);
    assert_eq!(wine.iter().filter(|a| *a == "/cgthreads1").count(), 1);
}
