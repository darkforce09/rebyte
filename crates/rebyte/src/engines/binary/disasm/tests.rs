use super::*;
use crate::engines::binary::orig_image::OrigImage;
use rebyte_core::project::DEFAULT_X64_IMAGE_BASE as IMAGE_BASE;

fn fixture() -> OrigImage {
    // .text holds three instructions; .rdata one float and one string.
    let mut data = vec![0u8; 0x600];
    data[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    data[0x86..0x88].copy_from_slice(&2u16.to_le_bytes());
    data[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    let section = |data: &mut Vec<u8>, at: usize, rva: u32, raw: u32, flags: u32| {
        data[at + 8..at + 12].copy_from_slice(&0x100u32.to_le_bytes());
        data[at + 12..at + 16].copy_from_slice(&rva.to_le_bytes());
        data[at + 16..at + 20].copy_from_slice(&0x100u32.to_le_bytes());
        data[at + 20..at + 24].copy_from_slice(&raw.to_le_bytes());
        data[at + 36..at + 40].copy_from_slice(&flags.to_le_bytes());
    };
    section(&mut data, 0x80 + 24 + 0xf0, 0x1000, 0x400, 0x6000_0020);
    section(&mut data, 0x80 + 24 + 0xf0 + 40, 0x2000, 0x500, 0x4000_0040);
    // mov rax, rbx; cmp ecx, 0x2a; movss xmm0, [rip + ...] -> .rdata float.
    data[0x400..0x403].copy_from_slice(&[0x48, 0x89, 0xd8]);
    data[0x403..0x406].copy_from_slice(&[0x83, 0xf9, 0x2a]);
    let disp = (IMAGE_BASE + 0x2000) as i64 - (IMAGE_BASE + 0x1000 + 14) as i64;
    data[0x406..0x40a].copy_from_slice(&[0xf3, 0x0f, 0x10, 0x05]);
    data[0x40a..0x40e].copy_from_slice(&(disp as u32).to_le_bytes());
    data[0x500..0x504].copy_from_slice(&3.5f32.to_le_bytes());
    data[0x510..0x518].copy_from_slice(b"text??\0\0");
    // At 0x1020: lea rax, [rip + ...] -> .rdata + 0x10; cmp rax, rdx;
    // lea rcx, [rip + ...] -> .rdata; mov rax, rbx. One address a `cmp` uses, one it does not.
    let lea = |at: u64, to: u64| ((IMAGE_BASE + to) as i64 - (IMAGE_BASE + at + 7) as i64) as u32;
    data[0x420..0x423].copy_from_slice(&[0x48, 0x8d, 0x05]);
    data[0x423..0x427].copy_from_slice(&lea(0x1020, 0x2010).to_le_bytes());
    data[0x427..0x42a].copy_from_slice(&[0x48, 0x39, 0xd0]);
    data[0x42a..0x42d].copy_from_slice(&[0x48, 0x8d, 0x0d]);
    data[0x42d..0x431].copy_from_slice(&lea(0x102a, 0x2000).to_le_bytes());
    data[0x431..0x434].copy_from_slice(&[0x48, 0x89, 0xd8]);
    // At 0x1040: call 0x1080 (the stack probe); call 0x1000 (not one); ret.
    data[0x440..0x445].copy_from_slice(&[0xe8, 0x3b, 0x00, 0x00, 0x00]);
    data[0x445..0x44a].copy_from_slice(&[0xe8, 0xb6, 0xff, 0xff, 0xff]);
    data[0x44a] = 0xc3;
    // At 0x1050: call rbp; test eax, eax; js. At 0x1058: the same with je.
    data[0x450..0x456].copy_from_slice(&[0xff, 0xd5, 0x85, 0xc0, 0x78, 0x00]);
    data[0x458..0x45e].copy_from_slice(&[0xff, 0xd5, 0x85, 0xc0, 0x74, 0x00]);
    // At 0x1060: call 0x1065 (direct); test eax, eax; js.
    data[0x460..0x469].copy_from_slice(&[0xe8, 0x00, 0x00, 0x00, 0x00, 0x85, 0xc0, 0x78, 0x00]);
    // At 0x1070: call rbp; test eax, eax; mov rcx, rdi; cmovle rcx, rbx.
    data[0x470..0x47b].copy_from_slice(&[
        0xff, 0xd5, 0x85, 0xc0, 0x48, 0x89, 0xf9, 0x48, 0x0f, 0x4e, 0xcb,
    ]);
    data[0x480..0x480 + STACK_PROBE.len()].copy_from_slice(&STACK_PROBE);
    OrigImage::from_bytes(data).expect("parse the fixture")
}

#[test]
fn listing_names_rip_targets() {
    let (text, references) = listing(&fixture(), IMAGE_BASE + 0x1000, 14).expect("list");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3);
    assert!(lines[0].ends_with("mov rax, rbx"), "{text}");
    assert!(lines[1].ends_with("cmp ecx, 0x2a"), "{text}");
    assert!(
        lines[2].ends_with(&format!("  # {:#x}", IMAGE_BASE + 0x2000)),
        "{text}"
    );
    assert_eq!(references, vec![IMAGE_BASE + 0x2000]);

    let (annotated, ann_refs) =
        listing_annotated(&fixture(), IMAGE_BASE + 0x1000, 14, |_| None).expect("annotated");
    assert!(
        annotated.contains(&format!("  # {:#x} = 3.5f", IMAGE_BASE + 0x2000)),
        "{annotated}"
    );
    assert_eq!(ann_refs, references);
}

#[test]
fn starts_are_instruction_offsets() {
    assert_eq!(
        starts(&fixture(), IMAGE_BASE + 0x1000, 14).expect("starts"),
        vec![0, 3, 6]
    );
}

#[test]
fn dictionary_holds_immediates_and_floats_with_neighbours() {
    let analyzed =
        starts_and_seed_constants(&fixture(), IMAGE_BASE + 0x1000, 14).expect("dictionary");
    assert_eq!(analyzed.ints, vec![41, 42, 43]);
    assert!(analyzed.floats.contains(&3.5));
    assert!(analyzed.floats.contains(&-3.5));
    assert!(analyzed.floats.contains(&7.0));
    assert!(analyzed.floats.contains(&1.75));
    assert!(analyzed.floats.windows(2).all(|pair| pair[0] <= pair[1]));
}

#[test]
fn compared_addresses_are_the_lea_targets_a_cmp_uses() {
    assert_eq!(
        compared_addresses(&fixture(), IMAGE_BASE + 0x1020, 20).expect("addresses"),
        vec![IMAGE_BASE + 0x2010]
    );
    assert!(
        compared_addresses(&fixture(), IMAGE_BASE + 0x1000, 14)
            .expect("addresses")
            .is_empty()
    );
}

#[test]
fn a_sign_test_counts_after_an_indirect_call_only() {
    let image = fixture();
    let tests = |offset: u64, size: usize| {
        tests_result_sign(&image, IMAGE_BASE + offset, size).expect("sign test")
    };
    assert!(tests(0x1050, 6), "call rbp; test eax, eax; js");
    assert!(tests(0x1070, 11), "the sign read one instruction later");
    assert!(!tests(0x1058, 6), "je reads no sign");
    assert!(!tests(0x1060, 9), "a direct call has its signature");
    assert!(!tests(0x1000, 14), "no call at all");
}

#[test]
fn stack_probes_are_the_call_targets_that_hold_the_probe() {
    assert_eq!(
        stack_probes(&fixture(), IMAGE_BASE + 0x1040, 11).expect("probes"),
        vec![IMAGE_BASE + 0x1080]
    );
    assert!(
        stack_probes(&fixture(), IMAGE_BASE + 0x1000, 14)
            .expect("probes")
            .is_empty()
    );
}

#[test]
fn describe_data_reads_bytes_float_int_and_text() {
    let text = describe_data(&fixture(), &[IMAGE_BASE + 0x2010, IMAGE_BASE + 0x2000]);
    assert!(text.contains("as float 3.5; as int 1080033280"), "{text}");
    assert!(text.contains("; as text \"text??\""), "{text}");
    assert_eq!(text.lines().count(), 2);
}

#[test]
fn describe_data_names_no_references_like_python() {
    assert_eq!(describe_data(&fixture(), &[]), "(none)");
}

#[test]
fn diff_marks_changed_instructions() {
    let game = [0x48u8, 0x89, 0xd8, 0xc3];
    let ours = [0x48u8, 0x89, 0xd0, 0xc3];
    let lines = diff(&game, &ours).expect("diff");
    assert_eq!(
        &lines[..2],
        &["--- game".to_string(), "+++ ours".to_string()]
    );
    assert!(
        lines.iter().any(|line| line == "-mov rax, rbx"),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|line| line == "+mov rax, rdx"),
        "{lines:?}"
    );
    assert!(lines.iter().any(|line| line == " ret"), "{lines:?}");
    assert!(diff(&game, &game).expect("diff").is_empty());
}

#[test]
fn diff_hides_layout_but_keeps_control_flow() {
    // Two identical jumps to different absolute targets both read as outside.
    let game = [0xebu8, 0x02, 0x90, 0x90, 0xc3];
    let ours = [0xebu8, 0x05, 0x90, 0x90, 0xc3];
    let lines = diff(&game, &ours).expect("diff");
    assert!(lines.iter().any(|line| line == "-jmp +0x4"), "{lines:?}");
    assert!(
        lines.iter().any(|line| line == "+jmp <outside>"),
        "{lines:?}"
    );
}

#[test]
fn references_matches_listing() {
    let image = fixture();
    let (_, expected) = listing(&image, IMAGE_BASE + 0x1000, 14).expect("list");
    let got = references(&image, IMAGE_BASE + 0x1000, 14).expect("references");
    assert_eq!(got, expected);
}

#[test]
fn starts_and_dictionary_matches_separate_passes() {
    let image = fixture();
    let combined = starts_and_seed_constants(&image, IMAGE_BASE + 0x1000, 14).expect("combined");
    assert_eq!(
        combined.starts,
        starts(&image, IMAGE_BASE + 0x1000, 14).expect("starts")
    );
}

#[test]
fn callee_preserved_volatiles_analyzes_leaves_and_bails_conservatively() {
    let mut data = vec![0u8; 0x800];
    data[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    data[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
    data[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    let at = 0x80 + 24 + 0xf0;
    data[at + 8..at + 12].copy_from_slice(&0x400u32.to_le_bytes());
    data[at + 12..at + 16].copy_from_slice(&0x1000u32.to_le_bytes());
    data[at + 16..at + 20].copy_from_slice(&0x400u32.to_le_bytes());
    data[at + 20..at + 24].copy_from_slice(&0x400u32.to_le_bytes());
    data[at + 36..at + 40].copy_from_slice(&0x6000_0020u32.to_le_bytes());

    let text_raw = 0x400usize;
    let base = IMAGE_BASE + 0x1000;
    let emit_call = |buf: &mut Vec<u8>, target_off: usize| {
        let next = buf.len() + 5;
        let rel = (target_off as i32) - (next as i32);
        buf.push(0xe8);
        buf.extend_from_slice(&rel.to_le_bytes());
    };
    let mut caller = Vec::new();
    emit_call(&mut caller, 0x40); // Callee A: pure leaf (xmm1..xmm5 written, reads [r9+4])
    emit_call(&mut caller, 0x80); // Callee B: writes r9d, r8b, implicit rdx via cdq
    emit_call(&mut caller, 0xa0); // Callee C: non-leaf (contains call) -> 0
    emit_call(&mut caller, 0xc0); // Callee D: indirect jmp rax -> 0
    emit_call(&mut caller, 0xe0); // Callee E: rep movsb -> clears rcx
    caller.push(0xc3);
    data[text_raw..text_raw + caller.len()].copy_from_slice(&caller);

    // Callee A (0x40): reads [r9+4], writes xmm0..xmm5 and rax, internal branch + ret.
    let callee_a: &[u8] = &[
        0x48, 0x89, 0xc8, // mov rax, rcx
        0xf3, 0x41, 0x0f, 0x10, 0x59, 0x04, // movss xmm3, dword ptr [r9 + 4]
        0x0f, 0x28, 0xcb, // movaps xmm1, xmm3
        0x0f, 0x28, 0xd3, // movaps xmm2, xmm3
        0x0f, 0x28, 0xe3, // movaps xmm4, xmm3
        0x0f, 0x28, 0xeb, // movaps xmm5, xmm3
        0x0f, 0x2f, 0xc8, // comiss xmm1, xmm0
        0x77, 0x03, // ja +3
        0x0f, 0x57, 0xc0, // xorps xmm0, xmm0
        0xc3, // ret
    ];
    data[text_raw + 0x40..text_raw + 0x40 + callee_a.len()].copy_from_slice(callee_a);

    // Callee B (0x80): xor r9d, r9d; mov r8b, 1; cdq; ret
    let callee_b: &[u8] = &[
        0x45, 0x31, 0xc9, // xor r9d, r9d
        0x41, 0xb0, 0x01, // mov r8b, 1
        0x99, // cdq (implicitly writes edx/rdx)
        0xc3, // ret
    ];
    data[text_raw + 0x80..text_raw + 0x80 + callee_b.len()].copy_from_slice(callee_b);

    // Callee C (0xa0): call +0x10; ret (non-leaf -> must bail out to 0)
    let callee_c: &[u8] = &[0xe8, 0x10, 0x00, 0x00, 0x00, 0xc3];
    data[text_raw + 0xa0..text_raw + 0xa0 + callee_c.len()].copy_from_slice(callee_c);

    // Callee D (0xc0): jmp rax (indirect jump -> must bail out to 0)
    let callee_d: &[u8] = &[0xff, 0xe0];
    data[text_raw + 0xc0..text_raw + 0xc0 + callee_d.len()].copy_from_slice(callee_d);

    // Callee E (0xe0): rep movsb; ret (clears rcx)
    let callee_e: &[u8] = &[0xf3, 0xa4, 0xc3];
    data[text_raw + 0xe0..text_raw + 0xe0 + callee_e.len()].copy_from_slice(callee_e);

    let img = OrigImage::from_bytes(data).expect("parse pe");
    let got = callee_preserved_volatiles(&img, base, caller.len(), &[]).expect("analyze");

    assert_eq!(
        got.get(&(base + 0x40)).copied(),
        Some(VOL_RCX | VOL_RDX | VOL_R8 | VOL_R9 | VOL_R10 | VOL_R11),
        "Callee A should preserve all 6 volatile GPRs and clear XMM1..XMM5"
    );
    let b_mask = got.get(&(base + 0x80)).copied().expect("Callee B present");
    assert_eq!(
        b_mask & (VOL_R9 | VOL_R8 | VOL_RDX),
        0,
        "b_mask={b_mask:#x}"
    );
    assert_eq!(
        b_mask & (VOL_RCX | VOL_R10 | VOL_R11 | VOL_XMM1),
        VOL_RCX | VOL_R10 | VOL_R11 | VOL_XMM1
    );
    assert!(
        !got.contains_key(&(base + 0xa0)),
        "non-leaf Callee C must bail out"
    );
    assert!(
        !got.contains_key(&(base + 0xc0)),
        "indirect-jump Callee D must bail out"
    );
    let e_mask = got.get(&(base + 0xe0)).copied().expect("Callee E present");
    assert_eq!(e_mask & VOL_RCX, 0, "rep movsb must clear RCX");
}

#[test]
fn analyze_orig_function_matches_all_individual_queries_and_caches() {
    use std::sync::Arc;

    let image = fixture();
    let cases = [
        (IMAGE_BASE + 0x1000, 14usize),
        (IMAGE_BASE + 0x1020, 20),
        (IMAGE_BASE + 0x1040, 11),
        (IMAGE_BASE + 0x1050, 6),
        (IMAGE_BASE + 0x1070, 11),
        (IMAGE_BASE + 0x1080, STACK_PROBE.len()),
    ];
    for (addr, size) in cases {
        let single = analyze_orig_function(&image, addr, size).expect("single pass");
        let cached = analyze_orig_function(&image, addr, size).expect("cached pass");
        assert!(Arc::ptr_eq(&single, &cached), "must hit OrigImage cache");

        let refs = references(&image, addr, size).expect("references");
        let probes = stack_probes(&image, addr, size).expect("stack_probes");
        let seed = starts_and_seed_constants(&image, addr, size).expect("starts_and_seed");
        let cmp = compared_addresses(&image, addr, size).expect("compared_addresses");
        let sign = tests_result_sign(&image, addr, size).expect("tests_result_sign");
        let vols =
            callee_preserved_volatiles(&image, addr, size, &probes).expect("preserved_volatiles");
        let cfg = function_cfg(&image, addr, size).expect("function_cfg");

        assert_eq!(single.references, refs);
        assert_eq!(single.probes, probes);
        assert_eq!(single.starts, seed.starts);
        assert_eq!(single.extra_ints, seed.ints);
        assert_eq!(single.extra_floats, seed.floats);
        assert_eq!(single.extra_ptrs, seed.ptrs);
        assert_eq!(single.compared_addresses, cmp);
        assert_eq!(single.tests_result_sign, sign);
        assert_eq!(*single.preserved_volatiles, vols);
        assert_eq!(single.cfg.indirect_jumps, cfg.indirect_jumps);
        assert_eq!(single.cfg.branches.len(), cfg.branches.len());
        for (a, b) in single.cfg.branches.iter().zip(cfg.branches.iter()) {
            assert_eq!(a.offset, b.offset);
            assert_eq!(a.fallthrough, b.fallthrough);
            assert_eq!(a.target, b.target);
            assert_eq!(a.block_ints, b.block_ints);
            assert_eq!(a.block_floats, b.block_floats);
            assert_eq!(a.block_ptrs, b.block_ptrs);
            assert_eq!(a.block_ptr_offsets, b.block_ptr_offsets);
            assert_eq!(a.is_float_cmp, b.is_float_cmp);
            assert_eq!(a.bit_mask, b.bit_mask);
        }
    }
}

fn image_with_text(code: &[u8]) -> OrigImage {
    let text_sz = code.len().max(0x100).next_multiple_of(0x100);
    let data_raw = 0x400 + text_sz;
    let mut data = vec![0u8; data_raw + 0x100];
    data[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    data[0x86..0x88].copy_from_slice(&2u16.to_le_bytes());
    data[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    let section = |data: &mut Vec<u8>, at: usize, rva: u32, sz: u32, raw: u32, flags: u32| {
        data[at + 8..at + 12].copy_from_slice(&sz.to_le_bytes());
        data[at + 12..at + 16].copy_from_slice(&rva.to_le_bytes());
        data[at + 16..at + 20].copy_from_slice(&sz.to_le_bytes());
        data[at + 20..at + 24].copy_from_slice(&raw.to_le_bytes());
        data[at + 36..at + 40].copy_from_slice(&flags.to_le_bytes());
    };
    let text_rva_end = (0x1000 + text_sz as u32).next_multiple_of(0x1000);
    section(
        &mut data,
        0x80 + 24 + 0xf0,
        0x1000,
        text_sz as u32,
        0x400,
        0x6000_0020,
    );
    section(
        &mut data,
        0x80 + 24 + 0xf0 + 40,
        text_rva_end,
        0x100,
        data_raw as u32,
        0x4000_0040,
    );
    data[0x400..0x400 + code.len()].copy_from_slice(code);
    OrigImage::from_bytes(data).expect("valid synthetic image")
}

#[test]
fn function_cfg_extracts_base_relative_lea_offsets_and_ignores_rip_lea() {
    let addr = IMAGE_BASE + 0x1000;
    // lea rax, [rdi + 0x14]; cmp rdx, rax; je +2; xor eax, eax; ret
    let code = [
        0x48, 0x8d, 0x47, 0x14, 0x48, 0x39, 0xc2, 0x74, 0x02, 0x31, 0xc0, 0xc3,
    ];
    let img = image_with_text(&code);
    let cfg = function_cfg(&img, addr, code.len()).expect("cfg");
    assert_eq!(cfg.branches.len(), 1);
    assert_eq!(cfg.branches[0].block_ptr_offsets, vec![0x14]);
}

#[test]
fn classify_missed_identifies_devirt_tail_trap_and_self_ref_patterns() {
    let addr = IMAGE_BASE + 0x1000;

    // 1. MSVC speculative devirtualization fallback after `.rdata` lea.
    let disp = ((IMAGE_BASE + 0x2000) as i64 - (addr + 7) as i64) as i32;
    let mut devirt = vec![0x48, 0x8d, 0x05];
    devirt.extend_from_slice(&disp.to_le_bytes());
    devirt.extend_from_slice(&[
        0x48, 0x39, 0xc8, // cmp rax, rcx
        0x75, 0x07, // jne +7 -> offset 19
        0xe8, 0x20, 0x00, 0x00, 0x00, // call direct
        0xeb, 0x02, // jmp +2 -> offset 21
        0xff, 0xd0, // call rax (offset 19, missed)
        0xc3, // ret (offset 21)
    ]);
    let img = image_with_text(&devirt);
    let diags = classify_missed(&img, addr, devirt.len(), &[addr + 19]).expect("devirt");
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].category, MissedCategory::MsvcDevirtFallback);
    assert!(diags[0].suggested_reason.is_some());

    // 2. Post-ret unreachable tail block.
    let tail = [0x31, 0xc0, 0xc3, 0x89, 0xc8, 0xc3];
    let img = image_with_text(&tail);
    let diags = classify_missed(&img, addr, tail.len(), &[addr + 3, addr + 5]).expect("tail");
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].category, MissedCategory::PostRetTailBlock);

    // 3. Compiler trap / alignment padding (`ud2; int3`).
    let trap = [0x31, 0xc0, 0xc3, 0x0f, 0x0b, 0xcc];
    let img = image_with_text(&trap);
    let diags = classify_missed(&img, addr, trap.len(), &[addr + 3, addr + 5]).expect("trap");
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].category, MissedCategory::AlignmentOrTrap);

    // 4. Self-referential `lea [rdi + 0x14]; cmp; je` branch.
    let self_ref = [
        0x48, 0x8d, 0x47, 0x14, 0x48, 0x39, 0xc2, 0x74, 0x03, 0x31, 0xc0, 0xc3, 0xb0, 0x01, 0xc3,
    ];
    let img = image_with_text(&self_ref);
    let diags =
        classify_missed(&img, addr, self_ref.len(), &[addr + 12, addr + 14]).expect("self_ref");
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].category, MissedCategory::SelfRefPointerCompare);

    // 5. MSVC `_alloca` 64-bit overflow clamp (`lea rcx, [rax+0xf]; cmp rcx, rax; ja; mov rcx, 0x0ffffffffffffff0`).
    let alloca_clamp = [
        0x48, 0x8d, 0x48, 0x0f, // lea rcx, [rax + 0xf] (0..4)
        0x48, 0x3b, 0xc8, // cmp rcx, rax (4..7)
        0x77, 0x0a, // ja +10 -> offset 19 (7..9)
        0x48, 0xb9, 0xf0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        0x0f, // mov rcx, 0x0ffffffffffffff0 (9..19, missed)
        0xc3, // ret (19)
    ];
    let img = image_with_text(&alloca_clamp);
    let diags = classify_missed(&img, addr, alloca_clamp.len(), &[addr + 9]).expect("alloca");
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].category, MissedCategory::MsvcAllocaOverflowClamp);
    assert!(diags[0].suggested_reason.is_some());
    // 6. `inc eax` behind `xor ebx, ebx; test rbx, rbx; je`: the jump is always taken.
    let dead = [0x31, 0xdb, 0x48, 0x85, 0xdb, 0x74, 0x02, 0xff, 0xc0, 0xc3];
    let img = image_with_text(&dead);
    let diags = classify_missed(&img, addr, dead.len(), &[addr + 7]).expect("dead");
    assert_eq!(diags[0].category, MissedCategory::ConstantGuard);
}

#[test]
fn classified_diff_separates_reg_offset_imm_and_missing_instructions() {
    // orig: mov eax, [rcx+0x10]; add eax, 5; ret
    let orig: &[u8] = &[0x8b, 0x41, 0x10, 0x83, 0xc0, 0x05, 0xc3];
    // recomp: mov eax, [rcx+0x18]; add eax, 7; nop; ret
    let recomp: &[u8] = &[0x8b, 0x41, 0x18, 0x83, 0xc0, 0x07, 0x90, 0xc3];
    let lines = classified_diff(orig, recomp).expect("classified_diff");
    let joined = lines.join("\n");
    assert!(joined.contains("Diff summary:"), "{joined}");
    assert!(
        joined.contains("\no "),
        "expected offset diff marker 'o':\n{joined}"
    );
    assert!(
        joined.contains("\ni "),
        "expected immediate diff marker 'i':\n{joined}"
    );
    assert!(
        joined.contains("\n> "),
        "expected extra insn marker '>':\n{joined}"
    );
}

#[test]
fn backward_dataflow_slice_and_dynamic_msvc_pre_hints_work() {
    use crate::engines::emulator::{ExecTraceStep, SliceTarget, backward_slice_steps};
    use crate::engines::llm::prompts::dynamic_msvc_pre_hints;

    let steps = vec![
        ExecTraceStep {
            va: 0x140001000,
            len: 3,
            reads_regs: 1 << 1,  // rcx
            writes_regs: 1 << 0, // rax
            mem_read_addr: 0x200010,
            mem_width: 4,
            ..ExecTraceStep::default()
        },
        ExecTraceStep {
            va: 0x140001003,
            len: 3,
            reads_regs: 1 << 2,  // unrelated rdx
            writes_regs: 1 << 8, // unrelated r8
            ..ExecTraceStep::default()
        },
        ExecTraceStep {
            va: 0x140001006,
            len: 3,
            reads_regs: 1 << 0, // rax
            mem_write_addr: 0x200020,
            mem_width: 4,
            lhs_val: 0x200020,
            rhs_val: 42,
            ..ExecTraceStep::default()
        },
    ];
    let slice = backward_slice_steps(&steps, SliceTarget::Mem(0x200020), 10);
    let vas: Vec<u64> = slice.iter().map(|s| s.va).collect();
    assert_eq!(vas, vec![0x140001000, 0x140001006]);

    // sqrtss xmm0, xmm0; maxss xmm0, xmm1; ret
    let fp_code: &[u8] = &[0xf3, 0x0f, 0x51, 0xc0, 0xf3, 0x0f, 0x5f, 0xc1, 0xc3];
    let img = image_with_text(fp_code);
    let hints = dynamic_msvc_pre_hints(&img, IMAGE_BASE + 0x1000, fp_code.len(), "", "");
    assert!(hints.contains("sqrtSS"), "{hints}");
    assert!(hints.contains("fmaxSS"), "{hints}");
}

#[test]
fn cfg_outline_summarizes_large_function_frame_loops_calls_and_offsets() {
    let mut pe = vec![0u8; 0x1000];
    pe[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    pe[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
    pe[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    let at = 0x80 + 24 + 0xf0;
    pe[at + 8..at + 12].copy_from_slice(&0x800u32.to_le_bytes());
    pe[at + 12..at + 16].copy_from_slice(&0x1000u32.to_le_bytes());
    pe[at + 16..at + 20].copy_from_slice(&0x800u32.to_le_bytes());
    pe[at + 20..at + 24].copy_from_slice(&0x400u32.to_le_bytes());
    pe[at + 36..at + 40].copy_from_slice(&0x6000_0020u32.to_le_bytes());
    for b in &mut pe[0x400..0x400 + 1040] {
        *b = 0x90;
    }
    let head: &[u8] = &[
        0x53, // push rbx
        0x48, 0x83, 0xec, 0x38, // sub rsp, 0x38
        0x8b, 0x41, 0x18, // mov eax, [rcx+0x18]
        0xe8, 0x00, 0x05, 0x00, 0x00, // call external
        0x75, 0xf6, // jne back-edge loop
    ];
    pe[0x400..0x400 + head.len()].copy_from_slice(head);
    pe[0x400 + 1039] = 0xc3;
    let img = OrigImage::from_bytes(pe).expect("parse large fixture");
    let outline = build_cfg_outline(&img, IMAGE_BASE + 0x1000, 1040, |_| {
        Some("VERIFIED: void foo()".to_string())
    });
    assert!(outline.contains("Structural Outline"), "{outline}");
    assert!(outline.contains("stack frame: 0x38 B"), "{outline}");
    assert!(outline.contains("rbx"), "{outline}");
    assert!(outline.contains("Loops (1)"), "{outline}");
    assert!(outline.contains("VERIFIED: void foo()"), "{outline}");
    assert!(outline.contains("+0x18"), "{outline}");
}

#[test]
fn starts_leave_out_padding_and_jumps_that_cannot_execute() {
    // jmp +2 (to the nop); jmp +1 (dead); nop (a jump target); ret; nop; int3 (both dead).
    let code = [0xeb, 0x02, 0xeb, 0x01, 0x90, 0xc3, 0x90, 0xcc];
    let image = image_with_text(&code);
    let analysis =
        analyze_orig_function(&image, IMAGE_BASE + 0x1000, code.len()).expect("analysis");
    assert_eq!(analysis.starts, vec![0, 4, 5]);
}

#[test]
fn noreturn_targets_are_the_calls_followed_by_padding() {
    // call +0x1b (returns into `ret`); ret; call +0x25 (followed by int3); int3.
    let code = [
        0xe8, 0x1b, 0x00, 0x00, 0x00, 0xc3, 0xe8, 0x25, 0x00, 0x00, 0x00, 0xcc,
    ];
    let image = image_with_text(&code);
    let analysis =
        analyze_orig_function(&image, IMAGE_BASE + 0x1000, code.len()).expect("analysis");
    assert_eq!(analysis.noreturn, vec![IMAGE_BASE + 0x1030]);
}

#[test]
fn code_size_completes_a_cut_last_instruction() {
    // add rsp, 0x28; ret; int3 padding.
    let image = image_with_text(&[0x48, 0x83, 0xc4, 0x28, 0xc3, 0xcc, 0xcc]);
    let address = IMAGE_BASE + 0x1000;
    assert_eq!(code_size(&image, address, 2), 5);
    assert_eq!(code_size(&image, address, 4), 5);
    assert_eq!(code_size(&image, address, 5), 5);
}

/// Whether the instructions of `bytes` test the sign of an indirect call's result, and whether
/// they update a counter with a locked instruction.
fn patterns_of(bytes: &[u8]) -> (bool, bool) {
    super::engine::with_engine(|engine| {
        let insns = engine.disasm_all(bytes, IMAGE_BASE + 0x1000)?;
        Ok((
            super::call_patterns::tests_result_sign_from_insns(engine, &insns),
            super::call_patterns::counts_references_from_insns(&insns),
        ))
    })
    .expect("disassembly")
}

#[test]
fn a_sign_test_may_stand_a_few_instructions_behind_the_call() {
    // call [rax+0x218]; movsxd rbx, eax; lea rdi, [rsi+0x2990]; test eax, eax; jns
    let behind = [
        0xff, 0x90, 0x18, 0x02, 0x00, 0x00, 0x48, 0x63, 0xd8, 0x48, 0x8d, 0xbe, 0x90, 0x29, 0x00,
        0x00, 0x85, 0xc0, 0x79, 0x19,
    ];
    assert!(patterns_of(&behind).0);
    // call [rax+0x218]; mov eax, 1; test eax, eax; jns: the call's result is gone
    let overwritten = [
        0xff, 0x90, 0x18, 0x02, 0x00, 0x00, 0xb8, 0x01, 0x00, 0x00, 0x00, 0x85, 0xc0, 0x79, 0x19,
    ];
    assert!(!patterns_of(&overwritten).0);
    // call [rax+0x218]; five times mov rbx, rbx; test eax, eax; jns: one instruction too far
    let mut far = vec![0xff, 0x90, 0x18, 0x02, 0x00, 0x00];
    for _ in 0..5 {
        far.extend([0x48, 0x89, 0xdb]);
    }
    far.extend([0x85, 0xc0, 0x79, 0x19]);
    assert!(!patterns_of(&far).0);
}

#[test]
fn a_locked_counter_update_marks_a_function_that_counts_references() {
    // lock xadd dword ptr [rdx], eax; cmp eax, 1
    assert!(patterns_of(&[0xf0, 0x0f, 0xc1, 0x02, 0x83, 0xf8, 0x01]).1);
    // lock dec dword ptr [rcx + 8]
    assert!(patterns_of(&[0xf0, 0xff, 0x49, 0x08]).1);
    // xadd dword ptr [rdx], eax without the lock; mov eax, [rdx]; cmp eax, 1
    assert!(!patterns_of(&[0x0f, 0xc1, 0x02, 0x8b, 0x02, 0x83, 0xf8, 0x01]).1);
}

fn image_with_pdata(text_code: &[u8], pdata_entries: &[(u32, u32, u8)]) -> OrigImage {
    let mut data = vec![0u8; 0xb00];
    data[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    data[0x86..0x88].copy_from_slice(&3u16.to_le_bytes());
    data[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    // OptionalHeader64 magic (0x20b) + ImageBase + Exception DataDirectory[3].
    data[0x98..0x9a].copy_from_slice(&0x20bu16.to_le_bytes());
    data[0xb0..0xb8].copy_from_slice(&IMAGE_BASE.to_le_bytes());
    let pdata_size = (pdata_entries.len() * 12) as u32;
    data[0x120..0x124].copy_from_slice(&0x3000u32.to_le_bytes());
    data[0x124..0x128].copy_from_slice(&pdata_size.to_le_bytes());

    let section = |data: &mut Vec<u8>, at: usize, rva: u32, size: u32, raw: u32, flags: u32| {
        data[at + 8..at + 12].copy_from_slice(&size.to_le_bytes());
        data[at + 12..at + 16].copy_from_slice(&rva.to_le_bytes());
        data[at + 16..at + 20].copy_from_slice(&size.to_le_bytes());
        data[at + 20..at + 24].copy_from_slice(&raw.to_le_bytes());
        data[at + 36..at + 40].copy_from_slice(&flags.to_le_bytes());
    };
    let sec_base = 0x80 + 24 + 0xf0;
    section(&mut data, sec_base, 0x1000, 0x400, 0x400, 0x6000_0020);
    section(&mut data, sec_base + 40, 0x2000, 0x100, 0x800, 0x4000_0040);
    section(&mut data, sec_base + 80, 0x3000, 0x100, 0x900, 0x4000_0040);

    data[0x400..0x400 + text_code.len()].copy_from_slice(text_code);
    for (idx, &(begin_off, end_off, flags)) in pdata_entries.iter().enumerate() {
        let unwind_off = idx * 4;
        data[0x800 + unwind_off] = (flags << 3) | 1;
        let entry_at = 0x900 + idx * 12;
        data[entry_at..entry_at + 4].copy_from_slice(&(0x1000 + begin_off).to_le_bytes());
        data[entry_at + 4..entry_at + 8].copy_from_slice(&(0x1000 + end_off).to_le_bytes());
        data[entry_at + 8..entry_at + 12]
            .copy_from_slice(&(0x2000 + unwind_off as u32).to_le_bytes());
    }
    OrigImage::from_bytes(data).expect("valid pdata test image")
}

#[test]
fn pdata_recovers_chained_truncation_past_ret_and_64_bytes_and_guards_overlap() {
    let mut code = Vec::new();
    // 0..12: early branch + early `ret` where Ghidra truncated.
    code.extend_from_slice(&[
        0x85, 0xc9, // test ecx, ecx
        0x74, 0x06, // je +6 -> offset 10
        0x31, 0xc0, // xor eax, eax
        0xc3, // ret (early exit)
        0x90, 0x90, 0x90, // alignment inside block
        0x89, 0xc8, // mov eax, ecx (offset 10..12)
    ]);
    // 12..120: 108 bytes of real cold-block code (> CODE_SIZE_SEARCH = 64 B), ending in `ret`.
    for _ in 0..35 {
        code.extend_from_slice(&[0x48, 0x89, 0xc8]); // mov rax, rcx (3 bytes * 35 = 105)
    }
    code.extend_from_slice(&[0x31, 0xc0, 0xc3]); // xor eax, eax; ret -> offset 120
    // 120..124: multi-byte NOP + int3 padding at tail of chained `.pdata`.
    code.extend_from_slice(&[0x66, 0x90, 0xcc, 0xcc]);

    let img = image_with_pdata(&code, &[(0, 48, 0x0), (48, 124, 0x4)]);
    let addr = IMAGE_BASE + 0x1000;
    assert_eq!(pdata_code_size(&img, addr, None), Some(120));
    assert_eq!(code_size(&img, addr, 7), 120);
    assert_eq!(code_size(&img, addr, 12), 120);
    assert!(pdata_boundary_warning(&img, addr, 12).is_some());
    assert!(pdata_boundary_warning(&img, addr, 120).is_none());

    // Overlap guard: refuse extending across a neighboring function inside the `.pdata` range.
    assert_eq!(pdata_code_size(&img, addr, Some(addr + 64)), None);
    assert_eq!(code_size_bounded(&img, addr, 7, Some(addr + 64)), 7);
}

#[test]
fn pdata_strips_direct_and_indirect_switch_jump_tables_and_multibyte_nops() {
    let mut code = Vec::new();
    // 0..16: 16-byte function body ending in `ret` (4-byte aligned end).
    code.extend_from_slice(&[
        0x83, 0xf9, 0x05, // cmp ecx, 5
        0x77, 0x0a, // ja +10
        0x31, 0xc0, // xor eax, eax
        0xc3, // ret
        0xb8, 0x01, 0x00, 0x00, 0x00, // mov eax, 1
        0x90, 0x90, 0xc3, // nop; nop; ret (offset 16)
    ]);
    // 16..28: 3-entry 4-byte RVA switch jump table pointing into [0x1000..0x1010).
    for target in [0x1005u32, 0x1008u32, 0x100du32] {
        code.extend_from_slice(&target.to_le_bytes());
    }
    // 28..34: 6-byte indirect switch byte-index table (values in 0..3).
    code.extend_from_slice(&[0, 1, 2, 0, 1, 2]);
    // 34..40: multi-byte NOP + int3 padding.
    code.extend_from_slice(&[0x66, 0x90, 0xcc, 0xcc, 0xcc, 0xcc]);

    let img = image_with_pdata(&code, &[(0, code.len() as u32, 0x0)]);
    let addr = IMAGE_BASE + 0x1000;
    assert_eq!(pdata_code_size(&img, addr, None), Some(16));
    assert_eq!(code_size(&img, addr, 16), 16);
    assert!(pdata_boundary_warning(&img, addr, 16).is_none());
}

#[test]
fn classified_diff_with_metrics_computes_weighted_match_pct() {
    let orig: &[u8] = &[0x8b, 0x41, 0x10, 0x83, 0xc0, 0x05, 0xc3];
    let exact = classified_diff_with_metrics(orig, orig).expect("exact");
    assert_eq!(exact.metrics.match_pct, 100.0);
    assert!(exact.lines.is_empty());

    // Reg-only diff on instruction 1 (edx instead of eax) + exact match on ret.
    let reg_orig: &[u8] = &[0x48, 0x89, 0xd8, 0xc3]; // mov rax, rbx; ret
    let reg_ours: &[u8] = &[0x48, 0x89, 0xd0, 0xc3]; // mov rax, rdx; ret
    let reg_diff = classified_diff_with_metrics(reg_orig, reg_ours).expect("reg diff");
    assert_eq!(reg_diff.metrics.matched, 1);
    assert_eq!(reg_diff.metrics.reg_only, 1);
    assert!((reg_diff.metrics.match_pct - 87.5).abs() < 1e-3);
    assert!(
        reg_diff.lines[0].contains("87.5% match"),
        "{:?}",
        reg_diff.lines[0]
    );
}

#[test]
fn loop_collapse_detects_4x_and_8x_unrolled_blocks_and_collapses_listing() {
    let base = IMAGE_BASE + 0x1000;
    // 4x unrolled 2-insn block: `mov eax, [rcx + disp8]; add [rdx + disp8], eax` with stride +0x4.
    let mut code4 = Vec::new();
    for i in 0..4u8 {
        let disp = 0x10u8 + i * 4;
        code4.extend_from_slice(&[0x8b, 0x41, disp, 0x01, 0x42, disp]);
    }
    code4.push(0xc3);
    let loops4 = detect_unrolled_loops_from_bytes(&code4, base);
    assert_eq!(loops4.len(), 1, "{loops4:?}");
    assert_eq!(loops4[0].repeat_count, 4);
    assert_eq!(loops4[0].block_insns, 2);
    assert_eq!(loops4[0].stride, 4);
    assert_eq!(loops4[0].base_disp, 0x10);
    assert_eq!(
        loops4[0].summary,
        "UNROLLED_LOOP x4 (stride +0x4, base offset 0x10)"
    );

    // 3x block must NOT collapse (MIN_UNROLL_REPEATS == 4).
    let mut code3 = Vec::new();
    for i in 0..3u8 {
        let disp = 0x10u8 + i * 4;
        code3.extend_from_slice(&[0x8b, 0x41, disp, 0x01, 0x42, disp]);
    }
    assert!(detect_unrolled_loops_from_bytes(&code3, base).is_empty());

    // 8x unrolled 1-insn block: `mov dword ptr [rcx + disp], 0` with stride +0x10
    // (crosses x86-64 `disp8` +0x70 -> `disp32` +0x80 encoding boundary seamlessly!).
    let mut code8 = Vec::new();
    let mut listing_lines = Vec::new();
    for i in 0..8u32 {
        let disp = 0x10u32 + i * 0x10;
        let va = base + code8.len() as u64;
        listing_lines.push(format!("  {va:#x}: mov dword ptr [rcx + {disp:#x}], 0"));
        if disp <= 0x7f {
            code8.extend_from_slice(&[0xc7, 0x41, disp as u8, 0, 0, 0, 0]);
        } else {
            code8.extend_from_slice(&[0xc7, 0x81]);
            code8.extend_from_slice(&disp.to_le_bytes());
            code8.extend_from_slice(&[0, 0, 0, 0]);
        }
    }
    code8.push(0xc3);
    let loops8 = detect_unrolled_loops_from_bytes(&code8, base);
    assert_eq!(loops8.len(), 1, "{loops8:?}");
    assert_eq!(loops8[0].repeat_count, 8);
    assert_eq!(loops8[0].stride, 0x10);
    assert_eq!(
        loops8[0].summary,
        "UNROLLED_LOOP x8 (stride +0x10, base offset 0x10)"
    );
    let collapsed = collapse_disasm_listing(&listing_lines.join("\n"), &loops8);
    assert!(collapsed.contains("0x10], 0") && collapsed.contains("0x20], 0"));
    assert!(collapsed.contains("UNROLLED_LOOP x8 (stride +0x10, base offset 0x10)"));
    assert!(collapsed.contains("0x80], 0"), "{collapsed}");
    assert!(!collapsed.contains("0x40], 0"), "{collapsed}");
}

#[test]
fn eh_skeleton_parses_synthetic_pe64_funcinfo_and_recovers_funclet_dtor() {
    let mut data = vec![0u8; 0xf00];
    let w32 = |b: &mut [u8], o: usize, v: u32| b[o..o + 4].copy_from_slice(&v.to_le_bytes());
    let wi32 = |b: &mut [u8], o: usize, v: i32| b[o..o + 4].copy_from_slice(&v.to_le_bytes());
    w32(&mut data, 0x3c, 0x80);
    data[0x86..0x88].copy_from_slice(&3u16.to_le_bytes());
    data[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    data[0x98..0x9a].copy_from_slice(&0x20bu16.to_le_bytes());
    data[0xb0..0xb8].copy_from_slice(&IMAGE_BASE.to_le_bytes());
    w32(&mut data, 0x120, 0x3000);
    w32(&mut data, 0x124, 12);

    let sb = 0x80 + 24 + 0xf0;
    for (idx, (rva, sz, raw, fl)) in [
        (0x1000, 0x400, 0x400, 0x6000_0020u32),
        (0x2000, 0x400, 0x800, 0x4000_0040),
        (0x3000, 0x100, 0xc00, 0x4000_0040),
    ]
    .into_iter()
    .enumerate()
    {
        let at = sb + idx * 40;
        for (off, val) in [(8, sz), (12, rva), (16, sz), (20, raw), (36, fl)] {
            w32(&mut data, at + off, val);
        }
    }

    data[0x400] = 0xc3; // function body (0x1000..0x1040)
    // Cleanup funclet 0 @ RVA 0x1100: `lea rcx, [rbp+0x20]; call RVA 0x1300; ret`
    data[0x500..0x505].copy_from_slice(&[0x48, 0x8d, 0x4d, 0x20, 0xe8]);
    wi32(&mut data, 0x505, 0x1300 - (0x1100 + 9));
    data[0x509] = 0xc3;
    // Cleanup funclet 1 @ RVA 0x1120: `lea rcx, [rsp+0x30]; jmp RVA 0x1340`
    data[0x520..0x526].copy_from_slice(&[0x48, 0x8d, 0x4c, 0x24, 0x30, 0xe9]);
    wi32(&mut data, 0x526, 0x1340 - (0x1120 + 10));

    // .xdata UNWIND_INFO (UNW_FLAG_EHANDLER) -> FuncInfo @ RVA 0x2020 (magic 0x1993_0522)
    data[0x800] = (0x01 << 3) | 1;
    w32(&mut data, 0x804, 0x1200);
    w32(&mut data, 0x808, 0x2020);
    for (o, v) in [
        (0x820, 0x1993_0522),
        (0x824, 2),
        (0x828, 0x2060),
        (0x82c, 1),
        (0x830, 0x2080),
        (0x834, 2),
        (0x838, 0x20c0),
        (0x844, 1),
        (0x864, 0x1100),
        (0x86c, 0x1120),
        (0x884, 1),
        (0x888, 2),
        (0x88c, 1),
        (0x890, 0x20a0),
        (0x8ac, 0x1180),
        (0x8c0, 0x1000),
        (0x8c8, 0x1020),
        (0xc00, 0x1000),
        (0xc04, 0x1040),
        (0xc08, 0x2000),
    ] {
        w32(&mut data, o, v);
    }
    for (o, v) in [
        (0x83c, -0x18),
        (0x860, -1),
        (0x868, 0),
        (0x880, 0),
        (0x8c4, -1),
        (0x8cc, 0),
    ] {
        wi32(&mut data, o, v);
    }

    let img = OrigImage::from_bytes(data).expect("valid EH PE");
    let fn_va = IMAGE_BASE + 0x1000;
    let info = parse_eh_func_info(&img, fn_va).expect("parsed FuncInfo");
    assert_eq!(info.magic & 0x1fff_ffff, 0x1993_0522);
    assert_eq!(info.max_state, 2);
    assert_eq!(info.unwind_map.len(), 2);
    assert_eq!(info.unwind_map[0].dtor_va, Some(IMAGE_BASE + 0x1300));
    assert_eq!(info.unwind_map[0].stack_offset, Some(("rbp", 0x20)));
    assert_eq!(info.unwind_map[1].dtor_va, Some(IMAGE_BASE + 0x1340));
    assert_eq!(info.unwind_map[1].stack_offset, Some(("rsp", 0x30)));
    assert_eq!(
        info.try_blocks[0].handlers[0].handler_va,
        IMAGE_BASE + 0x1180
    );

    let md = build_eh_skeleton(&img, fn_va, |va| {
        (va == IMAGE_BASE + 0x1300).then(|| "RStringB::~RStringB".to_string())
    });
    assert!(
        md.contains("# MSVC C++ EH Object-Lifetime Skeleton"),
        "{md}"
    );
    assert!(
        md.contains("RStringB::~RStringB") && md.contains("[rbp+0x20]"),
        "{md}"
    );
    assert!(md.contains("try states 0..=1"), "{md}");
}

#[test]
fn region_skeleton_partitions_large_function_into_3_to_8_regions_and_repeated_blocks() {
    let mut code = vec![
        0x48, 0x83, 0xec, 0x28, 0x48, 0x85, 0xc9, 0x74, 0x02, 0x31, 0xc0,
    ];
    let block14: &[u8] = &[
        0x8b, 0x41, 0x04, 0x83, 0xc0, 0x01, 0x89, 0x41, 0x04, 0x8b, 0x51, 0x08, 0x01, 0xc2, 0x89,
        0x51, 0x08, 0x48, 0x8b, 0x41, 0x10, 0x48, 0x85, 0xc0, 0x8b, 0x41, 0x18, 0x83, 0xe8, 0x01,
        0x89, 0x41, 0x18, 0x8b, 0x51, 0x1c, 0x31, 0xc2, 0x89, 0x51, 0x1c,
    ];
    code.extend_from_slice(block14);
    while code.len() < 700 {
        code.extend_from_slice(&[0x8b, 0x41, 0x20, 0xe8, 0x00, 0x40, 0x00, 0x00]);
    }
    code.extend_from_slice(&[0x31, 0xd2, 0xff, 0xc2, 0x83, 0xfa, 0x10, 0x72, 0xf9]); // loop
    while code.len() < 2_050 {
        code.extend_from_slice(&[0x8b, 0x41, 0x20, 0xe8, 0x00, 0x40, 0x00, 0x00]);
    }
    code.extend_from_slice(block14);
    code.extend_from_slice(&[0x48, 0x83, 0xc4, 0x28, 0xc3]);

    let img = image_with_text(&code);
    let plan = partition_regions(
        &img,
        IMAGE_BASE + 0x1000,
        code.len(),
        "void f() { while (i < 16) {} }",
    )
    .expect("large function should partition");
    assert!(
        (3..=8).contains(&plan.regions.len()),
        "got {}",
        plan.regions.len()
    );
    assert_eq!(plan.regions[0].kind, RegionKind::PrologueGuards);
    assert_eq!(plan.regions.last().unwrap().kind, RegionKind::Epilogue);
    assert!(
        plan.regions.iter().any(|r| r.kind == RegionKind::MainLoop),
        "{:?}",
        plan.regions
    );
    assert!(
        plan.regions
            .iter()
            .all(|r| r.hole_id.starts_with("HOLE_0x"))
    );
    let md = plan.render_markdown(|_| None);
    assert!(
        md.contains("# Region Decomposition Map") && md.contains("HOLE_0x"),
        "{md}"
    );
    let repeated = scan_repeated_blocks_from_bytes(&code, IMAGE_BASE + 0x1000);
    assert!(
        repeated
            .iter()
            .any(|rb| rb.insn_len >= 12 && rb.offsets.len() >= 2),
        "{repeated:?}"
    );
}

#[test]
fn ways_to_an_instruction_follow_jumps_and_falls() {
    // je +1; ret; ret: the second `ret` is reached from the jump, not from the first.
    let ways = Ways::of(&[0x74, 1, 0xc3, 0xc3], 0x1000).expect("decodes");
    let mut to_last: Vec<u64> = ways.to(0x1003).into_iter().collect();
    to_last.sort_unstable();
    assert_eq!(to_last, vec![0x1000, 0x1003]);
    assert!(ways.to(0x1001).is_empty());
}
