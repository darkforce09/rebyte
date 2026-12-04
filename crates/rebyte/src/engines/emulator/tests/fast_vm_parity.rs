//! Exhaustive differential parity tests (`FastVM` vs `UnicornBackend`) and 100-concurrency stress test.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};

use super::super::*;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::recomp_link::LinkedRecomp;
use rebyte_core::project::DEFAULT_X64_IMAGE_BASE as IMAGE_BASE;

const ADDR: u64 = IMAGE_BASE + 0x1000;

fn image_with(code: &[u8]) -> Arc<OrigImage> {
    let mut data = vec![0u8; 0x800];
    data[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    data[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
    data[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    let at = 0x80 + 24 + 0xf0;
    data[at + 8..at + 12].copy_from_slice(&0x300u32.to_le_bytes());
    data[at + 12..at + 16].copy_from_slice(&0x1000u32.to_le_bytes());
    data[at + 16..at + 20].copy_from_slice(&0x300u32.to_le_bytes());
    data[at + 20..at + 24].copy_from_slice(&0x400u32.to_le_bytes());
    data[at + 36..at + 40].copy_from_slice(&0x6000_0020u32.to_le_bytes());
    data[0x400..0x400 + code.len()].copy_from_slice(code);
    Arc::new(OrigImage::from_bytes(data).expect("parse fixture"))
}

fn empty_linked() -> LinkedRecomp {
    LinkedRecomp {
        entry: 0,
        blobs: Vec::new(),
        code: Vec::new(),
        section_bases: HashMap::new(),
        notes: Vec::new(),
    }
}

fn assert_parity(code: &[u8], seeds: std::ops::RangeInclusive<u64>, overrides: Option<&Overrides>) {
    let orig = image_with(code);
    let linked = empty_linked();
    let mut emu = Emulator::new(orig, &linked).expect("create emulator");
    let sigs = Arc::new(HashMap::new());
    for seed in seeds {
        let spec = RunSpec {
            entry: ADDR,
            low: ADDR,
            high: ADDR + code.len() as u64,
            extra: &[],
            seed,
            own: None,
            signatures: &sigs,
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
            need_coverage: true,
        };
        let (fast, uc) = emu.run_both_backends(&spec);
        let fast = fast.expect("expected FastVM native support without fallback");
        assert_eq!(fast.status, uc.status, "seed {seed} status");
        assert_eq!(fast.rax, uc.rax, "seed {seed} rax");
        assert_eq!(fast.xmm0, uc.xmm0, "seed {seed} xmm0");
        assert_eq!(fast.calls, uc.calls, "seed {seed} calls");
        assert_eq!(fast.writes, uc.writes, "seed {seed} writes");
        if fast.status == Status::Fault {
            assert_eq!(
                fast.fault.split_whitespace().next(),
                uc.fault.split_whitespace().next(),
                "seed {seed} fault kind: fast={} uc={}",
                fast.fault,
                uc.fault
            );
        }
    }
}

#[test]
fn int_alu_flags_shifts_mul_div_and_bit_ops_match_unicorn() {
    // Exercises add/adc/sub/sbb/neg/shifts(incl. cl=0)/rol/ror/shld/imul/mul/idiv/bt/bsf/bsr/cmov/setcc/xadd/cmpxchg/rep-stosb.
    let code: Vec<u8> = [
        &[0x48, 0x89, 0xc8][..],         // mov rax, rcx
        &[0x48, 0x01, 0xd0],             // add rax, rdx
        &[0x48, 0x11, 0xc8],             // adc rax, rcx
        &[0x48, 0x29, 0xd0],             // sub rax, rdx
        &[0x48, 0x19, 0xc8],             // sbb rax, rcx
        &[0x48, 0xf7, 0xd8],             // neg rax
        &[0x48, 0xd3, 0xe0],             // shl rax, cl
        &[0x48, 0xd3, 0xe8],             // shr rax, cl
        &[0x48, 0xd3, 0xf8],             // sar rax, cl
        &[0x48, 0xc1, 0xc0, 0x07],       // rol rax, 7
        &[0x48, 0xc1, 0xc8, 0x03],       // ror rax, 3
        &[0x48, 0x0f, 0xa4, 0xd0, 0x05], // shld rax, rdx, 5
        &[0x48, 0x0f, 0xaf, 0xc2],       // imul rax, rdx
        &[0x49, 0x6b, 0xc0, 0x1d],       // imul rax, r8, 29
        &[0x48, 0x0f, 0xa3, 0xd0],       // bt rax, rdx
        &[0x0f, 0x92, 0xc2],             // setc dl
        &[0x48, 0x0f, 0xbc, 0xc8],       // bsf rcx, rax
        &[0x0f, 0x44, 0xc2],             // cmove eax, edx (32-bit zero-ext check!)
        &[0x48, 0x0f, 0xbd, 0xd0],       // bsr rdx, rax
        &[0x48, 0x0f, 0xc8],             // bswap rax
        &[0x48, 0x01, 0xd0],             // add rax, rdx
        &[0x48, 0x0f, 0xc1, 0xc8],       // xadd rax, rcx
        &[0x48, 0x0f, 0xb1, 0xd0],       // cmpxchg rax, rdx
        &[0x9c, 0x5a, 0x48, 0x31, 0xd0], // pushfq; pop rdx; xor rax, rdx
        &[0xc3],                         // ret
    ]
    .concat();
    assert_parity(&code, 1..=32, None);

    // Explicit count==0 shift flag preservation check (`stc; xor cl, cl; shl eax, cl; setc al`).
    let shift_zero = [
        0xf9, // stc
        0x30, 0xc9, // xor cl, cl
        0xd3, 0xe0, // shl eax, cl (must preserve CF=1!)
        0x0f, 0x92, 0xc0, // setc al
        0x0f, 0xb6, 0xc0, // movzx eax, al
        0xc3,
    ];
    assert_parity(&shift_zero, 1..=8, None);

    // Divide-by-zero `#DE` fault parity (`xor ecx, ecx; xor edx, edx; div ecx`).
    let div_zero = [0x31, 0xc9, 0x31, 0xd2, 0xf7, 0xf1, 0xc3];
    assert_parity(&div_zero, 1..=4, None);

    // Signed negative bit offset on memory `bt [rsp-8], rcx` + `bts` + `rep stosb`.
    let mem_bt_stos: Vec<u8> = [
        &[0x48, 0x83, 0xec, 0x38][..],               // sub rsp, 0x38
        &[0x48, 0x8d, 0x3c, 0x24],                   // lea rdi, [rsp]
        &[0xb0, 0xa5],                               // mov al, 0xa5
        &[0xb9, 0x20, 0x00, 0x00, 0x00],             // mov ecx, 32
        &[0xf3, 0xaa],                               // rep stosb
        &[0x48, 0xc7, 0xc1, 0xfb, 0xff, 0xff, 0xff], // mov rcx, -5
        &[0x48, 0x0f, 0xab, 0x4c, 0x24, 0x10],       // bts [rsp+0x10], rcx (mutates [rsp+8] bit 59)
        &[0x48, 0x8b, 0x44, 0x24, 0x08],             // mov rax, [rsp+8]
        &[0x0f, 0x92, 0xc2],                         // setc dl
        &[0x0f, 0xb6, 0xd2],                         // movzx edx, dl
        &[0x48, 0x01, 0xd0],                         // add rax, rdx
        &[0x48, 0x83, 0xc4, 0x38, 0xc3],             // add rsp, 0x38; ret
    ]
    .concat();
    assert_parity(&mem_bt_stos, 1..=8, None);
}

#[test]
fn sse_float_nan_rounding_and_packed_int_match_unicorn() {
    // Exercises movss/movsd lane rules, minss/maxss (NaN & +/-0.0), ucomiss, cmpss, cvt*2si,
    // packed float + packed int (pshufd, paddd, pmulld, pslld, pcmpeqd, pminsd, pmovmskb, ptest).
    let code: Vec<u8> = [
        &[0xf3, 0x0f, 0x58, 0xc1][..],   // addss xmm0, xmm1
        &[0xf3, 0x0f, 0x5d, 0xc2],       // minss xmm0, xmm2
        &[0xf3, 0x0f, 0x5f, 0xc3],       // maxss xmm0, xmm3
        &[0xf3, 0x0f, 0x59, 0xc1],       // mulss xmm0, xmm1
        &[0x0f, 0x2e, 0xc2],             // ucomiss xmm0, xmm2
        &[0x9c, 0x58],                   // pushfq; pop rax
        &[0xf3, 0x0f, 0x2c, 0xd0],       // cvttss2si edx, xmm0
        &[0xf3, 0x48, 0x2a, 0xc9],       // cvtsi2ss xmm1, rcx
        &[0xf3, 0x0f, 0x5a, 0xd0],       // cvtss2sd xmm2, xmm0
        &[0xf2, 0x0f, 0x58, 0xd2],       // addsd xmm2, xmm2
        &[0x66, 0x0f, 0x70, 0xc0, 0x1b], // pshufd xmm0, xmm0, 0x1b
        &[0x66, 0x0f, 0xfe, 0xc1],       // paddd xmm0, xmm1
        &[0x66, 0x0f, 0x38, 0x40, 0xc2], // pmulld xmm0, xmm2
        &[0x66, 0x0f, 0x72, 0xf0, 0x03], // pslld xmm0, 3
        &[0x66, 0x0f, 0x76, 0xc1],       // pcmpeqd xmm0, xmm1
        &[0x66, 0x0f, 0xd7, 0xc8],       // pmovmskb ecx, xmm0
        &[0x66, 0x0f, 0x38, 0x17, 0xc1], // ptest xmm0, xmm1
        &[0x0f, 0x94, 0xc0],             // sete al (check ptest ZF)
        &[0x48, 0x01, 0xd0],             // add rax, rdx
        &[0x48, 0x01, 0xc8],             // add rax, rcx
        &[0xf2, 0x0f, 0x10, 0xc2],       // movsd xmm0, xmm2 (preserves hi64!)
        &[0xc3],                         // ret
    ]
    .concat();
    assert_parity(&code, 1..=32, None);

    // Explicit NaN & -0.0 / +0.0 minss/maxss + cvtss2si NaN overflow (`0x8000_0000`).
    let nan_ov = Overrides {
        args: vec![
            (0, f32::NAN.to_bits() as u64),
            (1, (-0.0f32).to_bits() as u64),
            (2, 0.0f32.to_bits() as u64),
        ],
        ..Overrides::default()
    };
    let nan_code: Vec<u8> = [
        &[0x66, 0x0f, 0x6e, 0xc1][..],   // movd xmm0, ecx (NaN)
        &[0x66, 0x0f, 0x6e, 0xca],       // movd xmm1, edx (-0.0)
        &[0x66, 0x41, 0x0f, 0x6e, 0xd0], // movd xmm2, r8d (+0.0)
        &[0xf3, 0x0f, 0x5d, 0xca],       // minss xmm1, xmm2 (-0.0 vs +0.0 -> +0.0)
        &[0xf3, 0x0f, 0x5f, 0xc1],       // maxss xmm0, xmm1 (NaN vs +0.0 -> +0.0)
        &[0x66, 0x0f, 0x6e, 0xd9],       // movd xmm3, ecx (NaN)
        &[0xf3, 0x0f, 0x2d, 0xc3],       // cvtss2si eax, xmm3 -> 0x8000_0000
        &[0xc3],
    ]
    .concat();
    assert_parity(&nan_code, 1..=4, Some(&nan_ov));

    // Unaligned `movaps xmm0, [rsp+1]` matches Unicorn 2.1.5's unaligned SSE load behavior.
    let unaligned = [0x0f, 0x28, 0x44, 0x24, 0x01, 0xc3];
    assert_parity(&unaligned, 1..=4, None);

    // NaN-vs-NaN precedence (QNaN payload ordering, SNaN vs QNaN, sign tie-break, cvtss2sd/cvtsd2ss).
    let nan_pairs = [
        (0xffff_ff9cu64, 0xffff_fffbu64), // two QNaNs: larger payload wins (src)
        (0xffff_ffffu64, 0x7fc0_0000u64), // two QNaNs: larger payload wins (dst)
        (0xffc0_0001u64, 0x7fc0_0001u64), // equal payload: positive sign wins
        (0x7f80_0005u64, 0x7fc0_0001u64), // SNaN vs QNaN: QNaN wins
    ];
    let nan_binop_code: Vec<u8> = [
        &[0x66, 0x0f, 0x6e, 0xc1][..], // movd xmm0, ecx
        &[0x66, 0x0f, 0x6e, 0xca],     // movd xmm1, edx
        &[0xf3, 0x0f, 0x59, 0xc1],     // mulss xmm0, xmm1
        &[0xf3, 0x0f, 0x58, 0xc1],     // addss xmm0, xmm1
        &[0xf3, 0x0f, 0x5a, 0xd0],     // cvtss2sd xmm2, xmm0
        &[0xf2, 0x0f, 0x5a, 0xc2],     // cvtsd2ss xmm0, xmm2
        &[0x66, 0x0f, 0x7e, 0xc0],     // movd eax, xmm0
        &[0xc3],
    ]
    .concat();
    for (a, b) in nan_pairs {
        let ov = Overrides {
            args: vec![(0, a), (1, b)],
            ..Overrides::default()
        };
        assert_parity(&nan_binop_code, 1..=2, Some(&ov));
    }
}

#[test]
fn page_end_external_call_consumes_exact_single_lazy_page() {
    use super::super::seeded_values::ARENA;
    // Calls an external target at offset 0xfff (last byte of a lazy page) and then reads a second
    // lazy page while `lazy_limit = 2`. QEMU must not speculatively map the follow-on page past
    // the external call target, keeping FastVM and Unicorn lazy-page accounting identical.
    let target_end = ARENA + 0x10_0fff;
    let probe_page = ARENA + 0x20_0000;
    let code: Vec<u8> = [
        &[0x31, 0xc9, 0x31, 0xd2, 0x45, 0x31, 0xc0, 0x45, 0x31, 0xc9][..], // zero rcx,rdx,r8,r9
        &[0x48, 0xb8],
        &target_end.to_le_bytes(),
        &[0xff, 0xd0], // call rax (touches page 1 at 0x10_0000 only)
        &[0x48, 0xb8],
        &probe_page.to_le_bytes(),
        &[0x48, 0x8b, 0x00], // mov rax, [rax] (touches page 2 at 0x20_0000 -> must succeed!)
        &[0xc3],
    ]
    .concat();
    let orig = image_with(&code);
    let linked = empty_linked();
    let mut emu = Emulator::new(orig, &linked).expect("create emulator");
    emu.set_lazy_limit_test(2);
    let sigs = Arc::new(HashMap::new());
    for seed in 1..=8 {
        let spec = RunSpec {
            entry: ADDR,
            low: ADDR,
            high: ADDR + code.len() as u64,
            extra: &[],
            seed,
            own: None,
            signatures: &sigs,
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
            overrides: None,
            call_sites: None,
            indirect_hints: &[],
            indirect_stack_slots: 0,
            need_coverage: false,
        };
        let (fast, uc) = emu.run_both_backends(&spec);
        let fast = fast.expect("FastVM native");
        assert_eq!(
            fast.status,
            Status::Ok,
            "seed {seed} fast={fast:?} uc={uc:?}"
        );
        assert_eq!(fast.status, uc.status);
        assert_eq!(fast.rax, uc.rax);
        assert_eq!(fast.calls, uc.calls);
    }
}

#[test]
fn stand_in_write_overlay_preserves_write_map_and_guest_visibility() {
    use super::super::seeded_values::ARENA;
    // Guest writes 0x1111_2222 to [ARENA+0x4000], calls external stub with rcx=ARENA+0x4000
    // (out_first_qword = 0xfeed_face_cafe_babe), reads back [ARENA+0x4000] into rax.
    // `WriteMap` must still hold 0x1111_2222 while `rax` must observe 0xfeed_face_cafe_babe!
    let target = ARENA + 0x4000;
    let code: Vec<u8> = [
        &[0x48, 0xb9][..],
        &target.to_le_bytes(),
        &[0x48, 0x89, 0xcb],                   // mov rbx, rcx
        &[0xc7, 0x03, 0x22, 0x22, 0x11, 0x11], // mov dword [rbx], 0x11112222
        &[0xe8, 0x00, 0x10, 0x00, 0x00],       // call +0x1000
        &[0x48, 0x8b, 0x03],                   // mov rax, [rbx]
        &[0xc3],
    ]
    .concat();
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
    assert_parity(&code, 1..=8, Some(&ov));
}

/// Calls the same callee twice and returns the sum of both answers:
/// `sub rsp, 0x28; call T; mov [rsp+0x20], eax; call T; add eax, [rsp+0x20]; add rsp, 0x28; ret`.
fn two_calls_to_one_callee() -> Vec<u8> {
    [
        &[0x48, 0x83, 0xec, 0x28][..],
        &[0xe8, 0xf7, 0x1f, 0x00, 0x00], // call +0x2000 from the function's start
        &[0x89, 0x44, 0x24, 0x20],
        &[0xe8, 0xee, 0x1f, 0x00, 0x00], // call the same target
        &[0x03, 0x44, 0x24, 0x20],
        &[0x48, 0x83, 0xc4, 0x28],
        &[0xc3],
    ]
    .concat()
}

#[test]
fn callee_override_answers_every_call_to_that_callee() {
    let code = two_calls_to_one_callee();
    let every_call = Overrides {
        callees: vec![(
            ADDR + 0x2000,
            CallOverride {
                rax: Some(5),
                ..Default::default()
            },
        )],
        ..Default::default()
    };
    // The answer forced for call number 1 takes precedence over the one for its callee.
    let second_call_differs = Overrides {
        calls: vec![(
            1,
            CallOverride {
                rax: Some(7),
                ..Default::default()
            },
        )],
        ..every_call.clone()
    };
    // An override for another callee leaves these calls alone.
    let another_callee = Overrides {
        callees: vec![(
            ADDR + 0x3000,
            CallOverride {
                rax: Some(5),
                ..Default::default()
            },
        )],
        ..Default::default()
    };
    for (overrides, wanted) in [(&every_call, 10u64), (&second_call_differs, 12u64)] {
        assert_parity(&code, 1..=8, Some(overrides));
        let mut emu = Emulator::new(image_with(&code), &empty_linked()).expect("create emulator");
        let sigs = Arc::new(HashMap::new());
        for seed in 1..=8 {
            let run = emu.run(&RunSpec {
                entry: ADDR,
                low: ADDR,
                high: ADDR + code.len() as u64,
                extra: &[],
                seed,
                own: None,
                signatures: &sigs,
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
                overrides: Some(overrides),
                call_sites: None,
                indirect_hints: &[],
                indirect_stack_slots: 0,
                need_coverage: false,
            });
            assert_eq!(run.status, Status::Ok, "seed {seed}: {}", run.fault);
            assert_eq!(run.calls.len(), 2, "seed {seed}");
            assert_eq!(run.rax, wanted, "seed {seed}");
        }
    }
    assert_parity(&code, 1..=8, Some(&another_callee));
}

#[test]
fn page_straddling_write_prot_records_full_store_bytes_like_unicorn() {
    use crate::engines::binary::recomp_link::SCRATCH;
    // 4-byte store straddling a page boundary inside read-only SCRATCH (`SCRATCH + 0x0fff`).
    let target = SCRATCH + 0x0fff;
    let code: Vec<u8> = [
        &[0x48, 0xb8][..],
        &target.to_le_bytes(),
        &[0xc7, 0x00, 0x78, 0x56, 0x34, 0x12], // mov dword [rax], 0x12345678
        &[0xc3],
    ]
    .concat();
    assert_parity(&code, 1..=4, None);

    // Faulting `lock xadd [SCRATCH], eax` must leave `eax` untouched on `WRITE_PROT`.
    let xadd_fault: Vec<u8> = [
        &[0x48, 0xb9][..],
        &SCRATCH.to_le_bytes(),
        &[0xb8, 0xff, 0xff, 0xff, 0xff], // mov eax, -1
        &[0xf0, 0x0f, 0xc1, 0x01],       // lock xadd dword [rcx], eax -> WRITE_PROT
        &[0xc3],
    ]
    .concat();
    assert_parity(&xadd_fault, 1..=2, None);
}

#[test]
fn hundred_concurrent_fast_vm_emulations_stay_lightweight_and_exact() {
    use crate::runtime::slot_scheduler::{MAX_EMU_SLOTS, Scheduler, emulation_thread_count};

    const {
        assert!(MAX_EMU_SLOTS >= 100);
    }
    // 10-iteration loop touching stack + arithmetic + return.
    let loop_code: Vec<u8> = [
        &[0x31, 0xc0][..],               // xor eax, eax
        &[0xba, 0x0a, 0x00, 0x00, 0x00], // mov edx, 10
        &[0x01, 0xc8],                   // add eax, ecx
        &[0x83, 0xc1, 0x03],             // add ecx, 3
        &[0xff, 0xca],                   // dec edx
        &[0x75, 0xf7],                   // jnz -9
        &[0xc3],                         // ret
    ]
    .concat();
    let orig = image_with(&loop_code);
    let linked = empty_linked();
    let sigs = Arc::new(HashMap::new());

    // Reference answer for seed 42.
    let expected = Emulator::with_cached(Arc::clone(&orig), &linked, |emu| {
        emu.run(&RunSpec {
            entry: ADDR,
            low: ADDR,
            high: ADDR + loop_code.len() as u64,
            extra: &[],
            seed: 42,
            own: None,
            signatures: &sigs,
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
            overrides: None,
            call_sites: None,
            indirect_hints: &[],
            indirect_stack_slots: 0,
            need_coverage: false,
        })
        .rax
    })
    .expect("reference run");

    let sched = Arc::new(Scheduler::new_without_memory_gate(
        6,
        MAX_EMU_SLOTS,
        emulation_thread_count(),
    ));
    let barrier = Arc::new(Barrier::new(100));
    let active = Arc::new(AtomicUsize::new(0));
    let peak = Arc::new(AtomicUsize::new(0));

    std::thread::scope(|scope| {
        for slot in 0..100u64 {
            let sched = Arc::clone(&sched);
            let barrier = Arc::clone(&barrier);
            let active = Arc::clone(&active);
            let peak = Arc::clone(&peak);
            let orig = Arc::clone(&orig);
            let linked = &linked;
            let sigs = Arc::clone(&sigs);
            let code_len = loop_code.len() as u64;
            scope.spawn(move || {
                let _permit = sched
                    .acquire_emu("main", ADDR + slot, 200)
                    .expect("acquire 1 of 100 emu slots");
                let now = active.fetch_add(1, Ordering::SeqCst) + 1;
                peak.fetch_max(now, Ordering::SeqCst);
                // All 100 emulations MUST hold slots concurrently at the same instant.
                barrier.wait();
                let seed42 = sched.run_on_emulation_threads(|| {
                    Emulator::with_cached(orig, linked, |emu| {
                        let mut s42 = 0u64;
                        for seed in 1..=200u64 {
                            let r = emu.run(&RunSpec {
                                entry: ADDR,
                                low: ADDR,
                                high: ADDR + code_len,
                                extra: &[],
                                seed,
                                own: None,
                                signatures: &sigs,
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
                                overrides: None,
                                call_sites: None,
                                indirect_hints: &[],
                                indirect_stack_slots: 0,
                                need_coverage: false,
                            });
                            assert_eq!(r.status, Status::Ok);
                            if seed == 42 {
                                s42 = r.rax;
                            }
                        }
                        s42
                    })
                    .expect("cached fast vm")
                });
                assert_eq!(seed42, expected);
                active.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });

    assert_eq!(peak.load(Ordering::SeqCst), 100);
    assert_eq!(sched.snapshot(None).0.emu_used, 0);
}

#[test]
fn gs_segment_teb_tls_matches_unicorn_bit_for_bit() {
    // Win64 TLS epoch lookup (`gs:[0x58] -> [tls_array] -> [slot + 4]`), TEB self-ptr `gs:[0x30]`,
    // and `gs lea` (which x86-64 hardware executes without adding GS_BASE).
    let code: Vec<u8> = [
        &[0x65, 0x48, 0x8b, 0x04, 0x25, 0x58, 0x00, 0x00, 0x00][..], // mov rax, gs:[0x58]
        &[0x48, 0x8b, 0x10],                                         // mov rdx, [rax]
        &[0x8b, 0x42, 0x04],                                         // mov eax, [rdx + 4]
        &[0x65, 0x48, 0x03, 0x04, 0x25, 0x30, 0x00, 0x00, 0x00],     // add rax, gs:[0x30]
        &[0x65, 0x48, 0x8d, 0x51, 0x10],                             // gs lea rdx, [rcx + 0x10]
        &[0x48, 0x01, 0xd0],                                         // add rax, rdx
        &[0xc3],                                                     // ret
    ]
    .concat();
    assert_parity(&code, 1..=16, None);
}
