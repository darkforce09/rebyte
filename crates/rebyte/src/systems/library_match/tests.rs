//! Unit tests for archive parsing, vftable matching, jump-table verification, and multi-pass matching.

use std::collections::HashMap;

use super::candidates::*;
use super::match_passes::*;
use crate::engines::binary::orig_image::OrigImage;
use crate::systems::verify::library_check::*;
use rebyte_core::project::DEFAULT_X64_IMAGE_BASE as IMAGE_BASE;

fn match_candidates_against_targets(
    image: &OrigImage,
    targets: &HashMap<u64, (u64, Vec<u8>)>,
    candidates: &[Candidate],
    min_bytes: usize,
    vtables_by_va: &HashMap<u64, String>,
) -> HashMap<u64, MatchedRow> {
    match_candidates_with_proven(image, targets, candidates, min_bytes, vtables_by_va).0
}

fn build_archive(members: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = b"!<arch>\n".to_vec();
    let mut longnames = Vec::new();
    let mut offsets = Vec::new();
    for (name, _) in members {
        if name.len() > 15 {
            offsets.push(Some(longnames.len()));
            longnames.extend_from_slice(name.as_bytes());
            longnames.push(0);
        } else {
            offsets.push(None);
        }
    }
    if !longnames.is_empty() {
        let hdr = format!(
            "{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
            "//",
            0,
            0,
            0,
            0,
            longnames.len()
        );
        out.extend_from_slice(hdr.as_bytes());
        out.extend_from_slice(&longnames);
        if longnames.len() & 1 == 1 {
            out.push(b'\n');
        }
    }
    for ((name, body), long_off) in members.iter().zip(offsets) {
        let field = match long_off {
            Some(off) => format!("/{off}"),
            None => format!("{name}/"),
        };
        let hdr = format!(
            "{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
            field,
            0,
            0,
            0,
            0,
            body.len()
        );
        out.extend_from_slice(hdr.as_bytes());
        out.extend_from_slice(body);
        if body.len() & 1 == 1 {
            out.push(b'\n');
        }
    }
    out
}

fn make_image(text_at_1000: &[u8], rdata_at_2000: &[u8]) -> OrigImage {
    let mut data = vec![0u8; 0x900];
    data[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    data[0x86..0x88].copy_from_slice(&2u16.to_le_bytes());
    data[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    // Section 1: .text at RVA 0x1000, raw 0x400, size 0x200
    let s1 = 0x80 + 24 + 0xf0;
    data[s1 + 8..s1 + 12].copy_from_slice(&0x200u32.to_le_bytes());
    data[s1 + 12..s1 + 16].copy_from_slice(&0x1000u32.to_le_bytes());
    data[s1 + 16..s1 + 20].copy_from_slice(&0x200u32.to_le_bytes());
    data[s1 + 20..s1 + 24].copy_from_slice(&0x400u32.to_le_bytes());
    data[s1 + 36..s1 + 40].copy_from_slice(&0x6000_0020u32.to_le_bytes());
    data[0x400..0x400 + text_at_1000.len()].copy_from_slice(text_at_1000);
    // Section 2: .rdata at RVA 0x2000, raw 0x600, size 0x200
    let s2 = s1 + 40;
    data[s2 + 8..s2 + 12].copy_from_slice(&0x200u32.to_le_bytes());
    data[s2 + 12..s2 + 16].copy_from_slice(&0x2000u32.to_le_bytes());
    data[s2 + 16..s2 + 20].copy_from_slice(&0x200u32.to_le_bytes());
    data[s2 + 20..s2 + 24].copy_from_slice(&0x600u32.to_le_bytes());
    data[s2 + 36..s2 + 40].copy_from_slice(&0x4000_0040u32.to_le_bytes());
    data[0x600..0x600 + rdata_at_2000.len()].copy_from_slice(rdata_at_2000);
    OrigImage::from_bytes(data).expect("parse image")
}

#[test]
fn parses_coff_archive_with_longnames_and_padding() {
    let mut fake_x64 = vec![0u8; 24];
    fake_x64[0..2].copy_from_slice(&0x8664u16.to_le_bytes());
    let raw = build_archive(&[
        ("short.obj", &fake_x64),
        (
            "very_long_member_name_in_msvc_runtime.obj",
            &[0x86, 0x64, 0],
        ),
        ("another_long_x64_object_member_name.obj", &fake_x64),
    ]);
    let arch = ParsedArchive::from_bytes(raw).expect("parse archive");
    assert_eq!(arch.len(), 3);
    assert_eq!(arch.coff_member(0).map(|(_, n)| n), Some("short.obj"));
    assert!(arch.coff_member(1).is_none());
    assert_eq!(
        arch.coff_member(2).map(|(_, n)| n),
        Some("another_long_x64_object_member_name.obj")
    );
}

#[test]
fn parse_msvc_source_accepts_valid_and_rejects_traversal() {
    assert_eq!(
        parse_msvc_source("msvc:libcmt.lib#1019"),
        Some(("libcmt.lib", 1019))
    );
    assert_eq!(
        parse_msvc_source("msvc:ucrt/libucrt.lib#42"),
        Some(("ucrt/libucrt.lib", 42))
    );
    assert_eq!(parse_msvc_source("src/zlib/adler32.c"), None);
    assert_eq!(parse_msvc_source("msvc:../evil.lib#1"), None);
    assert_eq!(parse_msvc_source("msvc:libcmt.lib#abc"), None);
}

#[test]
fn fixed_point_matcher_propagates_small_helpers_and_rejects_unrelated_thunks() {
    // Build a synthetic image with:
    // - VA 0x140001000: 24-byte distinctive parent function calling helper at 0x140001040
    //   and referencing 8-byte literal at 0x140002000.
    // - VA 0x140001040: 5-byte helper (e.g. `b8 07 00 00 00` / `mov eax, 7` - no, 6B with ret)
    // - VA 0x140001060: 5-byte thunk `jmp 0x140001040` (calls proven helper -> SHOULD match via pass 2b!)
    // - VA 0x140001080: 5-byte unrelated thunk `jmp 0x1400010f0` (calls unknown -> MUST NOT match!)
    let lit = [0x11u8, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88];
    let mut text = vec![0xccu8; 0x100];
    // Parent at +0x00 (24 bytes):
    //   0..11: distinctive prologue bytes
    //   11..16: call rel32 -> target +0x40 (rel32 = 0x40 - 16 = 0x30)
    //   16..23: mov rax, [rip + disp32] -> target 0x140002000 (disp32 = 0x2000 - 0x1017 = 0xfe9)
    //   23: ret
    let mut parent = vec![
        0x48, 0x83, 0xec, 0x28, 0x48, 0x89, 0x5c, 0x24, 0x30, 0x85, 0xc9, 0xe8, 0x30, 0x00, 0x00,
        0x00, // call +0x40
        0x48, 0x8b, 0x05, 0xe9, 0x0f, 0x00, 0x00, // mov rax, [rip + 0xfe9] -> 0x140002000
        0xc3,
    ];
    text[0x00..0x18].copy_from_slice(&parent);
    // Helper at +0x40 (6 bytes): `b8 07 00 00 00 c3`
    let helper = [0xb8u8, 0x07, 0x00, 0x00, 0x00, 0xc3];
    text[0x40..0x46].copy_from_slice(&helper);
    // Good thunk at +0x60 (5 bytes): `jmp 0x140001040` (rel32 = 0x40 - 0x65 = -0x25)
    let mut good_thunk = vec![0xe9u8];
    good_thunk.extend_from_slice(&(-0x25i32).to_le_bytes());
    text[0x60..0x65].copy_from_slice(&good_thunk);
    // Unrelated thunk at +0x80 (5 bytes): `jmp 0x1400010f0` (rel32 = 0xf0 - 0x85 = 0x6b)
    let mut bad_thunk = vec![0xe9u8];
    bad_thunk.extend_from_slice(&(0x6bi32).to_le_bytes());
    text[0x80..0x85].copy_from_slice(&bad_thunk);

    let image = make_image(&text, &lit);
    let base = IMAGE_BASE + 0x1000;
    let targets = HashMap::from([
        (base, (24u64, parent.clone())),
        (base + 0x40, (6u64, helper.to_vec())),
        (base + 0x60, (5u64, good_thunk)),
        (base + 0x80, (5u64, bad_thunk)),
    ]);

    // Zero out reloc fields in parent candidate to simulate unlinked .obj bytes.
    parent[12..16].copy_from_slice(&[0; 4]);
    parent[19..23].copy_from_slice(&[0; 4]);
    let mut parent_mask = vec![false; 24];
    parent_mask[12..16].fill(true);
    parent_mask[19..23].fill(true);
    let candidates = vec![
        Candidate {
            source_tag: "msvc:libcmt.lib#1".to_string(),
            symbol: "crt_parent".to_string(),
            flags: String::new(),
            code: parent,
            mask: parent_mask,
            non_reloc_bytes: 16,
            relocs: vec![
                CandidateReloc {
                    at: 12,
                    kind: 4,
                    target_name: "crt_helper".to_string(),
                    literal: None,
                    jump_table: None,
                },
                CandidateReloc {
                    at: 19,
                    kind: 4,
                    target_name: String::new(),
                    literal: Some(lit.to_vec()),
                    jump_table: None,
                },
            ],
        },
        Candidate {
            source_tag: "msvc:libcmt.lib#2".to_string(),
            symbol: "crt_helper".to_string(),
            flags: String::new(),
            code: helper.to_vec(),
            mask: vec![false; 6],
            non_reloc_bytes: 6,
            relocs: Vec::new(),
        },
        Candidate {
            source_tag: "msvc:libcmt.lib#3".to_string(),
            symbol: "crt_thunk".to_string(),
            flags: String::new(),
            code: vec![0xe9, 0, 0, 0, 0],
            mask: vec![false, true, true, true, true],
            non_reloc_bytes: 1,
            relocs: vec![CandidateReloc {
                at: 1,
                kind: 4,
                target_name: "crt_helper".to_string(),
                literal: None,
                jump_table: None,
            }],
        },
    ];

    let empty_vtables = HashMap::new();
    let matched =
        match_candidates_against_targets(&image, &targets, &candidates, 16, &empty_vtables);
    assert_eq!(
        matched.get(&base).map(|m| m.symbol.as_str()),
        Some("crt_parent")
    );
    assert_eq!(
        matched.get(&(base + 0x40)).map(|m| m.symbol.as_str()),
        Some("crt_helper")
    );
    assert_eq!(
        matched.get(&(base + 0x60)).map(|m| m.symbol.as_str()),
        Some("crt_thunk")
    );
    assert!(
        !matched.contains_key(&(base + 0x80)),
        "unrelated 5B thunk must not match!"
    );
}

#[test]
fn vftable_symbol_check_distinguishes_classes_and_templates() {
    assert!(vftable_symbol_matches_class(
        "??_7bad_alloc@std@@6B@",
        "std::bad_alloc"
    ));
    assert!(!vftable_symbol_matches_class(
        "??_7bad_alloc@std@@6B@",
        "std::bad_cast"
    ));
    assert!(!vftable_symbol_matches_class(
        "??_7ScheduleGroup@Concurrency@@6B@",
        "InvokerInterface<void>"
    ));
    assert!(vftable_symbol_matches_class(
        "??_7?$_ExceptionPtr_static@Vbad_alloc@std@@@?A0x6e02efe5@@6B@",
        "_anon_6E02EFE5::_ExceptionPtr_static<std::bad_alloc>"
    ));
    assert!(!vftable_symbol_matches_class(
        "??_7?$_ExceptionPtr_static@Vbad_alloc@std@@@?A0x6e02efe5@@6B@",
        "_anon_6E02EFE5::_ExceptionPtr_static<std::bad_exception>"
    ));
    assert!(!vftable_symbol_matches_class(
        "??_7?$_Func_impl_no_alloc@P6A_NAEBW4agent_status@Concurrency@@Z_NAEBW412@@std@@6B@",
        "std::_Func_impl_no_alloc<Object::FirstTouch::lambda>"
    ));
}

#[test]
fn rejects_ambiguous_multi_address_and_mismatched_vftable_candidates() {
    // Two identical 24-byte target functions referencing different vftables at +0x1000/+0x1040:
    // VA +0x00 loads vftable 0x140002000 (std::bad_alloc),
    // VA +0x40 loads vftable 0x140002020 (std::bad_cast).
    let mut text = vec![0xccu8; 0x100];
    let mut fn_a = vec![
        0x48, 0x83, 0xec, 0x28, 0x48, 0x89, 0x5c, 0x24, 0x30, 0x48, 0x89, 0x4c, 0x24, 0x38, 0x48,
        0x8d, 0x05, 0xeb, 0x0f, 0x00, 0x00, // lea rax, [rip+0xfeb] -> 0x140002000
        0x48, 0x83, 0xc4, 0x28, 0xc3,
    ];
    let mut fn_b = fn_a.clone();
    // From base+0x40 + 21 = 0x140001055 to 0x140002020 -> disp = 0xfcb
    fn_b[17..21].copy_from_slice(&(0xfcbi32).to_le_bytes());
    text[0x00..fn_a.len()].copy_from_slice(&fn_a);
    text[0x40..0x40 + fn_b.len()].copy_from_slice(&fn_b);
    let image = make_image(&text, &[0u8; 0x40]);
    let base = IMAGE_BASE + 0x1000;
    let targets = HashMap::from([
        (base, (fn_a.len() as u64, fn_a.clone())),
        (base + 0x40, (fn_b.len() as u64, fn_b.clone())),
    ]);
    let vtables = HashMap::from([
        (IMAGE_BASE + 0x2000, "std::bad_alloc".to_string()),
        (IMAGE_BASE + 0x2020, "std::bad_cast".to_string()),
    ]);
    fn_a[17..21].copy_from_slice(&[0; 4]);
    let mut mask = vec![false; fn_a.len()];
    mask[17..21].fill(true);
    let cand = Candidate {
        source_tag: "msvc:libcmt.lib#9".to_string(),
        symbol: "??0bad_alloc@std@@QEAA@AEBV01@@Z".to_string(),
        flags: String::new(),
        code: fn_a,
        mask,
        non_reloc_bytes: 22,
        relocs: vec![CandidateReloc {
            at: 17,
            kind: 4,
            target_name: "??_7bad_alloc@std@@6B@".to_string(),
            literal: None,
            jump_table: None,
        }],
    };
    let matched = match_candidates_against_targets(&image, &targets, &[cand], 16, &vtables);
    assert_eq!(
        matched.get(&base).map(|m| m.symbol.as_str()),
        Some("??0bad_alloc@std@@QEAA@AEBV01@@Z")
    );
    assert!(
        !matched.contains_key(&(base + 0x40)),
        "std::bad_cast must not match std::bad_alloc!"
    );
}

#[test]
fn verify_jump_table_matches_and_rejects_mismatch() {
    let mut text = vec![0xccu8; 0x100];
    // Jump table at RVA 0x1040 with 3 RVA entries pointing to fn+0x10, fn+0x20, fn+0x30
    // where fn is at VA 0x140001000 (RVA 0x1000).
    text[0x40..0x44].copy_from_slice(&0x1010u32.to_le_bytes());
    text[0x44..0x48].copy_from_slice(&0x1020u32.to_le_bytes());
    text[0x48..0x4c].copy_from_slice(&0x1030u32.to_le_bytes());
    let image = make_image(&text, &[0u8; 0x20]);
    let fn_va = IMAGE_BASE + 0x1000;
    let jtab_va = IMAGE_BASE + 0x1040;
    assert!(verify_jump_table(
        &image,
        jtab_va,
        fn_va,
        &[0x10, 0x20, 0x30]
    ));
    assert!(!verify_jump_table(
        &image,
        jtab_va,
        fn_va,
        &[0x10, 0x24, 0x30]
    ));
    assert_eq!(trim_padding(&[0xc3, 0x0f, 0x1f, 0x00]), &[0xc3]);
}

#[test]
fn exact_seed_treats_image_base_reloc_as_verified() {
    // Two identical 20-byte targets whose ONLY relocation is `__ImageBase` (`lea rax, [rip+disp] -> IMAGE_BASE`).
    // Because `__ImageBase` is verified against `IMAGE_BASE`, multi-hit candidates with no other
    // external symbol relocations must match both targets in pass 1 instead of being deferred.
    let mut text = vec![0xccu8; 0x100];
    let build_fn = |offset: usize| -> Vec<u8> {
        let mut code = vec![
            0x48, 0x83, 0xec, 0x28, 0x48, 0x89, 0x5c, 0x24, 0x30, 0x48, 0x89, 0x4c,
            0x24, // 13 bytes
            0x48, 0x8d, 0x05, // lea rax, [rip + disp32] (disp at 16..20, next rip = fn+20)
            0, 0, 0, 0, 0x48, 0x83, 0xc4, 0x28,
            0xc3, // 5 bytes -> total 25 bytes, 21 non-reloc
        ];
        let rip_after = (IMAGE_BASE + 0x1000 + offset as u64 + 20) as i64;
        let disp = (IMAGE_BASE as i64 - rip_after) as i32;
        code[16..20].copy_from_slice(&disp.to_le_bytes());
        code
    };
    let fn_a = build_fn(0x00);
    let fn_b = build_fn(0x40);
    text[0x00..fn_a.len()].copy_from_slice(&fn_a);
    text[0x40..0x40 + fn_b.len()].copy_from_slice(&fn_b);
    let image = make_image(&text, &[0u8; 0x20]);
    let base = IMAGE_BASE + 0x1000;
    let targets = HashMap::from([
        (base, (fn_a.len() as u64, fn_a.clone())),
        (base + 0x40, (fn_b.len() as u64, fn_b.clone())),
    ]);
    let mut cand_code = fn_a;
    cand_code[16..20].copy_from_slice(&[0; 4]);
    let mut mask = vec![false; cand_code.len()];
    mask[16..20].fill(true);
    let cand = Candidate {
        source_tag: "msvc:libcmt.lib#7".to_string(),
        symbol: "imgbase_helper".to_string(),
        flags: String::new(),
        code: cand_code,
        mask,
        non_reloc_bytes: 21,
        relocs: vec![CandidateReloc {
            at: 16,
            kind: 4,
            target_name: "__ImageBase".to_string(),
            literal: None,
            jump_table: None,
        }],
    };
    let matched = match_candidates_against_targets(&image, &targets, &[cand], 16, &HashMap::new());
    assert_eq!(
        matched.get(&base).map(|m| m.symbol.as_str()),
        Some("imgbase_helper")
    );
    assert_eq!(
        matched.get(&(base + 0x40)).map(|m| m.symbol.as_str()),
        Some("imgbase_helper")
    );
}
