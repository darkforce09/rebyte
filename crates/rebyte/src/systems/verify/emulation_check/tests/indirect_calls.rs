use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use super::super::*;
use super::{ADDRESS, NAME, image_with, object_with};
use crate::engines::binary::call_sites::CallSites;
use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::recomp_link::LinkedRecomp;
use crate::engines::binary::signature::{Signature, Slot, SlotKind};

fn push_cv_rec(buf: &mut Vec<u8>, leaf: u16, body: &[u8]) {
    let len = (2 + body.len()) as u16;
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(&leaf.to_le_bytes());
    buf.extend_from_slice(body);
}

/// Builds a synthetic COFF with `.text`, `.debug$T`, and `.debug$S` containing one
/// `S_CALLSITEINFO` at `call_off` whose Win64 parameters are `param_tids`.
fn object_with_callsite(code: &[u8], call_off: u32, param_tids: &[u32]) -> ObjectFile {
    use crate::engines::binary::object_file::{CODE, Reloc, Section, Symbol};

    const CV_C13: u32 = 4;
    const DEBUG_S_SYMBOLS: u32 = 0xf1;
    const S_CALLSITEINFO: u16 = 0x1139;
    const LF_PROCEDURE: u16 = 0x1008;
    const LF_ARGLIST: u16 = 0x1201;
    const IMAGE_REL_AMD64_SECREL: u16 = 11;

    let mut t = Vec::new();
    t.extend_from_slice(&CV_C13.to_le_bytes());
    // 0x1000: LF_ARGLIST
    let mut al = Vec::new();
    al.extend_from_slice(&(param_tids.len() as u32).to_le_bytes());
    for &tid in param_tids {
        al.extend_from_slice(&tid.to_le_bytes());
    }
    push_cv_rec(&mut t, LF_ARGLIST, &al);
    // 0x1001: LF_PROCEDURE void(param_tids...)
    let mut pr = Vec::new();
    pr.extend_from_slice(&0x03u32.to_le_bytes()); // void
    pr.push(0); // cc
    pr.push(0); // func_attr
    pr.extend_from_slice(&(param_tids.len() as u16).to_le_bytes());
    pr.extend_from_slice(&0x1000u32.to_le_bytes());
    push_cv_rec(&mut t, LF_PROCEDURE, &pr);

    // .debug$S with one S_CALLSITEINFO record pointing at symbol 0 + call_off.
    let mut sym_sub = Vec::new();
    let mut body = Vec::new();
    body.extend_from_slice(&call_off.to_le_bytes());
    body.extend_from_slice(&0u16.to_le_bytes());
    body.extend_from_slice(&0u16.to_le_bytes());
    body.extend_from_slice(&0x1001u32.to_le_bytes());
    push_cv_rec(&mut sym_sub, S_CALLSITEINFO, &body);

    let mut s = Vec::new();
    s.extend_from_slice(&CV_C13.to_le_bytes());
    s.extend_from_slice(&DEBUG_S_SYMBOLS.to_le_bytes());
    s.extend_from_slice(&(sym_sub.len() as u32).to_le_bytes());
    s.extend_from_slice(&sym_sub);
    while !s.len().is_multiple_of(4) {
        s.push(0);
    }

    ObjectFile::new(
        vec![
            Section {
                name: ".text".to_string(),
                data: code.to_vec(),
                flags: CODE,
                relocs: Vec::new(),
            },
            Section {
                name: ".debug$T".to_string(),
                data: t,
                flags: 0,
                relocs: Vec::new(),
            },
            Section {
                name: ".debug$S".to_string(),
                data: s,
                flags: 0,
                relocs: vec![Reloc {
                    offset: 4 + 8 + 4, // header(4) + sub_hdr(8) + rec_hdr(4) -> `off`
                    symbol: 0,
                    kind: IMAGE_REL_AMD64_SECREL,
                }],
            },
        ],
        vec![Some(Symbol {
            name: NAME.to_string(),
            value: 0,
            section: 1,
            kind: 0x20,
            storage: 2,
        })],
    )
}

/// Emits x64 code that sets up 6 indirect call arguments:
///   rcx = unchanged (this), xmm1 = f32_bits, r8 = r8_raw (low byte = bool),
///   r9d = arg4, [rsp+0x20] = stack5, [rsp+0x28] = stack6_f64,
/// then calls `target` indirectly via `call rax` and returns.
/// Returns `(code, call_offset)`.
fn emit_six_arg_indirect_call(
    target: u64,
    f32_bits: u32,
    r8_raw: u64,
    arg4: u32,
    stack5: u32,
    stack6: u64,
) -> (Vec<u8>, u32) {
    let mut c = Vec::new();
    // sub rsp, 0x38
    c.extend_from_slice(&[0x48, 0x83, 0xec, 0x38]);
    // mov eax, f32_bits; movd xmm1, eax
    c.push(0xb8);
    c.extend_from_slice(&f32_bits.to_le_bytes());
    c.extend_from_slice(&[0x66, 0x0f, 0x6e, 0xc8]);
    // mov r8, r8_raw
    c.extend_from_slice(&[0x49, 0xb8]);
    c.extend_from_slice(&r8_raw.to_le_bytes());
    // mov r9d, arg4
    c.extend_from_slice(&[0x41, 0xb9]);
    c.extend_from_slice(&arg4.to_le_bytes());
    // mov dword ptr [rsp + 0x20], stack5
    c.extend_from_slice(&[0xc7, 0x44, 0x24, 0x20]);
    c.extend_from_slice(&stack5.to_le_bytes());
    // mov rax, stack6; mov qword ptr [rsp + 0x28], rax
    c.extend_from_slice(&[0x48, 0xb8]);
    c.extend_from_slice(&stack6.to_le_bytes());
    c.extend_from_slice(&[0x48, 0x89, 0x44, 0x24, 0x28]);
    // mov rax, target
    c.extend_from_slice(&[0x48, 0xb8]);
    c.extend_from_slice(&target.to_le_bytes());
    let call_off = c.len() as u32;
    // call rax
    c.extend_from_slice(&[0xff, 0xd0]);
    // add rsp, 0x38; ret
    c.extend_from_slice(&[0x48, 0x83, 0xc4, 0x38, 0xc3]);
    (c, call_off)
}

#[test]
fn indirect_call_checks_float_bool_and_stack_args_and_formats_divergence() {
    let target_fn = ADDRESS + 0x400;
    // Signature: void(void*, float, bool, int, int, double)
    let tids = [0x0603u32, 0x40, 0x30, 0x74, 0x74, 0x41];
    let f1 = 1.0f32.to_bits();
    let f2 = 2.0f32.to_bits();
    let d1 = 3.5f64.to_bits();
    let (orig_code, _) = emit_six_arg_indirect_call(target_fn, f1, 0xdead_0001, 10, 20, d1);
    let orig = image_with(&orig_code);
    let symbols = HashMap::new();
    let undec = HashMap::from([(
        NAME.to_string(),
        "public: void __cdecl Foo::f(void)".to_string(),
    )]);
    let options = Options {
        runs: 200,
        min_runs: 200,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };
    let run_check = |coff: &ObjectFile| {
        check(
            coff,
            &orig,
            &Target {
                address: ADDRESS,
                size: orig_code.len(),
                decorated: "",
                symbols: &symbols,
                undecorated: &undec,
                export: Path::new(""),
                cache: None,
                options: &options,
                progress: None,
            },
        )
        .expect("check")
    };

    // 1. All 6 args agree even when upper garbage bits of the `bool` (r8) differ.
    let (same_code, call_off) = emit_six_arg_indirect_call(target_fn, f1, 0xbeef_0001, 10, 20, d1);
    let rep_ok = run_check(&object_with_callsite(&same_code, call_off, &tids));
    assert_eq!(rep_ok.verdict, "equivalent", "{rep_ok:?}");

    // 2. Float arg 2 (xmm1) differs: 2.0f vs 1.0f.
    let (bad_f, call_off) = emit_six_arg_indirect_call(target_fn, f2, 0xdead_0001, 10, 20, d1);
    let rep_f = run_check(&object_with_callsite(&bad_f, call_off, &tids));
    assert_eq!(rep_f.verdict, "differs", "{rep_f:?}");
    assert!(
        rep_f
            .detail
            .iter()
            .any(|l| l.contains("(indirect)") && l.contains("xmm1")),
        "{:?}",
        rep_f.detail
    );
    let div_f = rep_f.divergence.as_ref().expect("div_f");
    assert!(
        div_f.first_difference.contains("arg 2 (xmm1)"),
        "{:?}",
        div_f.first_difference
    );
    assert!(
        div_f.orig_calls.iter().any(|l| l.contains("1f")),
        "game_calls should format indirect float arg: {:?}",
        div_f.orig_calls
    );
    assert!(
        div_f.recomp_calls.iter().any(|l| l.contains("2f")),
        "our_calls should format indirect float arg: {:?}",
        div_f.recomp_calls
    );

    // 3. Bool arg 3 (r8b) differs: 0 vs 1.
    let (bad_b, call_off) = emit_six_arg_indirect_call(target_fn, f1, 0xdead_0000, 10, 20, d1);
    let rep_b = run_check(&object_with_callsite(&bad_b, call_off, &tids));
    assert_eq!(rep_b.verdict, "differs", "{rep_b:?}");
    let div_b = rep_b.divergence.as_ref().expect("div_b");
    assert!(
        div_b.first_difference.contains("arg 3 (r8)"),
        "{:?}",
        div_b.first_difference
    );

    // 4. Stack arg 5 (stack+0x28) differs: 21 vs 20.
    let (bad_s, call_off) = emit_six_arg_indirect_call(target_fn, f1, 0xdead_0001, 10, 21, d1);
    let rep_s = run_check(&object_with_callsite(&bad_s, call_off, &tids));
    assert_eq!(rep_s.verdict, "differs", "{rep_s:?}");
    let div_s = rep_s.divergence.as_ref().expect("div_s");
    assert!(
        div_s.first_difference.contains("arg 5 (stack+0x28)"),
        "{:?}",
        div_s.first_difference
    );
}

#[test]
fn indirect_zero_arg_call_ignores_dead_rcx_when_site_known() {
    let target_fn = ADDRESS + 0x400;
    let build_code = |rcx_val: u32| -> (Vec<u8>, u32) {
        let mut c = Vec::new();
        // mov ecx, rcx_val
        c.push(0xb9);
        c.extend_from_slice(&rcx_val.to_le_bytes());
        // mov rax, target_fn
        c.extend_from_slice(&[0x48, 0xb8]);
        c.extend_from_slice(&target_fn.to_le_bytes());
        let call_off = c.len() as u32;
        // call rax; ret
        c.extend_from_slice(&[0xff, 0xd0, 0xc3]);
        (c, call_off)
    };
    let (orig_code, _) = build_code(0x1111);
    let (recomp_code, call_off) = build_code(0x2222);
    let orig = image_with(&orig_code);
    let symbols = HashMap::new();
    let undec = HashMap::from([(NAME.to_string(), "void __cdecl f(void)".to_string())]);
    let options = Options {
        runs: 200,
        min_runs: 200,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };

    // With S_CALLSITEINFO saying 0 arguments (`site_known = true`), dead rcx is ignored.
    let coff_known = object_with_callsite(&recomp_code, call_off, &[]);
    let rep_known = check(
        &coff_known,
        &orig,
        &Target {
            address: ADDRESS,
            size: orig_code.len(),
            decorated: "",
            symbols: &symbols,
            undecorated: &undec,
            export: Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check known");
    assert_eq!(rep_known.verdict, "equivalent", "{rep_known:?}");

    // Without S_CALLSITEINFO (`site_known = false`), legacy loose[0] compares rcx and differs.
    let coff_unknown = object_with(&recomp_code);
    let rep_unknown = check(
        &coff_unknown,
        &orig,
        &Target {
            address: ADDRESS,
            size: orig_code.len(),
            decorated: "",
            symbols: &symbols,
            undecorated: &undec,
            export: Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check unknown");
    assert_eq!(rep_unknown.verdict, "differs", "{rep_unknown:?}");
}

#[test]
fn indirect_tail_call_checks_second_arg_via_by_tail_addr() {
    let target_fn = ADDRESS + 0x400;
    let build_tail = |edx_val: u32| -> (Vec<u8>, u32) {
        let mut c = Vec::new();
        // mov edx, edx_val
        c.push(0xba);
        c.extend_from_slice(&edx_val.to_le_bytes());
        // mov rax, target_fn
        c.extend_from_slice(&[0x48, 0xb8]);
        c.extend_from_slice(&target_fn.to_le_bytes());
        let jmp_off = c.len() as u32;
        // jmp rax
        c.extend_from_slice(&[0xff, 0xe0]);
        (c, jmp_off)
    };
    let (orig_code, _) = build_tail(7);
    let (same_code, same_off) = build_tail(7);
    let (diff_code, diff_off) = build_tail(8);
    let orig = image_with(&orig_code);
    let symbols = HashMap::new();
    let undec = HashMap::from([(
        NAME.to_string(),
        "public: void __cdecl Foo::tail(void)".to_string(),
    )]);
    let options = Options {
        runs: 200,
        min_runs: 200,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };
    let tids = [0x0603u32, 0x74]; // (void*, int)

    let rep_ok = check(
        &object_with_callsite(&same_code, same_off, &tids),
        &orig,
        &Target {
            address: ADDRESS,
            size: orig_code.len(),
            decorated: "",
            symbols: &symbols,
            undecorated: &undec,
            export: Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check ok");
    assert_eq!(rep_ok.verdict, "equivalent", "{rep_ok:?}");

    let rep_bad = check(
        &object_with_callsite(&diff_code, diff_off, &tids),
        &orig,
        &Target {
            address: ADDRESS,
            size: orig_code.len(),
            decorated: "",
            symbols: &symbols,
            undecorated: &undec,
            export: Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check bad");
    assert_eq!(rep_bad.verdict, "differs", "{rep_bad:?}");
    let div = rep_bad.divergence.as_ref().expect("div");
    assert!(
        div.first_difference.contains("arg 2 (rdx)"),
        "{:?}",
        div.first_difference
    );
}

#[test]
fn fingerprint_incorporates_call_site_signatures() {
    let linked = LinkedRecomp {
        entry: 0x1_5000_0000,
        blobs: vec![(0x1_5000_0000, vec![0xff, 0xd0, 0xc3])],
        code: vec![(0x1_5000_0000, 0x1_5000_0003)],
        section_bases: HashMap::from([(0, 0x1_5000_0000)]),
        notes: Vec::new(),
    };
    let empty = CallSites::default();
    let mut one = CallSites::default();
    one.by_return_addr.insert(
        0x1_5000_0002,
        Signature {
            result: Slot {
                kind: SlotKind::None,
                bits: 0,
            },
            slots: vec![Slot {
                kind: SlotKind::Int,
                bits: 32,
            }],
            stack_write_caps: vec![24],
            by_value: vec![false],
            text: "void __cdecl indirect(int)".to_string(),
        },
    );
    let mut two = one.clone();
    two.by_return_addr
        .get_mut(&0x1_5000_0002)
        .unwrap()
        .slots
        .push(Slot {
            kind: SlotKind::Float,
            bits: 32,
        });

    let empty_sigs = HashMap::new();
    let fp0 = fingerprint(
        &linked,
        &empty,
        None,
        &empty_sigs,
        ADDRESS,
        3,
        250,
        250,
        1.0,
    );
    let fp1 = fingerprint(&linked, &one, None, &empty_sigs, ADDRESS, 3, 250, 250, 1.0);
    let fp2 = fingerprint(&linked, &two, None, &empty_sigs, ADDRESS, 3, 250, 250, 1.0);
    assert_ne!(fp0, fp1);
    assert_ne!(fp1, fp2);
    assert_ne!(fp0, fp2);

    // Own signature and direct callee signatures must also change the verdict fingerprint.
    let own_a = Signature::parse("int __cdecl f(int)").expect("own_a");
    let own_b = Signature::parse("float __cdecl f(int)").expect("own_b");
    let fp_own_a = fingerprint(
        &linked,
        &empty,
        Some(&own_a),
        &empty_sigs,
        ADDRESS,
        3,
        250,
        250,
        1.0,
    );
    let fp_own_b = fingerprint(
        &linked,
        &empty,
        Some(&own_b),
        &empty_sigs,
        ADDRESS,
        3,
        250,
        250,
        1.0,
    );
    assert_ne!(fp0, fp_own_a);
    assert_ne!(fp_own_a, fp_own_b);

    let callee_sigs = HashMap::from([(ADDRESS + 0x100, own_a.clone())]);
    let fp_callee = fingerprint(
        &linked,
        &empty,
        Some(&own_a),
        &callee_sigs,
        ADDRESS,
        3,
        250,
        250,
        1.0,
    );
    assert_ne!(fp_own_a, fp_callee);
}

#[test]
fn indirect_call_landing_in_scratch_is_stubbed_without_reentry() {
    // Regression test for `simul::sky::ColourSkyNode` (`0x1418e7280`, seed 4624):
    // when an indirect call target happens to equal `SCRATCH` (`0x1_5000_0000`, where
    // `recomp` is loaded), `recomp` must stub the call identically to `orig` instead of
    // recursively re-entering itself.
    let scratch = crate::engines::binary::recomp_link::SCRATCH;
    let build = || -> (Vec<u8>, u32) {
        let mut c = Vec::new();
        // mov rax, SCRATCH
        c.extend_from_slice(&[0x48, 0xb8]);
        c.extend_from_slice(&scratch.to_le_bytes());
        let call_off = c.len() as u32;
        // call rax; ret
        c.extend_from_slice(&[0xff, 0xd0, 0xc3]);
        (c, call_off)
    };
    let (orig_code, _) = build();
    let (recomp_code, call_off) = build();
    let orig = image_with(&orig_code);
    let coff = object_with_callsite(&recomp_code, call_off, &[0x0603u32]); // void(void*)
    let symbols = HashMap::new();
    let undec = HashMap::from([(
        NAME.to_string(),
        "public: int __cdecl Foo::f(void)".to_string(),
    )]);
    let options = Options {
        runs: 64,
        min_runs: 64,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };
    let report = check(
        &coff,
        &orig,
        &Target {
            address: ADDRESS,
            size: orig_code.len(),
            decorated: "",
            symbols: &symbols,
            undecorated: &undec,
            export: Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check");
    assert_eq!(report.verdict, "equivalent", "{report:?}");
    assert_eq!(report.runs, 64);
}

#[test]
fn indirect_one_arg_call_does_not_clobber_dead_rdx_pointer() {
    // Regression test for `GameValue` (`0x1408f3f80`, seed 1717):
    // A 1-arg indirect virtual call (`void*(void* self)` in `rcx` only) must NOT write
    // through dead scratch register `rdx` on either `recomp` or `orig`, even when one side
    // holds a live `ARENA` pointer in `rdx` and the other holds it in `rax`.
    let target_fn = ADDRESS + 0x400;
    // Signature: `int __cdecl f(void* a, int* b)` -> rcx = a, rdx = b (ARENA ptr).
    // Game: saves b in rbx, keeps b in rdx (ARENA ptr!), calls 1-arg `target_fn` via rax, returns [rbx].
    let mut orig_code = Vec::new();
    orig_code.extend_from_slice(&[0x53]); // push rbx
    orig_code.extend_from_slice(&[0x48, 0x89, 0xd3]); // mov rbx, rdx
    orig_code.extend_from_slice(&[0x48, 0xb8]); // mov rax, target_fn
    orig_code.extend_from_slice(&target_fn.to_le_bytes());
    orig_code.extend_from_slice(&[0xff, 0xd0]); // call rax (rdx still holds b!)
    orig_code.extend_from_slice(&[0x8b, 0x03]); // mov eax, [rbx]
    orig_code.extend_from_slice(&[0x5b, 0xc3]); // pop rbx; ret

    // Ours: saves b in rbx, puts a different ARENA pointer (`rcx` = a, or clears rdx) in rdx
    // before the same 1-arg `call rax` (mirroring both cl 19.43 using `rdx` for vtable and
    // `orig` having a stale `ARENA` pointer in `rdx`).
    let mut recomp_code = Vec::new();
    recomp_code.extend_from_slice(&[0x53]); // push rbx
    recomp_code.extend_from_slice(&[0x48, 0x89, 0xd3]); // mov rbx, rdx
    recomp_code.extend_from_slice(&[0x31, 0xd2]); // xor edx, edx (different rdx!)
    recomp_code.extend_from_slice(&[0x48, 0xb8]); // mov rax, target_fn
    recomp_code.extend_from_slice(&target_fn.to_le_bytes());
    let call_off = recomp_code.len() as u32;
    recomp_code.extend_from_slice(&[0xff, 0xd0]); // call rax
    recomp_code.extend_from_slice(&[0x8b, 0x03]); // mov eax, [rbx]
    recomp_code.extend_from_slice(&[0x5b, 0xc3]); // pop rbx; ret

    let orig = image_with(&orig_code);
    // S_CALLSITEINFO says 1 arg: void(void*) -> ONLY rcx, NOT rdx!
    let coff = object_with_callsite(&recomp_code, call_off, &[0x0603u32]);
    let symbols = HashMap::new();
    let undec = HashMap::from([(
        NAME.to_string(),
        "int __cdecl f(void * __ptr64,int * __ptr64)".to_string(),
    )]);
    let options = Options {
        runs: 200,
        min_runs: 200,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };
    let report = check(
        &coff,
        &orig,
        &Target {
            address: ADDRESS,
            size: orig_code.len(),
            decorated: "",
            symbols: &symbols,
            undecorated: &undec,
            export: Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check");
    assert_eq!(report.verdict, "equivalent", "{report:?}");

    // Mirror case: orig clears `rdx` while `recomp` leaves `b` in `rdx` (exact 0x1408f3f80 shape).
    let mut game_clear_rdx = Vec::new();
    game_clear_rdx.extend_from_slice(&[0x53, 0x48, 0x89, 0xd3, 0x31, 0xd2, 0x48, 0xb8]);
    game_clear_rdx.extend_from_slice(&target_fn.to_le_bytes());
    game_clear_rdx.extend_from_slice(&[0xff, 0xd0, 0x8b, 0x03, 0x5b, 0xc3]);

    let mut ours_keep_rdx = Vec::new();
    ours_keep_rdx.extend_from_slice(&[0x53, 0x48, 0x89, 0xd3, 0x48, 0xb8]);
    ours_keep_rdx.extend_from_slice(&target_fn.to_le_bytes());
    let call_off2 = ours_keep_rdx.len() as u32;
    ours_keep_rdx.extend_from_slice(&[0xff, 0xd0, 0x8b, 0x03, 0x5b, 0xc3]);

    let game2 = image_with(&game_clear_rdx);
    let coff2 = object_with_callsite(&ours_keep_rdx, call_off2, &[0x0603u32]);
    let report2 = check(
        &coff2,
        &game2,
        &Target {
            address: ADDRESS,
            size: game_clear_rdx.len(),
            decorated: "",
            symbols: &symbols,
            undecorated: &undec,
            export: Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check mirror");
    assert_eq!(report2.verdict, "equivalent", "{report2:?}");

    // 0-arg indirect callback still mutates `entry_arg0` symmetrically so reloading
    // state after a side-effecting 0-arg callback (e.g. `0x14038be00`) reaches both
    // branches and rejects candidates that fail to reload.
    let build_zero_arg = |reload: bool| -> (Vec<u8>, u32) {
        let mut c = Vec::new();
        c.extend_from_slice(&[0x53, 0x48, 0x89, 0xcb, 0x8b, 0x33]); // push rbx; mov rbx, rcx; mov esi, [rbx]
        c.extend_from_slice(&[0x31, 0xc9]); // xor ecx, ecx (clobber live rcx before 0-arg call)
        c.extend_from_slice(&[0x48, 0xb8]);
        c.extend_from_slice(&target_fn.to_le_bytes());
        let off = c.len() as u32;
        c.extend_from_slice(&[0xff, 0xd0]); // call rax (0 args)
        if reload {
            c.extend_from_slice(&[
                0x3b, 0x33, 0x74, 0x07, 0xb8, 0x01, 0x00, 0x00, 0x00, 0xeb, 0x02, 0x31, 0xc0,
            ]);
        } else {
            c.extend_from_slice(&[0x31, 0xc0]); // always returns 0 (bug: didn't reload [rbx])
        }
        c.extend_from_slice(&[0x5b, 0xc3]); // pop rbx; ret
        (c, off)
    };
    let (game_z, _) = build_zero_arg(true);
    let (ours_z_ok, off_ok) = build_zero_arg(true);
    let (ours_z_bug, off_bug) = build_zero_arg(false);
    let game_z_img = image_with(&game_z);
    let undec_z = HashMap::from([(NAME.to_string(), "int __cdecl f(int * __ptr64)".to_string())]);
    let rep_z_ok = check(
        &object_with_callsite(&ours_z_ok, off_ok, &[]),
        &game_z_img,
        &Target {
            address: ADDRESS,
            size: game_z.len(),
            decorated: "",
            symbols: &symbols,
            undecorated: &undec_z,
            export: Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check zero-arg ok");
    assert_eq!(rep_z_ok.verdict, "equivalent", "{rep_z_ok:?}");
    let rep_z_bug = check(
        &object_with_callsite(&ours_z_bug, off_bug, &[]),
        &game_z_img,
        &Target {
            address: ADDRESS,
            size: game_z.len(),
            decorated: "",
            symbols: &symbols,
            undecorated: &undec_z,
            export: Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check zero-arg bug");
    assert_eq!(rep_z_bug.verdict, "differs", "{rep_z_bug:?}");
}

#[test]
fn ltcg_leaf_callee_preserves_untouched_r9_across_call() {
    use crate::engines::binary::object_file::{CODE, Reloc, Section, Symbol};
    // Regression test for `navigation/free_14139fe60` (`0x14139fe60` calling `0x1405fc540`):
    // `orig` calls a pure-leaf direct callee at `ADDRESS + 0x80` that never modifies `r9`,
    // then reads `[r9]` after the call. `recomp` follows standard Win64 ABI by saving `r9`
    // in `rbx` before the call and reading `[rbx]` after. Both must agree across all seeds.
    let mut text = vec![0x90u8; 0xc0];
    // Game function at ADDRESS (offset 0x0):
    //   call +0x7b -> ADDRESS + 0x80
    //   mov eax, dword ptr [r9]
    //   ret
    let game_fn: &[u8] = &[
        0xe8, 0x7b, 0x00, 0x00, 0x00, // call ADDRESS + 0x80
        0x41, 0x8b, 0x01, // mov eax, [r9]
        0xc3, // ret
    ];
    text[..game_fn.len()].copy_from_slice(game_fn);
    // Pure leaf callee at ADDRESS + 0x80: reads [r9], writes eax, never modifies r9.
    let leaf_callee: &[u8] = &[
        0x41, 0x8b, 0x01, // mov eax, [r9]
        0xc3, // ret
    ];
    text[0x80..0x80 + leaf_callee.len()].copy_from_slice(leaf_callee);

    // Build synthetic PE image with `.text` holding both caller and callee.
    let mut pe = vec![0u8; 0x600];
    pe[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    pe[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
    pe[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    let sec = 0x80 + 24 + 0xf0;
    pe[sec + 8..sec + 12].copy_from_slice(&0x200u32.to_le_bytes());
    pe[sec + 12..sec + 16].copy_from_slice(&0x1000u32.to_le_bytes());
    pe[sec + 16..sec + 20].copy_from_slice(&0x200u32.to_le_bytes());
    pe[sec + 20..sec + 24].copy_from_slice(&0x400u32.to_le_bytes());
    pe[sec + 36..sec + 40].copy_from_slice(&0x6000_0020u32.to_le_bytes());
    pe[0x400..0x400 + text.len()].copy_from_slice(&text);
    let orig = Arc::new(OrigImage::from_bytes(pe).expect("pe"));

    // Ours (standard ABI): push rbx; mov rbx, r9; call rel32 (relocated to callee); mov eax, [rbx]; pop rbx; ret
    let recomp_code: Vec<u8> = vec![
        0x53, // push rbx
        0x4c, 0x89, 0xcb, // mov rbx, r9
        0xe8, 0x00, 0x00, 0x00, 0x00, // call FUN_140001080 (rel32 @ offset 5)
        0x8b, 0x03, // mov eax, [rbx]
        0x5b, // pop rbx
        0xc3, // ret
    ];
    let callee_sym = "?FUN_140001080@@YAHPEAX00PEAH@Z";
    let coff = ObjectFile::new(
        vec![Section {
            name: ".text".to_string(),
            data: recomp_code,
            flags: CODE,
            relocs: vec![Reloc {
                offset: 5,
                symbol: 1,
                kind: 4, // REL32
            }],
        }],
        vec![
            Some(Symbol {
                name: NAME.to_string(),
                value: 0,
                section: 1,
                kind: 0x20,
                storage: 2,
            }),
            Some(Symbol {
                name: callee_sym.to_string(),
                value: 0,
                section: 0,
                kind: 0x20,
                storage: 2,
            }),
        ],
    );
    let symbols = HashMap::new();
    let undec = HashMap::from([
        (
            NAME.to_string(),
            "int __cdecl f(void * __ptr64,void * __ptr64,void * __ptr64,int * __ptr64)".to_string(),
        ),
        (
            callee_sym.to_string(),
            "int __cdecl FUN_140001080(void * __ptr64,void * __ptr64,void * __ptr64,int * __ptr64)"
                .to_string(),
        ),
    ]);
    let options = Options {
        runs: 200,
        min_runs: 200,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };
    let report = check(
        &coff,
        &orig,
        &Target {
            address: ADDRESS,
            size: game_fn.len(),
            decorated: "",
            symbols: &symbols,
            undecorated: &undec,
            export: Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check");
    assert_eq!(report.verdict, "equivalent", "{report:?}");
}
