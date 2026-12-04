use std::collections::HashMap;
use std::sync::Arc;

use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::orig_image::OrigImage;
use crate::systems::verify::emulation_check::{self, Options};
use rebyte_core::project::DEFAULT_X64_IMAGE_BASE as IMAGE_BASE;

const ADDR: u64 = IMAGE_BASE + 0x1000;
const NAME: &str = "?f_FUN_140001000";

fn image_with(code: &[u8]) -> Arc<OrigImage> {
    let mut data = vec![0u8; 0x600];
    data[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    data[0x86..0x88].copy_from_slice(&2u16.to_le_bytes());
    data[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    let at = 0x80 + 24 + 0xf0;
    // .text at +0x1000 (read-only executable)
    data[at + 8..at + 12].copy_from_slice(&0x100u32.to_le_bytes());
    data[at + 12..at + 16].copy_from_slice(&0x1000u32.to_le_bytes());
    data[at + 16..at + 20].copy_from_slice(&0x100u32.to_le_bytes());
    data[at + 20..at + 24].copy_from_slice(&0x400u32.to_le_bytes());
    data[at + 36..at + 40].copy_from_slice(&0x6000_0020u32.to_le_bytes());
    // .rdata at +0x2000 (read-only data)
    let at2 = at + 40;
    data[at2 + 8..at2 + 12].copy_from_slice(&0x100u32.to_le_bytes());
    data[at2 + 12..at2 + 16].copy_from_slice(&0x2000u32.to_le_bytes());
    data[at2 + 16..at2 + 20].copy_from_slice(&0x100u32.to_le_bytes());
    data[at2 + 20..at2 + 24].copy_from_slice(&0x500u32.to_le_bytes());
    data[at2 + 36..at2 + 40].copy_from_slice(&0x4000_0040u32.to_le_bytes());
    data[0x400..0x400 + code.len()].copy_from_slice(code);
    Arc::new(OrigImage::from_bytes(data).expect("parse fixture"))
}

fn object_with(code: &[u8]) -> ObjectFile {
    let mut data = vec![0u8; 0x280];
    data[0..2].copy_from_slice(&0x8664u16.to_le_bytes());
    data[2..4].copy_from_slice(&1u16.to_le_bytes());
    data[8..12].copy_from_slice(&0x180u32.to_le_bytes());
    data[12..16].copy_from_slice(&1u32.to_le_bytes());
    data[20..28].copy_from_slice(b".text\0\0\0");
    data[36..40].copy_from_slice(&(code.len() as u32).to_le_bytes());
    data[40..44].copy_from_slice(&0x100u32.to_le_bytes());
    data[52..54].copy_from_slice(&0u16.to_le_bytes());
    data[56..60].copy_from_slice(&0x6000_0020u32.to_le_bytes());
    data[0x100..0x100 + code.len()].copy_from_slice(code);
    data[0x180..0x184].copy_from_slice(&0u32.to_le_bytes());
    data[0x184..0x188].copy_from_slice(&4u32.to_le_bytes());
    data[0x18c..0x18e].copy_from_slice(&1i16.to_le_bytes());
    data[0x18e..0x190].copy_from_slice(&0x20u16.to_le_bytes());
    data[0x190] = 2;
    let name = format!("{NAME}\0");
    data[0x192..0x196].copy_from_slice(&(4 + name.len() as u32).to_le_bytes());
    data[0x196..0x196 + name.len()].copy_from_slice(name.as_bytes());
    ObjectFile::from_bytes(&data).expect("parse coff")
}

#[test]
fn guided_seeding_covers_rip_relative_pointer_comparison() {
    // Simulates RTTI `IsKindOf(this, type)`:
    //   lea rax, [rip + disp]  ; target = IMAGE_BASE + 0x2000 (7 bytes, next rip = ADDR+7)
    //   cmp rax, rdx           ; 48 39 d0
    //   jne +3                 ; 75 03
    //   mov al, 1              ; b0 01
    //   ret                    ; c3
    //   xor eax, eax           ; 31 c0
    //   ret                    ; c3
    let disp = ((IMAGE_BASE + 0x2000) as i64 - (ADDR + 7) as i64) as i32;
    let mut orig_code = vec![0x48, 0x8d, 0x05];
    orig_code.extend_from_slice(&disp.to_le_bytes());
    orig_code.extend_from_slice(&[
        0x48, 0x39, 0xd0, 0x75, 0x03, 0xb0, 0x01, 0xc3, 0x31, 0xc0, 0xc3,
    ]);

    // Candidate compares rdx against the absolute constant IMAGE_BASE + 0x2000.
    let mut recomp_code = vec![0x48, 0xb8];
    recomp_code.extend_from_slice(&(IMAGE_BASE + 0x2000).to_le_bytes());
    recomp_code.extend_from_slice(&[
        0x48, 0x39, 0xd0, 0x75, 0x03, 0xb0, 0x01, 0xc3, 0x31, 0xc0, 0xc3,
    ]);

    let orig = image_with(&orig_code);
    let coff = object_with(&recomp_code);
    let syms = HashMap::new();
    let undec = HashMap::from([(
        NAME.to_string(),
        "public: bool __cdecl Foo::f(void const * __ptr64) __ptr64".to_string(),
    )]);
    let options = Options {
        runs: 200,
        min_runs: 200,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };
    let report = emulation_check::check(
        &coff,
        &orig,
        &emulation_check::Target {
            address: ADDR,
            size: orig_code.len(),
            decorated: "",
            symbols: &syms,
            undecorated: &undec,
            export: std::path::Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check");
    assert_eq!(report.verdict, "equivalent");
    assert_eq!(report.coverage, 1.0);
    assert!(report.missed.is_empty());
    assert!(
        report.stopped.starts_with("every instruction reached"),
        "{}",
        report.stopped
    );

    // Comparing a pointer read from memory (`[rcx] == &global`) is not seeded in Phase 1
    // (`compared_addresses` seeds only arguments and stubbed returns), so Phase 2 guided
    // seeding must cover it via `use_extra_ptrs` / memory overrides.
    //   lea rax, [rip + disp]  ; 48 8d 05 disp32 (7 bytes, next rip = ADDR+7)
    //   cmp [rcx], rax         ; 48 39 01
    //   jne +3                 ; 75 03
    //   mov al, 1              ; b0 01
    //   ret                    ; c3
    //   xor eax, eax           ; 31 c0
    //   ret                    ; c3
    let mut mem_orig = vec![0x48, 0x8d, 0x05];
    mem_orig.extend_from_slice(&disp.to_le_bytes());
    mem_orig.extend_from_slice(&[
        0x48, 0x39, 0x01, 0x75, 0x03, 0xb0, 0x01, 0xc3, 0x31, 0xc0, 0xc3,
    ]);
    let mut mem_recomp = vec![0x48, 0xb8];
    mem_recomp.extend_from_slice(&(IMAGE_BASE + 0x2000).to_le_bytes());
    mem_recomp.extend_from_slice(&[
        0x48, 0x39, 0x01, 0x75, 0x03, 0xb0, 0x01, 0xc3, 0x31, 0xc0, 0xc3,
    ]);
    let mem_report = emulation_check::check(
        &object_with(&mem_recomp),
        &image_with(&mem_orig),
        &emulation_check::Target {
            address: ADDR,
            size: mem_orig.len(),
            decorated: "",
            symbols: &syms,
            undecorated: &undec,
            export: std::path::Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check");
    assert_eq!(mem_report.verdict, "equivalent");
    assert_eq!(mem_report.coverage, 1.0);
    assert!(mem_report.missed.is_empty());
    assert_eq!(mem_report.stopped, "every instruction reached (guided)");
}

#[test]
fn guided_seeding_catches_bug_hidden_behind_rip_pointer_branch() {
    // Same RTTI branch, except our candidate wrongly returns 0 instead of 1 when rdx matches!
    let disp = ((IMAGE_BASE + 0x2000) as i64 - (ADDR + 7) as i64) as i32;
    let mut orig_code = vec![0x48, 0x8d, 0x05];
    orig_code.extend_from_slice(&disp.to_le_bytes());
    orig_code.extend_from_slice(&[
        0x48, 0x39, 0xd0, 0x75, 0x03, 0xb0, 0x01, 0xc3, 0x31, 0xc0, 0xc3,
    ]);

    let recomp_code = [0x31, 0xc0, 0xc3]; // always returns 0
    let orig = image_with(&orig_code);
    let coff = object_with(&recomp_code);
    let syms = HashMap::new();
    let undec = HashMap::from([(
        NAME.to_string(),
        "public: bool __cdecl Foo::f(void const * __ptr64) __ptr64".to_string(),
    )]);
    let options = Options {
        runs: 200,
        min_runs: 200,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };
    let report = emulation_check::check(
        &coff,
        &orig,
        &emulation_check::Target {
            address: ADDR,
            size: orig_code.len(),
            decorated: "",
            symbols: &syms,
            undecorated: &undec,
            export: std::path::Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check");
    assert_eq!(report.verdict, "differs");
    let div = report.divergence.as_ref().expect("guided divergence");
    assert!(
        div.first_difference.contains("return value"),
        "{:?}",
        div.first_difference
    );
}

#[test]
fn guided_seeding_exits_fast_on_cfg_unreachable_dead_code() {
    // `xor eax, eax; ret; nop; ret` — the trailing `nop; ret` has no incoming branch. The `nop`
    // is padding that coverage leaves out; the `ret` after it still has to be reached.
    let code = [0x31, 0xc0, 0xc3, 0x90, 0xc3];
    let orig = image_with(&code);
    let coff = object_with(&code);
    let syms = HashMap::new();
    let undec = HashMap::from([(NAME.to_string(), "int __cdecl f(int)".to_string())]);
    let options = Options {
        runs: 200,
        min_runs: 200,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };
    let report = emulation_check::check(
        &coff,
        &orig,
        &emulation_check::Target {
            address: ADDR,
            size: code.len(),
            decorated: "",
            symbols: &syms,
            undecorated: &undec,
            export: std::path::Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check");
    assert_eq!(report.verdict, "not-covered");
    assert_eq!(report.runs, 200);
    assert_eq!(report.missed_total, 1);
    assert_eq!(report.missed, vec![format!("{:#x}", ADDR + 4)]);
}

#[test]
fn guided_seeding_chains_call_return_and_memory_override() {
    // Game:
    //   mov rbx, rcx      ; 48 89 cb (preserve `this` across call!)
    //   call +0x200       ; e8 00 02 00 00 (call #0 -> ADDR + 0x208)
    //   test rax, rax     ; 48 85 c0
    //   jne +0x0f         ; 75 0f -> ok
    //   cmp dword ptr [rbx + 0x10], 0x1337 ; 81 7b 10 37 13 00 00
    //   jne +6            ; 75 06 -> ok
    //   mov eax, 7        ; b8 07 00 00 00
    //   ret               ; c3
    // ok:
    //   xor eax, eax      ; 31 c0
    //   ret               ; c3
    let orig_code: Vec<u8> = vec![
        0x48, 0x89, 0xcb, // mov rbx, rcx
        0xe8, 0x00, 0x02, 0x00, 0x00, // call ADDR+0x208
        0x48, 0x85, 0xc0, // test rax, rax
        0x75, 0x0f, // jne +15
        0x81, 0x7b, 0x10, 0x37, 0x13, 0x00, 0x00, // cmp dword [rbx+0x10], 0x1337
        0x75, 0x06, // jne +6
        0xb8, 0x07, 0x00, 0x00, 0x00, // mov eax, 7
        0xc3, // ret
        0x31, 0xc0, // xor eax, eax
        0xc3, // ret
    ];
    // Candidate uses indirect `mov rax, ADDR+0x208; call rax` so rel32 works from SCRATCH.
    let mut recomp_code: Vec<u8> = vec![0x48, 0x89, 0xcb, 0x48, 0xb8];
    recomp_code.extend_from_slice(&(ADDR + 0x208).to_le_bytes());
    recomp_code.extend_from_slice(&[
        0xff, 0xd0, // call rax
        0x48, 0x85, 0xc0, // test rax, rax
        0x75, 0x0f, // jne +15
        0x81, 0x7b, 0x10, 0x37, 0x13, 0x00, 0x00, // cmp dword [rbx+0x10], 0x1337
        0x75, 0x06, // jne +6
        0xb8, 0x07, 0x00, 0x00, 0x00, // mov eax, 7
        0xc3, // ret
        0x31, 0xc0, // xor eax, eax
        0xc3, // ret
    ]);
    let orig = image_with(&orig_code);
    let coff = object_with(&recomp_code);
    let syms = HashMap::new();
    let undec = HashMap::from([(
        NAME.to_string(),
        "public: int __cdecl Foo::g(void) __ptr64".to_string(),
    )]);
    let options = Options {
        runs: 200,
        min_runs: 200,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };
    let report = emulation_check::check(
        &coff,
        &orig,
        &emulation_check::Target {
            address: ADDR,
            size: orig_code.len(),
            decorated: "",
            symbols: &syms,
            undecorated: &undec,
            export: std::path::Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check");
    assert_eq!(report.verdict, "equivalent", "{report:?}");
    assert_eq!(report.coverage, 1.0);
    assert!(report.missed.is_empty());
}

#[test]
fn guided_seeding_covers_self_referential_base_plus_offset_and_catches_bug() {
    // Simulates Bohemia `StaticArray` inline-buffer check (`if (*pData == base + 0x14)`):
    //   mov rdx, [rcx]        ; 48 8b 11
    //   test rdx, rdx         ; 48 85 d2
    //   je ret_zero (+0x0f)   ; 74 0f
    //   lea rax, [rcx + 0x14] ; 48 8d 41 14
    //   cmp rdx, rax          ; 48 39 c2
    //   je inline_hit (+3)    ; 74 03
    //   mov al, 2; ret        ; b0 02 c3
    // inline_hit:
    //   mov al, 1; ret        ; b0 01 c3
    // ret_zero:
    //   xor eax, eax; ret     ; 31 c0 c3
    let orig_code: [u8; 26] = [
        0x48, 0x8b, 0x11, 0x48, 0x85, 0xd2, 0x74, 0x0f, 0x48, 0x8d, 0x41, 0x14, 0x48, 0x39, 0xc2,
        0x74, 0x03, 0xb0, 0x02, 0xc3, 0xb0, 0x01, 0xc3, 0x31, 0xc0, 0xc3,
    ];
    let orig = image_with(&orig_code);
    let syms = HashMap::new();
    let undec = HashMap::from([(
        NAME.to_string(),
        "public: unsigned char __cdecl Foo::clear(void * __ptr64) __ptr64".to_string(),
    )]);
    let options = Options {
        runs: 200,
        min_runs: 200,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };

    let ok_report = emulation_check::check(
        &object_with(&orig_code),
        &orig,
        &emulation_check::Target {
            address: ADDR,
            size: orig_code.len(),
            decorated: "",
            symbols: &syms,
            undecorated: &undec,
            export: std::path::Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check equivalent");
    assert_eq!(ok_report.verdict, "equivalent", "{ok_report:?}");
    assert_eq!(ok_report.coverage, 1.0);
    assert!(ok_report.missed.is_empty());

    // Planted bug inside the `base + 0x14` branch (returns 9 instead of 1) must be caught.
    let mut buggy_code = orig_code;
    buggy_code[21] = 0x09;
    let bug_report = emulation_check::check(
        &object_with(&buggy_code),
        &orig,
        &emulation_check::Target {
            address: ADDR,
            size: orig_code.len(),
            decorated: "",
            symbols: &syms,
            undecorated: &undec,
            export: std::path::Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check buggy");
    assert_eq!(bug_report.verdict, "differs", "{bug_report:?}");
}

#[test]
fn guided_seeding_covers_qword_pointer_pair_equality() {
    // Compares two adjacent 8-byte pointer fields (`[rcx] == [rcx + 0x10]`):
    //   mov rax, [rcx]        ; 48 8b 01
    //   cmp rax, [rcx + 0x10] ; 48 3b 41 10
    //   je eq (+3)            ; 74 03
    //   mov al, 2; ret        ; b0 02 c3
    // eq:
    //   mov al, 1; ret        ; b0 01 c3
    let code: [u8; 15] = [
        0x48, 0x8b, 0x01, 0x48, 0x3b, 0x41, 0x10, 0x74, 0x03, 0xb0, 0x02, 0xc3, 0xb0, 0x01, 0xc3,
    ];
    let orig = image_with(&code);
    let syms = HashMap::new();
    let undec = HashMap::from([(
        NAME.to_string(),
        "public: unsigned char __cdecl Foo::empty(void) __ptr64".to_string(),
    )]);
    let options = Options {
        runs: 200,
        min_runs: 200,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };
    let report = emulation_check::check(
        &object_with(&code),
        &orig,
        &emulation_check::Target {
            address: ADDR,
            size: code.len(),
            decorated: "",
            symbols: &syms,
            undecorated: &undec,
            export: std::path::Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check");
    assert_eq!(report.verdict, "equivalent", "{report:?}");
    assert_eq!(report.coverage, 1.0);
    assert!(report.missed.is_empty());
}

#[test]
fn concolic_solver_reaches_lock_xadd_refcount_destructor_branch() {
    // Game:
    //   mov eax, -1                ; b8 ff ff ff ff
    //   lock xadd [rcx+0x8], eax   ; f0 0f c1 41 08
    //   cmp eax, 1                 ; 83 f8 01
    //   jne +6                     ; 75 06 -> skip dtor
    //   mov eax, 0x99              ; b8 99 00 00 00
    //   ret                        ; c3
    // skip:
    //   xor eax, eax               ; 31 c0
    //   ret                        ; c3
    let code: Vec<u8> = vec![
        0xb8, 0xff, 0xff, 0xff, 0xff, // mov eax, -1
        0xf0, 0x0f, 0xc1, 0x41, 0x08, // lock xadd [rcx+8], eax
        0x83, 0xf8, 0x01, // cmp eax, 1
        0x75, 0x06, // jne +6
        0xb8, 0x99, 0x00, 0x00, 0x00, // mov eax, 0x99
        0xc3, // ret
        0x31, 0xc0, // xor eax, eax
        0xc3, // ret
    ];
    let orig = image_with(&code);
    let coff = object_with(&code);
    let syms = HashMap::new();
    let undec = HashMap::from([(NAME.to_string(), "int __cdecl release(void*)".to_string())]);
    let options = Options {
        runs: 100,
        min_runs: 100,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };
    let report = emulation_check::check(
        &coff,
        &orig,
        &emulation_check::Target {
            address: ADDR,
            size: code.len(),
            decorated: "",
            symbols: &syms,
            undecorated: &undec,
            export: std::path::Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check");
    assert_eq!(report.verdict, "equivalent", "{report:?}");
    assert_eq!(report.coverage, 1.0);
    assert!(report.missed.is_empty());
}

#[test]
#[ignore = "live end-to-end check against arma3_x64.exe + MSVC 19.43"]
fn live_suppress_cache_854_reaches_full_coverage() {
    let root = rebyte_core::workspace::root().expect("root");
    let unit = rebyte_core::units::load_unit("ai-brain", "SuppressCache").expect("unit");
    let results = crate::systems::verify::unit_check::judge(
        &unit,
        &unit.source_path(&root),
        Some(&[0x1413ac580]),
        &[],
        Some("live_suppress_854"),
        crate::systems::verify::unit_check::RUNS,
    )
    .expect("judge");
    let res = results.get(&0x1413ac580).expect("result");
    assert_eq!(res.verdict, "equivalent", "{res:?}");
    let rep = res.report.as_ref().expect("report");
    assert_eq!(rep.coverage, 1.0);
    assert!(rep.missed.is_empty());
}

#[test]
fn guided_seeding_walks_a_chain_of_calls_that_must_all_answer_zero() {
    // Twelve times "call the callee, leave unless it answered 0":
    //   push rbx; sub rsp, 0x20; mov rbx, callee
    //   call rbx; test eax, eax; jne out      ; ff d3 85 c0 75 xx, twelve times
    // out:
    //   add rsp, 0x20; pop rbx; ret
    // The last `jne` is reached only after eleven zeros in a row. Answers forced one call at a
    // time stop at the depth cap; one answer for every call to the callee walks the chain.
    const STEPS: usize = 12;
    let callee = IMAGE_BASE + 0x1800;
    let mut code = vec![0x53, 0x48, 0x83, 0xec, 0x20, 0x48, 0xbb];
    code.extend_from_slice(&callee.to_le_bytes());
    for step in 0..STEPS {
        let to_out = ((STEPS - 1 - step) * 6) as u8;
        code.extend_from_slice(&[0xff, 0xd3, 0x85, 0xc0, 0x75, to_out]);
    }
    code.extend_from_slice(&[0x48, 0x83, 0xc4, 0x20, 0x5b, 0xc3]);

    let orig = image_with(&code);
    let syms = HashMap::new();
    let undec = HashMap::from([(NAME.to_string(), "int __cdecl f(void)".to_string())]);
    let options = Options {
        runs: 200,
        min_runs: 200,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };
    let report = emulation_check::check(
        &object_with(&code),
        &orig,
        &emulation_check::Target {
            address: ADDR,
            size: code.len(),
            decorated: "",
            symbols: &syms,
            undecorated: &undec,
            export: std::path::Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check");
    assert_eq!(report.verdict, "equivalent", "{report:?}");
    assert_eq!(report.coverage, 1.0);
    assert!(report.missed.is_empty());
}

#[test]
fn concolic_mem_overrides_exclude_simulated_stack_addresses() {
    use crate::engines::emulator::{Overrides, STACK_LOW, STACK_TOP};
    let stack_addr = STACK_LOW + 0x1f_7a48;
    assert!((STACK_LOW..STACK_TOP).contains(&stack_addr));
    let mut out = Vec::new();
    let base = Overrides::default();
    super::concolic::push_mem_override(&mut out, &base, 0x1_420c_20c8, 8, stack_addr);
    assert!(
        out.is_empty(),
        "concolic memory overrides must never write game stack-frame addresses into memory: {out:?}"
    );
    super::concolic::push_mem_override(&mut out, &base, 0x1_420c_20c8, 8, 0x2000_0000_0000);
    assert_eq!(out.len(), 1);
    let mut call_out = Vec::new();
    super::concolic::push_call_override(&mut call_out, &base, 20, stack_addr, false);
    assert!(
        call_out.is_empty(),
        "concolic call overrides must never return game stack-frame addresses: {call_out:?}"
    );
    super::concolic::push_call_override(&mut call_out, &base, 20, 0x2000_0000_0000, false);
    assert_eq!(call_out.len(), 1);
}

#[test]
fn sniper_seeding_covers_shifted_grow_hang_affine_cmp_and_gs_tls_branches() {
    let syms = HashMap::new();
    let options = Options {
        runs: 200,
        min_runs: 50,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };

    // 1. Shifted AutoArray::Grow (`sar eax, 1; cmp eax, 0x20; jl`) with an un-clamped `n` loop
    //    that hangs unless coupled `(count, capacity)` or hanging-breakthrough repair clamps `n`.
    let grow_code: &[u8] = &[
        0x8b, 0x41, 0x10, // mov eax, [rcx + 0x10]
        0xd1, 0xf8, // sar eax, 1
        0x83, 0xf8, 0x20, // cmp eax, 0x20
        0x7c, 0x11, // jl +17 -> offset 27
        0x8b, 0x51, 0x08, // mov edx, [rcx + 0x8]
        0x85, 0xd2, // test edx, edx
        0x7e, 0x04, // jle +4 -> offset 21
        0xff, 0xca, // dec edx
        0x75, 0xfc, // jne -4 -> offset 17
        0xb8, 0x01, 0x00, 0x00, 0x00, // mov eax, 1
        0xc3, // ret
        0x31, 0xc0, // xor eax, eax
        0xc3, // ret
    ];
    let undec_ptr = HashMap::from([(
        NAME.to_string(),
        "int __cdecl f(void * __ptr64)".to_string(),
    )]);
    let rep_grow = emulation_check::check(
        &object_with(grow_code),
        &image_with(grow_code),
        &emulation_check::Target {
            address: ADDR,
            size: grow_code.len(),
            decorated: "",
            symbols: &syms,
            undecorated: &undec_ptr,
            export: std::path::Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("grow check");
    assert_eq!(rep_grow.verdict, "equivalent", "{rep_grow:?}");
    assert_eq!(rep_grow.coverage, 1.0);

    // 2. 2-register affine `base + disp` comparison (`lea rax, [rcx + 0x10]; cmp rax, rdx; jne`).
    let affine_code: &[u8] = &[
        0x48, 0x8d, 0x41, 0x10, // lea rax, [rcx + 0x10]
        0x48, 0x39, 0xd0, // cmp rax, rdx
        0x75, 0x03, // jne +3 -> offset 12
        0xb0, 0x01, // mov al, 1
        0xc3, // ret
        0x31, 0xc0, // xor eax, eax
        0xc3, // ret
    ];
    let undec_two_ptr = HashMap::from([(
        NAME.to_string(),
        "bool __cdecl f(void * __ptr64, void * __ptr64)".to_string(),
    )]);
    let rep_affine = emulation_check::check(
        &object_with(affine_code),
        &image_with(affine_code),
        &emulation_check::Target {
            address: ADDR,
            size: affine_code.len(),
            decorated: "",
            symbols: &syms,
            undecorated: &undec_two_ptr,
            export: std::path::Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("affine check");
    assert_eq!(rep_affine.verdict, "equivalent", "{rep_affine:?}");
    assert_eq!(rep_affine.coverage, 1.0);

    // 3. MSVC magic-static TLS guard via `gs:[0x58]` (`_Init_thread_epoch` comparison).
    let tls_code: &[u8] = &[
        0x65, 0x48, 0x8b, 0x04, 0x25, 0x58, 0x00, 0x00, 0x00, // mov rax, gs:[0x58]
        0x48, 0x8b, 0x10, // mov rdx, [rax]
        0x8b, 0x42, 0x04, // mov eax, [rdx + 4]
        0x39, 0x01, // cmp dword ptr [rcx], eax
        0x7f, 0x03, // jg +3 -> offset 22
        0x31, 0xc0, // xor eax, eax
        0xc3, // ret
        0xb8, 0x01, 0x00, 0x00, 0x00, // mov eax, 1
        0xc3, // ret
    ];
    let rep_tls = emulation_check::check(
        &object_with(tls_code),
        &image_with(tls_code),
        &emulation_check::Target {
            address: ADDR,
            size: tls_code.len(),
            decorated: "",
            symbols: &syms,
            undecorated: &undec_ptr,
            export: std::path::Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("tls check");
    assert_eq!(rep_tls.verdict, "equivalent", "{rep_tls:?}");
    assert_eq!(rep_tls.coverage, 1.0);
}

#[test]
fn valid_seed_boost_lifts_low_run_covered_function_and_still_catches_bugs() {
    let syms = HashMap::new();
    let options = Options {
        runs: 200,
        min_runs: 100,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };
    // Function dereferences `[rcx]` and `[rcx + 8]` unconditionally (faults when rcx == NULL or
    // unmapped) then returns `[rcx] + [rcx + 8]`. With 3-pointer inputs and tight null/non-null
    // guards, `boost_valid_runs` must ensure >= min_runs valid executions are reached.
    let good_code: &[u8] = &[
        0x8b, 0x01, // mov eax, [rcx]
        0x03, 0x02, // add eax, [rdx]
        0x41, 0x03, 0x00, // add eax, [r8]
        0x41, 0x03, 0x01, // add eax, [r9]
        0xc3, // ret
    ];
    let bad_code: &[u8] = &[
        0x8b, 0x01, // mov eax, [rcx]
        0x03, 0x02, // add eax, [rdx]
        0x41, 0x03, 0x00, // add eax, [r8]
        0x41, 0x2b, 0x01, // sub eax, [r9] (planted bug!)
        0xc3, // ret
    ];
    let undec = HashMap::from([(
        NAME.to_string(),
        "int __cdecl f(int * __ptr64, int * __ptr64, int * __ptr64, int * __ptr64)".to_string(),
    )]);

    let rep_good = emulation_check::check(
        &object_with(good_code),
        &image_with(good_code),
        &emulation_check::Target {
            address: ADDR,
            size: good_code.len(),
            decorated: "",
            symbols: &syms,
            undecorated: &undec,
            export: std::path::Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("good check");
    assert_eq!(rep_good.verdict, "equivalent", "{rep_good:?}");
    assert!(
        rep_good.runs >= options.min_runs as usize,
        "expected >= {} valid runs, got {}",
        options.min_runs,
        rep_good.runs
    );

    let rep_bad = emulation_check::check(
        &object_with(bad_code),
        &image_with(good_code),
        &emulation_check::Target {
            address: ADDR,
            size: good_code.len(),
            decorated: "",
            symbols: &syms,
            undecorated: &undec,
            export: std::path::Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("bad check");
    assert_eq!(rep_bad.verdict, "differs", "{rep_bad:?}");
}

#[test]
fn trial_values_end_when_whole_numbers_repeat() {
    use super::trial_inputs::Reading;
    use super::trial_solver::untried_values;
    // The line through the two smallest gaps reaches zero at 3.4. As whole numbers the proposals
    // 3.4, 4.4 and 2.4 are 3, 4 and 2, all tried: nothing is left to try.
    let tried = [(2.0, Some(1.4)), (3.0, Some(0.4)), (4.0, Some(-0.6))];
    assert!(untried_values(&tried, Reading::Integer).is_empty());
    // Read as a float, the same trials still have the crossing itself to offer.
    let as_float = untried_values(&tried, Reading::Float);
    assert_eq!(as_float.len(), 3, "{as_float:?}");
    assert!((as_float[0] - 3.4).abs() < 1.0e-9, "{as_float:?}");
}

/// A traced step at `va` of kind `op_kind` that sets flags or not.
fn step(va: u64, op_kind: u8, sets_flags: bool) -> crate::engines::emulator::ExecTraceStep {
    crate::engines::emulator::ExecTraceStep {
        va,
        op_kind,
        sets_flags,
        ..Default::default()
    }
}

#[test]
fn a_compare_is_found_behind_moves_and_not_behind_another_flag_setter() {
    use super::concolic::{compare_of, is_flag_setter};

    let accepts = |kind: u8| is_flag_setter(kind, true);
    let mut steps = vec![step(0x10, 1, true)];
    steps.extend((0..6).map(|k| step(0x20 + k, 0, false)));
    steps.push(step(0x30, 2, false));
    assert_eq!(compare_of(&steps, 7, accepts), Some(0));
    // An `or` between the two leaves the jump its own flags: the compare is not the jump's.
    steps[3] = step(0x22, 0, true);
    assert_eq!(compare_of(&steps, 7, accepts), None);
}

#[test]
fn the_fate_of_a_trace_names_where_it_left_the_ways_to_a_jump() {
    use super::way_moves::{Fate, fate};

    let ways: std::collections::HashSet<u64> = [0x10, 0x13, 0x15, 0x18].into_iter().collect();
    let trace = |vas: &[u64]| -> Vec<crate::engines::emulator::ExecTraceStep> {
        vas.iter()
            .map(|va| step(*va, if matches!(*va, 0x13 | 0x18) { 2 } else { 0 }, false))
            .collect()
    };
    let (jump, wanted) = (0x18, 0x30);
    let turned = trace(&[0x10, 0x13, 0x15, 0x18, 0x30]);
    assert_eq!(fate(&turned, jump, wanted, &ways), Fate::Turned);
    let unchanged = trace(&[0x10, 0x13, 0x15, 0x18, 0x1a]);
    assert_eq!(fate(&unchanged, jump, wanted, &ways), Fate::Unchanged);
    let left = trace(&[0x10, 0x13, 0x20, 0x22]);
    assert_eq!(fate(&left, jump, wanted, &ways), Fate::Left(0x13));
    let stopped = trace(&[0x10, 0x13, 0x15]);
    assert_eq!(fate(&stopped, jump, wanted, &ways), Fate::Stopped(0x15));
    // A jump out of the function is the last instruction of a trace that takes it.
    let out = trace(&[0x10, 0x13, 0x15, 0x18]);
    assert_eq!(fate(&out, jump, wanted, &ways), Fate::Unchanged);
}

#[test]
fn a_call_is_first_asked_to_leave_a_pointer_in_a_cell_of_eight_bytes() {
    use super::call_writes::push_cell_write_overrides;
    use crate::engines::emulator::seeded_values::ARENA;
    use crate::engines::emulator::{ExecTraceStep, Overrides};

    // The function reads the cell after its first stand-in call; the compare behind the read
    // names the one value `u64::MAX`.
    let written = |width: u8| -> Vec<u64> {
        let read = ExecTraceStep {
            mem_read_addr: ARENA + 0x100,
            mem_width: width,
            after_calls: 1,
            ..Default::default()
        };
        let mut out = Vec::new();
        push_cell_write_overrides(&mut out, &Overrides::default(), &read, &[u64::MAX]);
        out.iter()
            .map(|overrides| overrides.calls[0].1.cell_write.map_or(0, |cell| cell.value))
            .collect()
    };
    // What a function reads as a pointer it may follow, and the compared value cannot be read
    // through: an address in the arena comes first.
    let whole = written(8);
    assert_eq!(whole.len(), 2, "{whole:x?}");
    assert!(
        (ARENA..ARENA + 0x1000_0000).contains(&whole[0]),
        "{whole:x?}"
    );
    assert_eq!(whole[1], u64::MAX);
    // A narrower cell holds no pointer.
    assert_eq!(written(4), [u64::MAX]);
}

#[test]
fn a_call_is_asked_to_fill_a_field_through_each_object_it_got_below_the_field() {
    use super::call_writes::push_refill_overrides;
    use crate::engines::binary::signature::{Slot, SlotKind};
    use crate::engines::emulator::core::run_result::{CallSlots, CallValues};
    use crate::engines::emulator::{
        Call, ExecTraceStep, Overrides, Run, STACK_LOW, Status, TracedRun,
    };

    // A local of 0x40 bytes: the function clears the pointer at 0x18 in it, hands one call the
    // local and the vector at 0xc in it, and reads the pointer again.
    let local = STACK_LOW + 0x1000;
    let pointer = Slot {
        kind: SlotKind::Int,
        bits: 64,
    };
    let mut arguments = CallSlots::new();
    let mut values = CallValues::new();
    for value in [0x1000, local, local + 0xc] {
        arguments.push(pointer);
        values.push(value);
    }
    let call = Call {
        target: IMAGE_BASE + 0x2000,
        arguments,
        values,
        loose: [(0, false); 4],
        raw_ints: [0; 4],
        raw_xmms: [0; 4],
        raw_stack: Vec::new(),
        site_known: false,
        site_arguments: Vec::new(),
        site_values: Vec::new(),
        site_stack_write_caps: Vec::new(),
    };
    let store = ExecTraceStep {
        mem_write_addr: local + 0x18,
        mem_width: 8,
        ..Default::default()
    };
    let read = ExecTraceStep {
        mem_read_addr: local + 0x18,
        mem_width: 8,
        after_calls: 1,
        ..Default::default()
    };
    let traced = TracedRun {
        run: Run {
            status: Status::Ok,
            fault: String::new(),
            calls: vec![call],
            writes: Default::default(),
            covered: Default::default(),
            rax: 0,
            xmm0: 0,
        },
        inputs: Vec::new(),
        writes_ordered: Vec::new(),
        reads: Vec::new(),
        call_returns: Vec::new(),
        exec_steps: vec![store, read],
        checkpoints: Vec::new(),
        hang_loops: Vec::new(),
    };
    let mut out = Vec::new();
    let base = Overrides::default();
    push_refill_overrides(&mut out, &base, &traced, &HashMap::new(), &read, 2, &[]);
    let asked: Vec<(u8, u16, bool)> = out
        .iter()
        .map(|refill| (refill.field.position, refill.field.offset, refill.further))
        .collect();
    // The nearest object first, the vector twelve bytes below the pointer; then the local,
    // which the pointer is a field of.
    assert_eq!(asked, [(2, 0xc, false), (1, 0x18, true)]);
}
