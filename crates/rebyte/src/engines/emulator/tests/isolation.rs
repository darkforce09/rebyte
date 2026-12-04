//! Unit tests for register/flag isolation, lazy PE mapping, stack windows, page limits, and coverage gating.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::super::hooks::lazy_pages::map_range;
use super::super::seeded_values::ARENA;
use super::super::*;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::recomp_link::LinkedRecomp;
use rebyte_core::project::DEFAULT_X64_IMAGE_BASE as IMAGE_BASE;

const TEXT_ADDR: u64 = IMAGE_BASE + 0x1000;
const RDATA_ADDR: u64 = IMAGE_BASE + 0x3000;

fn empty_linked() -> LinkedRecomp {
    LinkedRecomp {
        entry: 0,
        blobs: Vec::new(),
        code: Vec::new(),
        section_bases: HashMap::new(),
        notes: Vec::new(),
    }
}

fn image_with_text(code: &[u8]) -> Arc<OrigImage> {
    let mut data = vec![0u8; 0x600];
    data[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    data[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
    data[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    let at = 0x80 + 24 + 0xf0;
    data[at + 8..at + 12].copy_from_slice(&0x100u32.to_le_bytes());
    data[at + 12..at + 16].copy_from_slice(&0x1000u32.to_le_bytes());
    data[at + 16..at + 20].copy_from_slice(&0x100u32.to_le_bytes());
    data[at + 20..at + 24].copy_from_slice(&0x400u32.to_le_bytes());
    data[at + 36..at + 40].copy_from_slice(&0x6000_0020u32.to_le_bytes());
    data[0x400..0x400 + code.len()].copy_from_slice(code);
    Arc::new(OrigImage::from_bytes(data).expect("parse fixture"))
}

fn image_with_text_and_rdata(text: &[u8], rdata: &[u8]) -> Arc<OrigImage> {
    let mut data = vec![0u8; 0x3400];
    data[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    data[0x86..0x88].copy_from_slice(&2u16.to_le_bytes());
    data[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    // Section 0: `.text` at RVA 0x1000 (2 pages, readable + executable, non-writable).
    let s0 = 0x80 + 24 + 0xf0;
    data[s0 + 8..s0 + 12].copy_from_slice(&0x2000u32.to_le_bytes());
    data[s0 + 12..s0 + 16].copy_from_slice(&0x1000u32.to_le_bytes());
    data[s0 + 16..s0 + 20].copy_from_slice(&0x2000u32.to_le_bytes());
    data[s0 + 20..s0 + 24].copy_from_slice(&0x400u32.to_le_bytes());
    data[s0 + 36..s0 + 40].copy_from_slice(&0x6000_0020u32.to_le_bytes());
    // Section 1: `.rdata` at RVA 0x3000 (1 page, readable only, non-writable & non-executable).
    let s1 = s0 + 40;
    data[s1 + 8..s1 + 12].copy_from_slice(&0x1000u32.to_le_bytes());
    data[s1 + 12..s1 + 16].copy_from_slice(&0x3000u32.to_le_bytes());
    data[s1 + 16..s1 + 20].copy_from_slice(&0x1000u32.to_le_bytes());
    data[s1 + 20..s1 + 24].copy_from_slice(&0x2400u32.to_le_bytes());
    data[s1 + 36..s1 + 40].copy_from_slice(&0x4000_0040u32.to_le_bytes());
    data[0x400..0x400 + text.len()].copy_from_slice(text);
    data[0x2400..0x2400 + rdata.len()].copy_from_slice(rdata);
    Arc::new(OrigImage::from_bytes(data).expect("parse two-section fixture"))
}

fn run_at(
    emu: &mut Emulator,
    entry: u64,
    size: usize,
    seed: u64,
    overrides: Option<&Overrides>,
    need_coverage: bool,
) -> Run {
    let signatures = Arc::new(HashMap::new());
    emu.run(&RunSpec {
        entry,
        low: entry,
        high: entry + size as u64,
        extra: &[],
        seed,
        own: None,
        signatures: &signatures,
        preserved_volatiles: None,
        probes: &[],
        noreturn: &[],
        field_offsets: &[],
        extra_ints: &[],
        extra_floats: &[],
        extra_ptrs: &[],
        extra_pointers: &[],
        signed_results: false,
        counted_objects: false,
        overrides,
        call_sites: None,
        indirect_hints: &[],
        indirect_stack_slots: 0,
        need_coverage,
    })
}

#[test]
fn xmm6_through_xmm15_and_rflags_reset_between_cached_runs() {
    // Reads both 64-bit halves of XMM6 and XMM15 into RAX (ORed together), then dirties
    // all 128 bits of XMM6 and XMM15 before returning.
    let xmm_code: Vec<u8> = [
        &[0x66, 0x48, 0x0f, 0x7e, 0xf0][..],   // movq rax, xmm6
        &[0x66, 0x4c, 0x0f, 0x7e, 0xfa],       // movq rdx, xmm15
        &[0x48, 0x09, 0xd0],                   // or rax, rdx
        &[0x66, 0x0f, 0x73, 0xde, 0x08],       // psrldq xmm6, 8
        &[0x66, 0x48, 0x0f, 0x7e, 0xf2],       // movq rdx, xmm6
        &[0x48, 0x09, 0xd0],                   // or rax, rdx
        &[0x66, 0x41, 0x0f, 0x73, 0xdf, 0x08], // psrldq xmm15, 8
        &[0x66, 0x4c, 0x0f, 0x7e, 0xfa],       // movq rdx, xmm15
        &[0x48, 0x09, 0xd0],                   // or rax, rdx
        &[0xb9, 0x78, 0x56, 0x34, 0x12],       // mov ecx, 0x12345678
        &[0x66, 0x48, 0x0f, 0x6e, 0xf1],       // movq xmm6, rcx
        &[0x66, 0x0f, 0x6c, 0xf6],             // punpcklqdq xmm6, xmm6
        &[0x66, 0x4c, 0x0f, 0x6e, 0xf9],       // movq xmm15, rcx
        &[0x66, 0x45, 0x0f, 0x6c, 0xff],       // punpcklqdq xmm15, xmm15
        &[0xc3],                               // ret
    ]
    .concat();
    let orig_xmm = image_with_text(&xmm_code);
    let linked = empty_linked();
    let first = Emulator::with_cached(orig_xmm.clone(), &linked, |emu| {
        run_at(emu, TEXT_ADDR, xmm_code.len(), 1, None, false)
    })
    .expect("first cached xmm run");
    let second = Emulator::with_cached(orig_xmm, &linked, |emu| {
        run_at(emu, TEXT_ADDR, xmm_code.len(), 2, None, false)
    })
    .expect("second cached xmm run");
    assert_eq!(first.status, Status::Ok, "{}", first.fault);
    assert_eq!(second.status, Status::Ok, "{}", second.fault);
    assert_eq!(first.rax, 0);
    assert_eq!(second.rax, 0, "XMM6/XMM15 leaked across cached runs");

    // Captures DF (0x400) and CF (0x001) from RFLAGS, then sets both with `std` + `stc`.
    let rflags_code: [u8; 10] = [
        0x9c, // pushfq
        0x58, // pop rax
        0x25, 0x01, 0x04, 0x00, 0x00, // and eax, 0x0401
        0xfd, // std (DF = 1)
        0xf9, // stc (CF = 1)
        0xc3, // ret
    ];
    let orig_flags = image_with_text(&rflags_code);
    let first_flags = Emulator::with_cached(orig_flags.clone(), &linked, |emu| {
        run_at(emu, TEXT_ADDR, rflags_code.len(), 1, None, false)
    })
    .expect("first cached rflags run");
    let second_flags = Emulator::with_cached(orig_flags, &linked, |emu| {
        run_at(emu, TEXT_ADDR, rflags_code.len(), 2, None, false)
    })
    .expect("second cached rflags run");
    assert_eq!(first_flags.status, Status::Ok, "{}", first_flags.fault);
    assert_eq!(second_flags.status, Status::Ok, "{}", second_flags.fault);
    assert_eq!(first_flags.rax, 0);
    assert_eq!(
        second_flags.rax, 0,
        "RFLAGS DF/CF leaked across cached runs"
    );
}

#[test]
fn lazy_pe_text_and_rdata_write_prot() {
    let mut text = vec![0xc3u8; 0x100];
    // 0x00: write-to-.text test — on odd `cl`, attempts to overwrite immediate 0x11 -> 0x55.
    // Non-writable PE `.text` maps `Prot::READ | Prot::EXEC`, so this MUST fault with WRITE_PROT
    // without mutating `.text` bytes on both Unicorn and FastVM.
    let write_text = [
        0xf6, 0xc1, 0x01, // test cl, 1
        0x74, 0x07, // jz +7
        0xc6, 0x05, 0x01, 0x00, 0x00, 0x00, 0x55, // mov byte [rip + 1], 0x55 -> WRITE_PROT
        0xb8, 0x11, 0x00, 0x00, 0x00, // mov eax, 0x11
        0xc3, // ret
    ];
    text[..write_text.len()].copy_from_slice(&write_text);
    // 0x40: read dword from `.rdata` at RDATA_ADDR.
    let read_rdata: Vec<u8> = [
        &[0x48, 0xb8][..],
        &RDATA_ADDR.to_le_bytes(),
        &[0x8b, 0x00, 0xc3], // mov eax, [rax]; ret
    ]
    .concat();
    text[0x40..0x40 + read_rdata.len()].copy_from_slice(&read_rdata);
    // 0x60: attempt write to `.rdata` at RDATA_ADDR.
    let write_rdata: Vec<u8> = [
        &[0x48, 0xb8][..],
        &RDATA_ADDR.to_le_bytes(),
        &[0xc7, 0x00, 0xef, 0xbe, 0xad, 0xde, 0xc3], // mov dword [rax], 0xdeadbeef; ret
    ]
    .concat();
    text[0x60..0x60 + write_rdata.len()].copy_from_slice(&write_rdata);

    let rdata = 0x1122_3344u32.to_le_bytes();
    let orig = image_with_text_and_rdata(&text, &rdata);
    let linked = empty_linked();
    let mut emu = Emulator::new(orig.clone(), &linked).expect("create emulator");
    emu.set_force_unicorn(true);
    assert!(
        emu.ensure_unicorn_mut().emu.get_data().pe_pages.is_empty(),
        "PE sections must fault in lazily"
    );

    // Attempt write to non-writable `.text` (odd cl = 1): must fault WRITE_PROT and leave 0x11 intact.
    let odd_ov = Overrides {
        args: vec![(0, 1)],
        ..Default::default()
    };
    let even_ov = Overrides {
        args: vec![(0, 2)],
        ..Default::default()
    };
    let r_odd = run_at(
        &mut emu,
        TEXT_ADDR,
        write_text.len(),
        1,
        Some(&odd_ov),
        false,
    );
    assert_eq!(r_odd.status, Status::Fault, "expected WRITE_PROT on .text");
    assert!(
        r_odd.fault.starts_with("WRITE_PROT"),
        "expected WRITE_PROT on .text, got: {}",
        r_odd.fault
    );
    assert!(
        emu.ensure_unicorn_mut()
            .emu
            .get_data()
            .pe_pages
            .contains(&TEXT_ADDR)
    );
    assert!(
        !emu.ensure_unicorn_mut()
            .emu
            .get_data()
            .pe_pages
            .contains(&(TEXT_ADDR + PAGE))
    );
    assert!(
        !emu.ensure_unicorn_mut()
            .emu
            .get_data()
            .pe_pages
            .contains(&RDATA_ADDR)
    );

    let r_even = run_at(
        &mut emu,
        TEXT_ADDR,
        write_text.len(),
        1,
        Some(&even_ov),
        false,
    );
    assert_eq!(r_even.status, Status::Ok, "{}", r_even.fault);
    assert_eq!(r_even.rax, 0x11);

    // FastVM must match Unicorn identically on non-writable `.text` writes.
    let mut fast_emu = Emulator::new(orig.clone(), &linked).expect("create fast emulator");
    let r_fast_odd = run_at(
        &mut fast_emu,
        TEXT_ADDR,
        write_text.len(),
        1,
        Some(&odd_ov),
        false,
    );
    assert_eq!(r_fast_odd.status, Status::Fault);
    assert!(
        r_fast_odd.fault.starts_with("WRITE_PROT"),
        "expected FastVM WRITE_PROT on .text, got: {}",
        r_fast_odd.fault
    );
    assert_eq!(r_fast_odd.writes, r_odd.writes);

    // Reading `.rdata` faults it in as Prot::READ; subsequent write faults with WRITE_PROT.
    let r_read = run_at(&mut emu, TEXT_ADDR + 0x40, read_rdata.len(), 1, None, false);
    assert_eq!(r_read.status, Status::Ok, "{}", r_read.fault);
    assert_eq!(r_read.rax, 0x1122_3344);
    assert!(
        emu.ensure_unicorn_mut()
            .emu
            .get_data()
            .pe_pages
            .contains(&RDATA_ADDR)
    );

    let r_write = run_at(
        &mut emu,
        TEXT_ADDR + 0x60,
        write_rdata.len(),
        1,
        None,
        false,
    );
    assert_eq!(r_write.status, Status::Fault);
    assert!(
        r_write.fault.starts_with("WRITE_PROT"),
        "expected WRITE_PROT on .rdata, got: {}",
        r_write.fault
    );
    let r_reread = run_at(&mut emu, TEXT_ADDR + 0x40, read_rdata.len(), 1, None, false);
    assert_eq!(r_reread.rax, 0x1122_3344);

    // Writing to an unmapped `.rdata` page on a fresh emulator also faults with WRITE_PROT.
    let mut fresh = Emulator::new(orig, &linked).expect("fresh emulator");
    let r_cold_write = run_at(
        &mut fresh,
        TEXT_ADDR + 0x60,
        write_rdata.len(),
        1,
        None,
        false,
    );
    assert_eq!(r_cold_write.status, Status::Fault);
    assert!(
        r_cold_write.fault.starts_with("WRITE_PROT"),
        "expected WRITE_PROT on unmapped .rdata, got: {}",
        r_cold_write.fault
    );
    let r_cold_read = run_at(
        &mut fresh,
        TEXT_ADDR + 0x40,
        read_rdata.len(),
        1,
        None,
        false,
    );
    assert_eq!(r_cold_read.rax, 0x1122_3344);
}

#[test]
fn deep_and_high_stack_fault_zeroed_and_stand_in_writes_deep_stack() {
    // Reads both below HOT_STACK_LOW ([rsp - 0x6000]) and above HOT_STACK_HIGH ([rsp + 0x2000]),
    // verifies they start zeroed, then writes non-zero dwords to both before returning.
    let deep_and_high: Vec<u8> = [
        &[0x48, 0x8b, 0x84, 0x24, 0x00, 0xa0, 0xff, 0xff][..], // mov rax, [rsp - 0x6000]
        &[0x48, 0x0b, 0x84, 0x24, 0x00, 0x20, 0x00, 0x00],     // or rax, [rsp + 0x2000]
        &[
            0xc7, 0x84, 0x24, 0x00, 0xa0, 0xff, 0xff, 0x44, 0x33, 0x22, 0x11,
        ], // mov dword [rsp - 0x6000], 0x11223344
        &[
            0xc7, 0x84, 0x24, 0x00, 0x20, 0x00, 0x00, 0x88, 0x77, 0x66, 0x55,
        ], // mov dword [rsp + 0x2000], 0x55667788
        &[0xc3],                                               // ret
    ]
    .concat();
    let orig = image_with_text(&deep_and_high);
    let mut emu = Emulator::new(orig, &empty_linked()).expect("create emulator");
    for seed in 1..=2 {
        let run = run_at(&mut emu, TEXT_ADDR, deep_and_high.len(), seed, None, false);
        assert_eq!(run.status, Status::Ok, "seed {seed}: {}", run.fault);
        assert_eq!(run.rax, 0, "seed {seed}: deep/high stack must fault zeroed");
        assert!(run.writes.is_empty(), "stack writes must not be recorded");
        emu.assert_clean_test();
    }

    // Passes an unmapped deep stack address ([rsp - 0x6000]) as out-param to a stand-in call,
    // then reads back the qword written by `stand_in_call`.
    let deep_out_param: Vec<u8> = [
        &[0x48, 0x8d, 0x8c, 0x24, 0x00, 0xa0, 0xff, 0xff][..], // lea rcx, [rsp - 0x6000]
        &[0xe8, 0x00, 0x20, 0x00, 0x00],                       // call +0x2000
        &[0x48, 0x8b, 0x84, 0x24, 0x00, 0xa0, 0xff, 0xff],     // mov rax, [rsp - 0x6000]
        &[0xc3],                                               // ret
    ]
    .concat();
    let orig_out = image_with_text(&deep_out_param);
    let mut emu_out = Emulator::new(orig_out, &empty_linked()).expect("create emulator");
    let ov = Overrides {
        calls: vec![(
            0,
            CallOverride {
                out_first_qword: Some(0xfeed_face_cafe_babe),
                ..Default::default()
            },
        )],
        ..Default::default()
    };
    let run = run_at(
        &mut emu_out,
        TEXT_ADDR,
        deep_out_param.len(),
        3,
        Some(&ov),
        false,
    );
    assert_eq!(run.status, Status::Ok, "{}", run.fault);
    assert_eq!(run.calls.len(), 1);
    assert_eq!(run.rax, 0xfeed_face_cafe_babe);
    emu_out.assert_clean_test();
}

#[test]
fn map_range_enforces_lazy_limit_across_page_boundaries() {
    let orig = image_with_text(&[0xc3]);
    let mut emu = Emulator::new(orig, &empty_linked()).expect("create emulator");
    let uc = emu.ensure_unicorn_mut();
    uc.emu.get_data_mut().lazy_limit = 1;

    // 8-byte access straddling two unmapped pages must fail when lazy_limit == 1.
    assert!(!map_range(&mut uc.emu, ARENA + 0x10ffc, 8));
    assert!(uc.emu.get_data().lazy.len() <= 1);
    // Unserved tail crossing and 64-bit wrap-around must also be rejected.
    assert!(!map_range(&mut uc.emu, UNSERVED_PAGE - 4, 8));
    assert!(!map_range(&mut uc.emu, u64::MAX - 2, 8));

    // Same limit enforced through guest execution on a cross-page store.
    let cross_store: Vec<u8> = [
        &[0x48, 0xb8][..],
        &(ARENA + 0x10ffc).to_le_bytes(),
        &[0x48, 0x89, 0x08, 0xc3], // mov [rax], rcx; ret
    ]
    .concat();
    let mut guest_emu =
        Emulator::new(image_with_text(&cross_store), &empty_linked()).expect("create emulator");
    guest_emu.set_lazy_limit_test(1);
    let run = run_at(&mut guest_emu, TEXT_ADDR, cross_store.len(), 1, None, false);
    assert_eq!(run.status, Status::Fault);
    assert!(
        run.fault.starts_with("WRITE_UNMAPPED"),
        "expected WRITE_UNMAPPED, got: {}",
        run.fault
    );
}

#[test]
fn need_coverage_controls_covered_block_collection() {
    let code = [0x89, 0xc8, 0xc3]; // mov eax, ecx; ret
    let mut emu = Emulator::new(image_with_text(&code), &empty_linked()).expect("create emulator");

    let without_cov = run_at(&mut emu, TEXT_ADDR, code.len(), 7, None, false);
    assert_eq!(without_cov.status, Status::Ok);
    assert!(without_cov.covered.is_empty());

    let with_cov = run_at(&mut emu, TEXT_ADDR, code.len(), 7, None, true);
    assert_eq!(with_cov.status, Status::Ok);
    assert_eq!(with_cov.covered, HashSet::from([(0, 3)]));
    assert_eq!(with_cov.rax, without_cov.rax);

    let without_cov_again = run_at(&mut emu, TEXT_ADDR, code.len(), 7, None, false);
    assert_eq!(without_cov_again.status, Status::Ok);
    assert!(without_cov_again.covered.is_empty());
    assert_eq!(without_cov_again.rax, without_cov.rax);
}
