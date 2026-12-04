use std::collections::HashMap;

use super::globals::{check_globals_and_rdata, data_symbol_address};
use super::unwind::{
    UNW_FLAG_EHANDLER, UNW_FLAG_UHANDLER, check_unwind_metadata, parse_unwind_info,
};
use super::vtables::check_vtables_with_lookup;
use super::{FindingSeverity, NonCodeCategory, NonCodeReport, inspect_object};
use crate::engines::binary::object_file::{CODE, ObjectFile, Reloc, Section, Symbol};
use crate::engines::binary::orig_image::OrigImage;
use rebyte_core::project::DEFAULT_X64_IMAGE_BASE as IMAGE_BASE;
use rebyte_storage::{GhidraVtable, GhidraVtableSlot};

const TEXT_RVA: u32 = 0x1000;
const RDATA_RVA: u32 = 0x2000;
const DATA_RVA: u32 = 0x3000;
const PDATA_RVA: u32 = 0x4000;

/// Builds a synthetic PE32+ image with `.text` (`+0x1000`), `.rdata` (`+0x2000`),
/// `.data` (`+0x3000`), and `.pdata` (`+0x4000`) plus DataDirectory[3] pointing to `.pdata`.
fn build_test_pe(text: &[u8], rdata: &[u8], data_sec: &[u8], pdata: &[u8]) -> OrigImage {
    let mut pe = vec![0u8; 0x2000];
    pe[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    let pe_off = 0x80usize;
    pe[pe_off..pe_off + 4].copy_from_slice(b"PE\0\0");
    pe[pe_off + 4..pe_off + 6].copy_from_slice(&0x8664u16.to_le_bytes());
    pe[pe_off + 6..pe_off + 8].copy_from_slice(&4u16.to_le_bytes());
    let opt_size: u16 = 0xf0;
    pe[pe_off + 20..pe_off + 22].copy_from_slice(&opt_size.to_le_bytes());

    let opt = pe_off + 24;
    pe[opt..opt + 2].copy_from_slice(&0x20bu16.to_le_bytes()); // PE32+
    pe[opt + 24..opt + 32].copy_from_slice(&IMAGE_BASE.to_le_bytes());
    if !pdata.is_empty() {
        pe[opt + 136..opt + 140].copy_from_slice(&PDATA_RVA.to_le_bytes());
        pe[opt + 140..opt + 144].copy_from_slice(&(pdata.len() as u32).to_le_bytes());
    }

    let specs = [
        (b".text\0\0\0", TEXT_RVA, 0x400usize, text, 0x6000_0020u32),
        (b".rdata\0\0", RDATA_RVA, 0x800, rdata, 0x4000_0040),
        (b".data\0\0\0", DATA_RVA, 0xc00, data_sec, 0xc000_0040),
        (b".pdata\0\0", PDATA_RVA, 0x1000, pdata, 0x4000_0040),
    ];
    let sec_table = opt + opt_size as usize;
    for (idx, (name, rva, raw_off, bytes, flags)) in specs.iter().enumerate() {
        let at = sec_table + idx * 40;
        pe[at..at + 8].copy_from_slice(*name);
        pe[at + 8..at + 12].copy_from_slice(&0x400u32.to_le_bytes());
        pe[at + 12..at + 16].copy_from_slice(&rva.to_le_bytes());
        pe[at + 16..at + 20].copy_from_slice(&0x400u32.to_le_bytes());
        pe[at + 20..at + 24].copy_from_slice(&(*raw_off as u32).to_le_bytes());
        pe[at + 36..at + 40].copy_from_slice(&flags.to_le_bytes());
        pe[*raw_off..*raw_off + bytes.len()].copy_from_slice(bytes);
    }
    OrigImage::from_bytes(pe).expect("parse synthetic PE")
}

fn sym(name: &str, value: u32, section: i16, kind: u16, storage: u8) -> Option<Symbol> {
    Some(Symbol {
        name: name.to_string(),
        value,
        section,
        kind,
        storage,
    })
}

fn make_vtable_fixture(
    include_rtti_col: bool,
    slot_symbols: &[&str],
    orig_include_col: bool,
) -> (OrigImage, ObjectFile, Vec<GhidraVtable>) {
    let vftable_rva = RDATA_RVA as u64 + 0x20;
    let vftable_va = IMAGE_BASE + vftable_rva;
    let col_rva = RDATA_RVA as u64 + 0x100;
    let col_va = IMAGE_BASE + col_rva;
    let fn0_va = IMAGE_BASE + TEXT_RVA as u64 + 0x10;
    let fn1_va = IMAGE_BASE + TEXT_RVA as u64 + 0x30;
    let purecall_va = IMAGE_BASE + TEXT_RVA as u64 + 0x50;

    let mut rdata = vec![0u8; 0x200];
    if orig_include_col {
        rdata[0x18..0x20].copy_from_slice(&col_va.to_le_bytes());
        rdata[0x100..0x104].copy_from_slice(&1u32.to_le_bytes()); // COL_SIG_REV1
    }
    rdata[0x20..0x28].copy_from_slice(&fn0_va.to_le_bytes());
    rdata[0x28..0x30].copy_from_slice(&fn1_va.to_le_bytes());
    rdata[0x30..0x38].copy_from_slice(&purecall_va.to_le_bytes());
    let orig = build_test_pe(&[0xc3; 0x80], &rdata, &[], &[]);

    let vft_offset = if include_rtti_col { 8u32 } else { 0u32 };
    let sec_len = vft_offset as usize + slot_symbols.len() * 8;
    let mut symbols = vec![
        sym("??_7TestWidget@@6B@", vft_offset, 1, 0, 2),
        sym("??_R4TestWidget@@6B@", 0, 0, 0, 2),
    ];
    let mut relocs = Vec::new();
    if include_rtti_col {
        relocs.push(Reloc {
            offset: 0,
            symbol: 1,
            kind: 1,
        });
    }
    for (idx, name) in slot_symbols.iter().enumerate() {
        let sym_idx = symbols.len() as u32;
        symbols.push(sym(name, 0, 0, 0x20, 2));
        relocs.push(Reloc {
            offset: vft_offset + (idx as u32) * 8,
            symbol: sym_idx,
            kind: 1,
        });
    }
    let coff = ObjectFile::new(
        vec![Section {
            name: ".rdata".to_string(),
            data: vec![0u8; sec_len],
            flags: 0x4000_0040,
            relocs,
        }],
        symbols,
    );
    let expected = vec![GhidraVtable {
        id: 1,
        class_name: "TestWidget".to_string(),
        vftable_va,
        vftable_rva,
        this_offset: 0,
        slots: vec![
            GhidraVtableSlot {
                slot: 0,
                function_va: fn0_va,
                function_rva: fn0_va - IMAGE_BASE,
                function: format!("FUN_{fn0_va:x}"),
            },
            GhidraVtableSlot {
                slot: 1,
                function_va: fn1_va,
                function_rva: fn1_va - IMAGE_BASE,
                function: format!("FUN_{fn1_va:x}"),
            },
            GhidraVtableSlot {
                slot: 2,
                function_va: purecall_va,
                function_rva: purecall_va - IMAGE_BASE,
                function: "_purecall".to_string(),
            },
        ],
    }];
    (orig, coff, expected)
}

#[test]
fn vtable_matching_slots_and_rtti_col_pass() {
    let fn0 = format!("?FUN_{:x}@TestWidget@@UEAAXXZ", IMAGE_BASE + 0x1010);
    let (orig, coff, expected) = make_vtable_fixture(
        true,
        &[&fn0, "?vpad_s0_1@TestWidget@@UEAAXXZ", "_purecall"],
        true,
    );
    let undec = HashMap::new();
    let (counts, findings) =
        check_vtables_with_lookup("TestWidget", &coff, &orig, &undec, &mut |_| {
            Ok(expected.clone())
        })
        .expect("vtable check");
    assert_eq!(
        (counts.checked, counts.matched, counts.mismatches),
        (1, 1, 0)
    );
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn vtable_detects_slot_count_target_purecall_and_missing_rtti_col_mismatches() {
    // 1. Slot count mismatch (2 slots instead of 3).
    let fn0 = format!("?FUN_{:x}@TestWidget@@UEAAXXZ", IMAGE_BASE + 0x1010);
    let fn1 = format!("?FUN_{:x}@TestWidget@@UEAAXXZ", IMAGE_BASE + 0x1030);
    let (orig, coff_short, expected) = make_vtable_fixture(true, &[&fn0, &fn1], true);
    let (counts, findings) = check_vtables_with_lookup(
        "TestWidget",
        &coff_short,
        &orig,
        &HashMap::new(),
        &mut |_| Ok(expected.clone()),
    )
    .expect("check short");
    assert_eq!(counts.mismatches, 1);
    assert!(
        findings
            .iter()
            .any(|f| f.detail.contains("slot count mismatch"))
    );

    // 2. Wrong FUN target in slot 1 + missing RTTI COL + wrong _purecall in slot 0.
    let wrong_fn1 = format!("?FUN_{:x}@TestWidget@@UEAAXXZ", IMAGE_BASE + 0x1099);
    let (orig, coff_bad, expected) =
        make_vtable_fixture(false, &["_purecall", &wrong_fn1, "_purecall"], true);
    let (counts, findings) =
        check_vtables_with_lookup("TestWidget", &coff_bad, &orig, &HashMap::new(), &mut |_| {
            Ok(expected.clone())
        })
        .expect("check bad");
    assert_eq!(counts.mismatches, 1);
    assert!(
        findings.iter().any(|f| f.detail.contains("_purecall")),
        "{findings:?}"
    );
    assert!(
        findings
            .iter()
            .any(|f| f.detail.contains("slot 1 target mismatch")),
        "{findings:?}"
    );
    assert!(
        findings
            .iter()
            .any(|f| f.detail.contains("RTTI Complete Object Locator")),
        "{findings:?}"
    );
}

#[test]
fn globals_and_rdata_verify_bytes_relocations_and_constants() {
    assert_eq!(
        data_symbol_address("?DAT_140003000@@3HA"),
        Some(0x140003000)
    );
    assert_eq!(data_symbol_address("PTR_140003010"), Some(0x140003010));
    assert_eq!(data_symbol_address("?FUN_140001000@@YAXXZ"), None);
    assert_eq!(data_symbol_address("??_7DAT_140003000@@6B@"), None);

    let dat_va = IMAGE_BASE + DATA_RVA as u64;
    let target_fn_va = IMAGE_BASE + TEXT_RVA as u64 + 0x20;
    let mut data_sec = vec![0u8; 0x40];
    data_sec[0..4].copy_from_slice(&0x1122_3344u32.to_le_bytes());
    data_sec[4..8].copy_from_slice(&0x5566_7788u32.to_le_bytes());
    data_sec[8..16].copy_from_slice(&target_fn_va.to_le_bytes());
    data_sec[16..24].copy_from_slice(&0xdead_beef_cafe_babeu64.to_le_bytes());

    let mut rdata = vec![0u8; 0x40];
    rdata[0..4].copy_from_slice(&1.0f32.to_le_bytes());
    rdata[8..14].copy_from_slice(b"hello\0");

    let orig = build_test_pe(&[0xc3; 0x40], &rdata, &data_sec, &[]);

    // Matching DAT_140003000 (literal bytes + addressed pointer reloc + local relocatable slot)
    // plus matching `__real@3f800000` and `??_C@` string literal.
    let mut compiled_dat = vec![0u8; 24];
    compiled_dat[0..4].copy_from_slice(&0x1122_3344u32.to_le_bytes());
    compiled_dat[4..8].copy_from_slice(&0x5566_7788u32.to_le_bytes());
    // Offsets 8..16 relocated to target_fn_va; offsets 16..24 relocated to non-addressed local sym.
    let matching_coff = ObjectFile::new(
        vec![
            Section {
                name: ".data".to_string(),
                data: compiled_dat.clone(),
                flags: 0xc000_0040,
                relocs: vec![
                    Reloc {
                        offset: 8,
                        symbol: 1,
                        kind: 1,
                    },
                    Reloc {
                        offset: 16,
                        symbol: 2,
                        kind: 1,
                    },
                ],
            },
            Section {
                name: ".rdata".to_string(),
                data: [1.0f32.to_le_bytes().as_slice(), b"hello\0"].concat(),
                flags: 0x4000_0040,
                relocs: Vec::new(),
            },
        ],
        vec![
            sym(&format!("DAT_{dat_va:x}"), 0, 1, 0, 2),
            sym(&format!("?FUN_{target_fn_va:x}@@YAXXZ"), 0, 0, 0x20, 2),
            sym("local_helper_ptr", 0, 0, 0, 3),
            sym("__real@3f800000", 0, 2, 0, 2),
            sym("??_C@_05CJBACGOM@hello@", 4, 2, 0, 2),
        ],
    );
    let (counts, findings) = check_globals_and_rdata("GlobalsUnit", &matching_coff, &orig);
    assert_eq!(
        (counts.checked, counts.matched, counts.mismatches),
        (3, 3, 0)
    );
    assert!(findings.is_empty(), "{findings:?}");

    // Planted mismatches: mutated literal byte + wrong relocated target + unknown `.rdata` string.
    let mut mutated_dat = compiled_dat;
    mutated_dat[1] ^= 0xff;
    let bad_coff = ObjectFile::new(
        vec![
            Section {
                name: ".data".to_string(),
                data: mutated_dat,
                flags: 0xc000_0040,
                relocs: vec![Reloc {
                    offset: 8,
                    symbol: 1,
                    kind: 1,
                }],
            },
            Section {
                name: ".rdata".to_string(),
                data: b"typo_string\0".to_vec(),
                flags: 0x4000_0040,
                relocs: Vec::new(),
            },
        ],
        vec![
            sym(&format!("DAT_{dat_va:x}"), 0, 1, 0, 2),
            sym(
                &format!("?FUN_{:x}@@YAXXZ", target_fn_va + 0x10),
                0,
                0,
                0x20,
                2,
            ),
            sym("??_C@_0M@TYPO@typo_string@", 0, 2, 0, 2),
        ],
    );
    let (counts, findings) = check_globals_and_rdata("GlobalsUnit", &bad_coff, &orig);
    assert_eq!((counts.checked, counts.mismatches), (2, 2));
    assert!(
        findings
            .iter()
            .any(|f| f.detail.contains("relocated pointer mismatch")),
        "{findings:?}"
    );
    assert!(
        findings.iter().any(|f| f.detail.contains("byte mismatch")),
        "{findings:?}"
    );
    assert!(
        findings
            .iter()
            .any(|f| f.detail.contains("read-only `.rdata` constant")),
        "{findings:?}"
    );
}

#[test]
fn unwind_info_parser_and_pdata_cross_checks_catch_eh_and_stack_mismatches() {
    // 1. Parser test: version=1, EHANDLER|UHANDLER, prolog=8, 3 codes:
    //    slot 0: UWOP_ALLOC_SMALL (info=4 => 40 B)
    //    slot 1..3: UWOP_ALLOC_LARGE (info=0, next u16=16 => 128 B)
    let raw = [
        (1u8) | ((UNW_FLAG_EHANDLER | UNW_FLAG_UHANDLER) << 3),
        8,
        3,
        0,
        4,
        (4 << 4) | 2,
        8,
        1,
        16,
        0,
    ];
    let parsed = parse_unwind_info(&raw).expect("valid unwind info");
    assert!(parsed.has_ehandler && parsed.has_uhandler);
    assert_eq!(parsed.size_of_prolog, 8);
    assert_eq!(parsed.stack_alloc_bytes, 168);
    assert!(parse_unwind_info(&[0, 0, 0, 0]).is_none()); // invalid version 0
    assert!(parse_unwind_info(&[1, 4, 2, 0, 4, 1]).is_none()); // truncated codes

    // Build orig PE with two functions:
    //   fn_plain (+0x00): framed non-EH (prolog=4, alloc=40 B)
    //   fn_eh    (+0x20): framed EH (EHANDLER|UHANDLER, prolog=4, alloc=40 B)
    let fn_plain_va = IMAGE_BASE + TEXT_RVA as u64;
    let fn_eh_va = IMAGE_BASE + TEXT_RVA as u64 + 0x20;
    let unwind_plain_rva = RDATA_RVA;
    let unwind_eh_rva = RDATA_RVA + 0x20;

    let mut rdata = vec![0u8; 0x80];
    // Plain UNWIND_INFO: version=1, flags=0, prolog=4, codes=1 (UWOP_ALLOC_SMALL info=4 => 40B)
    rdata[0..6].copy_from_slice(&[1, 4, 1, 0, 4, (4 << 4) | 2]);
    // EH UNWIND_INFO: version=1, flags=EHANDLER|UHANDLER, prolog=4, codes=1 (40B)
    rdata[0x20..0x26].copy_from_slice(&[
        1 | ((UNW_FLAG_EHANDLER | UNW_FLAG_UHANDLER) << 3),
        4,
        1,
        0,
        4,
        (4 << 4) | 2,
    ]);

    let mut pdata = Vec::new();
    for (start_rva, end_rva, unw_rva) in [
        (TEXT_RVA, TEXT_RVA + 0x10, unwind_plain_rva),
        (TEXT_RVA + 0x20, TEXT_RVA + 0x30, unwind_eh_rva),
    ] {
        pdata.extend_from_slice(&start_rva.to_le_bytes());
        pdata.extend_from_slice(&end_rva.to_le_bytes());
        pdata.extend_from_slice(&unw_rva.to_le_bytes());
    }
    let orig = build_test_pe(&[0xc3; 0x40], &rdata, &[], &pdata);

    let build_unwind_coff = |xdata_plain: &[u8], xdata_eh: &[u8]| -> ObjectFile {
        let mut xdata = Vec::new();
        let plain_off = 0u32;
        xdata.extend_from_slice(xdata_plain);
        while xdata.len() % 4 != 0 {
            xdata.push(0);
        }
        let eh_off = xdata.len() as u32;
        xdata.extend_from_slice(xdata_eh);

        let mut pdata_bytes = vec![0u8; 24];
        pdata_bytes[8..12].copy_from_slice(&plain_off.to_le_bytes());
        pdata_bytes[20..24].copy_from_slice(&eh_off.to_le_bytes());
        ObjectFile::new(
            vec![
                Section {
                    name: ".text".to_string(),
                    data: vec![0xc3; 0x40],
                    flags: 0x6000_0000 | CODE,
                    relocs: Vec::new(),
                },
                Section {
                    name: ".xdata".to_string(),
                    data: xdata,
                    flags: 0x4000_0040,
                    relocs: Vec::new(),
                },
                Section {
                    name: ".pdata".to_string(),
                    data: pdata_bytes,
                    flags: 0x4000_0040,
                    relocs: vec![
                        Reloc {
                            offset: 0,
                            symbol: 0,
                            kind: 3,
                        },
                        Reloc {
                            offset: 8,
                            symbol: 2,
                            kind: 3,
                        },
                        Reloc {
                            offset: 12,
                            symbol: 1,
                            kind: 3,
                        },
                        Reloc {
                            offset: 20,
                            symbol: 2,
                            kind: 3,
                        },
                    ],
                },
            ],
            vec![
                sym(&format!("?FUN_{fn_plain_va:x}@@YAXXZ"), 0, 1, 0x20, 2),
                sym(&format!("?FUN_{fn_eh_va:x}@@YAXXZ"), 0x20, 1, 0x20, 2),
                sym(".xdata", 0, 2, 0, 3),
            ],
        )
    };

    let fns = vec![(fn_plain_va, String::new()), (fn_eh_va, String::new())];

    // Matching unwind records -> 2/2 matched, 0 mismatches.
    let good = build_unwind_coff(&rdata[0..6], &rdata[0x20..0x26]);
    let (counts, findings) = check_unwind_metadata("UnwindUnit", &good, &orig, &fns);
    assert_eq!(
        (counts.checked, counts.matched, counts.mismatches),
        (2, 2, 0)
    );
    assert!(findings.is_empty(), "{findings:?}");

    // Planted mismatches: unintended EH on `fn_plain`, missing EH on `fn_eh`.
    let bad_eh = build_unwind_coff(&rdata[0x20..0x26], &rdata[0..6]);
    let (counts, findings) = check_unwind_metadata("UnwindUnit", &bad_eh, &orig, &fns);
    assert_eq!((counts.checked, counts.mismatches), (2, 2));
    assert!(
        findings
            .iter()
            .any(|f| f.detail.contains("unintended EH handler introduced")),
        "{findings:?}"
    );
    assert!(
        findings
            .iter()
            .any(|f| f.detail.contains("missing EH handler")),
        "{findings:?}"
    );

    // Planted excessive stack allocation (65536 B vs orig 40 B) via UWOP_ALLOC_LARGE info=1.
    let huge_alloc = [
        1u8,
        8,
        3,
        0,
        8,
        (1 << 4) | 1, // UWOP_ALLOC_LARGE info=1 (32-bit byte count)
        0x00,
        0x00,
        0x01,
        0x00, // 65536 bytes
    ];
    let bad_stack = build_unwind_coff(&huge_alloc, &rdata[0x20..0x26]);
    let (counts, findings) = check_unwind_metadata("UnwindUnit", &bad_stack, &orig, &fns);
    assert_eq!(
        (counts.checked, counts.matched, counts.mismatches),
        (2, 1, 1)
    );
    assert!(
        findings
            .iter()
            .any(|f| f.detail.contains("excessive stack allocation")),
        "{findings:?}"
    );

    // Leaf function (no `.pdata`) vs non-EH framed `orig` produces advisory Warning, not Error.
    let leaf_coff = ObjectFile::new(
        vec![Section {
            name: ".text".to_string(),
            data: vec![0xc3; 0x10],
            flags: 0x6000_0000 | CODE,
            relocs: Vec::new(),
        }],
        vec![sym(&format!("?FUN_{fn_plain_va:x}@@YAXXZ"), 0, 1, 0x20, 2)],
    );
    let (counts, findings) = check_unwind_metadata(
        "UnwindUnit",
        &leaf_coff,
        &orig,
        &[(fn_plain_va, String::new())],
    );
    assert_eq!(
        (
            counts.checked,
            counts.matched,
            counts.mismatches,
            counts.warnings
        ),
        (1, 1, 0, 1)
    );
    assert_eq!(findings[0].severity, FindingSeverity::Warning);
    assert_eq!(findings[0].category, NonCodeCategory::Unwind);
}

#[test]
fn inspect_object_formats_text_and_json_reports_with_correct_exit_codes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let empty_export = dir.path().join("missing_analysis.db");
    let dat_va = IMAGE_BASE + DATA_RVA as u64;
    let mut data_sec = vec![0u8; 0x10];
    data_sec[0..4].copy_from_slice(&42u32.to_le_bytes());
    let orig = build_test_pe(&[0xc3; 0x10], &[], &data_sec, &[]);

    let ok_coff = ObjectFile::new(
        vec![Section {
            name: ".data".to_string(),
            data: 42u32.to_le_bytes().to_vec(),
            flags: 0xc000_0040,
            relocs: Vec::new(),
        }],
        vec![sym(&format!("DAT_{dat_va:x}"), 0, 1, 0, 2)],
    );
    let ok_report = inspect_object(
        "DemoUnit",
        &ok_coff,
        &orig,
        &empty_export,
        &[],
        &HashMap::new(),
    )
    .expect("inspect ok");
    assert_eq!(ok_report.exit_code(), 0);
    assert!(ok_report.format_text().contains("non-code summary:"));
    let json = ok_report.to_json().expect("json");
    let roundtrip: NonCodeReport = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(roundtrip, ok_report);

    let bad_coff = ObjectFile::new(
        vec![Section {
            name: ".data".to_string(),
            data: 99u32.to_le_bytes().to_vec(),
            flags: 0xc000_0040,
            relocs: Vec::new(),
        }],
        vec![sym(&format!("DAT_{dat_va:x}"), 0, 1, 0, 2)],
    );
    let bad_report = inspect_object(
        "DemoUnit",
        &bad_coff,
        &orig,
        &empty_export,
        &[],
        &HashMap::new(),
    )
    .expect("inspect bad");
    assert_eq!(bad_report.exit_code(), 1);
    assert!(bad_report.format_text().contains("[MISMATCH]"));
}
