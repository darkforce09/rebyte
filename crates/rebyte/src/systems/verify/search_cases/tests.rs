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

/// Checks the candidate `recomp_code` against the game's `orig_code`, both `Foo::g` with the
/// parameter list `parameters`, and asks for every instruction to be reached.
fn check_method(orig_code: &[u8], recomp_code: &[u8], parameters: &str) -> emulation_check::Report {
    check_method_sized(orig_code, orig_code.len(), recomp_code, parameters)
}

/// [`check_method`] for a game function of `size` bytes that data follows in `orig_code`.
fn check_method_sized(
    orig_code: &[u8],
    size: usize,
    recomp_code: &[u8],
    parameters: &str,
) -> emulation_check::Report {
    let orig = image_with(orig_code);
    let syms = HashMap::new();
    let undec = HashMap::from([(
        NAME.to_string(),
        format!("public: int __cdecl Foo::g({parameters}) __ptr64"),
    )]);
    let options = Options {
        runs: 200,
        min_runs: 200,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };
    emulation_check::check(
        &object_with(recomp_code),
        &orig,
        &emulation_check::Target {
            address: ADDR,
            size,
            decorated: "",
            symbols: &syms,
            undecorated: &undec,
            export: std::path::Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check")
}

#[test]
fn guided_seeding_fills_a_field_of_a_local_object_through_a_call() {
    // A callee gets a local object by pointer and the function then tests a field of it, 0x28
    // bytes in: the shape of a local whose destructor frees a buffer the callee may have set.
    let orig_code: Vec<u8> = vec![
        0x48, 0x83, 0xec, 0x58, // sub rsp, 0x58
        0x48, 0x8d, 0x4c, 0x24, 0x20, // lea rcx, [rsp+0x20]
        0xe8, 0xfa, 0x01, 0x00, 0x00, // call ADDR+0x208
        0x48, 0x8b, 0x54, 0x24, 0x48, // mov rdx, [rsp+0x48]
        0x48, 0x85, 0xd2, // test rdx, rdx
        0x74, 0x0a, // je +10
        0xb8, 0x07, 0x00, 0x00, 0x00, // mov eax, 7
        0x48, 0x83, 0xc4, 0x58, // add rsp, 0x58
        0xc3, // ret
        0x31, 0xc0, // xor eax, eax
        0x48, 0x83, 0xc4, 0x58, // add rsp, 0x58
        0xc3, // ret
    ];
    // The candidate keeps the object 0x10 higher in a larger frame and returns `result` from
    // the block behind the test.
    let recomp_code = |result: u8| -> Vec<u8> {
        let mut code: Vec<u8> = vec![
            0x48, 0x83, 0xec, 0x68, // sub rsp, 0x68
            0x48, 0x8d, 0x4c, 0x24, 0x30, // lea rcx, [rsp+0x30]
            0x48, 0xb8, // mov rax, imm64
        ];
        code.extend_from_slice(&(ADDR + 0x208).to_le_bytes());
        code.extend_from_slice(&[
            0xff, 0xd0, // call rax
            0x48, 0x8b, 0x54, 0x24, 0x58, // mov rdx, [rsp+0x58]
            0x48, 0x85, 0xd2, // test rdx, rdx
            0x74, 0x0a, // je +10
            0xb8, result, 0x00, 0x00, 0x00, // mov eax, result
            0x48, 0x83, 0xc4, 0x68, // add rsp, 0x68
            0xc3, // ret
            0x31, 0xc0, // xor eax, eax
            0x48, 0x83, 0xc4, 0x68, // add rsp, 0x68
            0xc3, // ret
        ]);
        code
    };
    let same = check_method(&orig_code, &recomp_code(7), "void");
    assert_eq!(same.verdict, "equivalent", "{same:?}");
    assert_eq!(same.coverage, 1.0);
    assert!(same.missed.is_empty());
    // A candidate that differs only behind the test is caught.
    let wrong = check_method(&orig_code, &recomp_code(8), "void");
    assert_eq!(wrong.verdict, "differs", "{wrong:?}");
}

#[test]
fn guided_seeding_solves_a_call_result_behind_a_chain_of_subtractions() {
    // The shape MSVC gives a `switch` on a call's result: each case subtracts one more, and
    // the last block runs only when the call answers 3.
    let tail = |result: u8| -> Vec<u8> {
        vec![
            0x83, 0xe8, 0x01, 0x74, 0x0d, // sub eax, 1; je A
            0x83, 0xe8, 0x01, 0x74, 0x08, // sub eax, 1; je A
            0x83, 0xe8, 0x01, 0x74, 0x09, // sub eax, 1; je B
            0x31, 0xc0, 0xc3, // xor eax, eax; ret
            0xb8, 0x01, 0x00, 0x00, 0x00, 0xc3, // A: mov eax, 1; ret
            0xb8, result, 0x00, 0x00, 0x00, 0xc3, // B: mov eax, result; ret
        ]
    };
    let mut orig_code: Vec<u8> = vec![0xe8, 0x03, 0x02, 0x00, 0x00]; // call ADDR+0x208
    orig_code.extend(tail(7));
    let recomp_code = |result: u8| -> Vec<u8> {
        let mut code: Vec<u8> = vec![0x48, 0xb8]; // mov rax, imm64
        code.extend_from_slice(&(ADDR + 0x208).to_le_bytes());
        code.extend_from_slice(&[0xff, 0xd0]); // call rax
        code.extend(tail(result));
        code
    };
    let same = check_method(&orig_code, &recomp_code(7), "void");
    assert_eq!(same.verdict, "equivalent", "{same:?}");
    assert_eq!(same.coverage, 1.0);
    // A candidate that differs only in the third case is caught.
    let wrong = check_method(&orig_code, &recomp_code(8), "void");
    assert_eq!(wrong.verdict, "differs", "{wrong:?}");
}

#[test]
fn guided_seeding_solves_an_argument_behind_a_chain_of_subtractions() {
    // A `switch` on the function's own argument: the last block runs only for 0x1236, which
    // is neither a constant of the function nor next to one.
    let code = |result: u8| -> Vec<u8> {
        vec![
            0x81, 0xea, 0x34, 0x12, 0x00, 0x00, // sub edx, 0x1234
            0x74, 0x0d, // je A
            0x83, 0xea, 0x01, // sub edx, 1
            0x74, 0x08, // je A
            0x83, 0xfa, 0x01, // cmp edx, 1
            0x74, 0x09, // je B
            0x31, 0xc0, 0xc3, // xor eax, eax; ret
            0xb8, 0x01, 0x00, 0x00, 0x00, 0xc3, // A: mov eax, 1; ret
            0xb8, result, 0x00, 0x00, 0x00, 0xc3, // B: mov eax, result; ret
        ]
    };
    let same = check_method(&code(7), &code(7), "int");
    assert_eq!(same.verdict, "equivalent", "{same:?}");
    assert_eq!(same.coverage, 1.0);
    let wrong = check_method(&code(7), &code(8), "int");
    assert_eq!(wrong.verdict, "differs", "{wrong:?}");
}

#[test]
fn guided_seeding_changes_a_field_through_a_call_for_a_second_test() {
    // The function goes on only when a field holds 0x1234, calls, and then tests the same
    // field for 0x5678: the block behind that test runs only when the callee changed it.
    let tail = |result: u8| -> Vec<u8> {
        vec![
            0x81, 0x7b, 0x10, 0x78, 0x56, 0x00, 0x00, // cmp dword ptr [rbx+0x10], 0x5678
            0x75, 0x0b, // jne N
            0xb8, result, 0x00, 0x00, 0x00, // mov eax, result
            0x48, 0x83, 0xc4, 0x20, 0x5b, 0xc3, // add rsp, 0x20; pop rbx; ret
            0xb8, 0x01, 0x00, 0x00, 0x00, // N: mov eax, 1
            0x48, 0x83, 0xc4, 0x20, 0x5b, 0xc3, // add rsp, 0x20; pop rbx; ret
            0x31, 0xc0, // Z: xor eax, eax
            0x48, 0x83, 0xc4, 0x20, 0x5b, 0xc3, // add rsp, 0x20; pop rbx; ret
        ]
    };
    let head: [u8; 15] = [
        0x53, // push rbx
        0x48, 0x83, 0xec, 0x20, // sub rsp, 0x20
        0x48, 0x89, 0xcb, // mov rbx, rcx
        0x81, 0x79, 0x10, 0x34, 0x12, 0x00, 0x00, // cmp dword ptr [rcx+0x10], 0x1234
    ];
    // Game: `jne Z` over a 5-byte call; candidate: over a 12-byte call through a register.
    let mut orig_code = head.to_vec();
    orig_code.extend_from_slice(&[0x75, 0x24]); // jne Z
    orig_code.extend_from_slice(&[0xe8, 0xf2, 0x01, 0x00, 0x00]); // call ADDR+0x208
    orig_code.extend(tail(7));
    let recomp_code = |result: u8| -> Vec<u8> {
        let mut code = head.to_vec();
        code.extend_from_slice(&[0x75, 0x2b]); // jne Z
        code.extend_from_slice(&[0x48, 0xb8]); // mov rax, imm64
        code.extend_from_slice(&(ADDR + 0x208).to_le_bytes());
        code.extend_from_slice(&[0xff, 0xd0]); // call rax
        code.extend(tail(result));
        code
    };
    let same = check_method(&orig_code, &recomp_code(7), "void");
    assert_eq!(same.verdict, "equivalent", "{same:?}");
    assert_eq!(same.coverage, 1.0);
    let wrong = check_method(&orig_code, &recomp_code(8), "void");
    assert_eq!(wrong.verdict, "differs", "{wrong:?}");
}

#[test]
fn guided_seeding_lets_a_call_leave_an_object_the_function_follows() {
    // The function clears a field, calls, and releases what the callee left there: it counts
    // the object down and, where the count was 1, calls through the object's table. The run
    // gets that far only when the stand-in callee left something the function can follow.
    let tail = |result: u8| -> Vec<u8> {
        vec![
            0x48, 0x8b, 0x4b, 0x40, // mov rcx, [rbx+0x40]
            0x48, 0x85, 0xc9, // test rcx, rcx
            0x74, 0x20, // je Z
            0xba, 0xff, 0xff, 0xff, 0xff, // mov edx, 0xffffffff
            0xf0, 0x0f, 0xc1, 0x51, 0x08, // lock xadd dword ptr [rcx+8], edx
            0x83, 0xfa, 0x01, // cmp edx, 1
            0x75, 0x11, // jne Z
            0x48, 0x8b, 0x01, // mov rax, [rcx]
            0xff, 0x50, 0x08, // call qword ptr [rax+8]
            0xb8, result, 0x00, 0x00, 0x00, // mov eax, result
            0x48, 0x83, 0xc4, 0x20, 0x5b, 0xc3, // add rsp, 0x20; pop rbx; ret
            0x31, 0xc0, // Z: xor eax, eax
            0x48, 0x83, 0xc4, 0x20, 0x5b, 0xc3, // add rsp, 0x20; pop rbx; ret
        ]
    };
    let head: [u8; 16] = [
        0x53, // push rbx
        0x48, 0x83, 0xec, 0x20, // sub rsp, 0x20
        0x48, 0x89, 0xcb, // mov rbx, rcx
        0x48, 0xc7, 0x43, 0x40, 0x00, 0x00, 0x00, 0x00, // mov qword ptr [rbx+0x40], 0
    ];
    // Game: a 5-byte call; candidate: a 12-byte call through a register.
    let mut orig_code = head.to_vec();
    orig_code.extend_from_slice(&[0xe8, 0xf3, 0x01, 0x00, 0x00]); // call ADDR+0x208
    orig_code.extend(tail(7));
    let recomp_code = |result: u8| -> Vec<u8> {
        let mut code = head.to_vec();
        code.extend_from_slice(&[0x48, 0xb8]); // mov rax, imm64
        code.extend_from_slice(&(ADDR + 0x208).to_le_bytes());
        code.extend_from_slice(&[0xff, 0xd0]); // call rax
        code.extend(tail(result));
        code
    };
    let same = check_method(&orig_code, &recomp_code(7), "void");
    assert_eq!(same.verdict, "equivalent", "{same:?}");
    assert_eq!(same.coverage, 1.0);
    let wrong = check_method(&orig_code, &recomp_code(8), "void");
    assert_eq!(wrong.verdict, "differs", "{wrong:?}");
}

#[test]
fn guided_seeding_tries_every_case_of_a_jump_table() {
    // `switch (this->kind - 0x26)` with eight cases through a jump table: the block of case 5
    // runs only when the field holds 0x2b, which no compare of the function names.
    let code = |result: u8| -> (Vec<u8>, usize) {
        let mut code: Vec<u8> = vec![
            0x8b, 0x41, 0x18, // mov eax, [rcx+0x18]
            0x83, 0xc0, 0xda, // add eax, -0x26
            0x83, 0xf8, 0x07, // cmp eax, 7
            0x77, 0x43, // ja default
            0x4c, 0x8d, 0x1d, 0x3f, 0x00, 0x00, 0x00, // lea r11, [rip+0x3f]: the table
            0x48, 0x98, // cdqe
            0x4d, 0x63, 0x14, 0x83, // movsxd r10, dword ptr [r11+rax*4]
            0x4d, 0x01, 0xda, // add r10, r11
            0x41, 0xff, 0xe2, // jmp r10
        ];
        for case in 0..8u8 {
            let value = if case == 5 { result } else { case + 1 };
            code.extend_from_slice(&[0xb8, value, 0x00, 0x00, 0x00, 0xc3]); // mov eax, value; ret
        }
        code.extend_from_slice(&[0x31, 0xc0, 0xc3]); // default: xor eax, eax; ret
        let size = code.len();
        for case in 0..8i32 {
            code.extend_from_slice(&(0x1e + 6 * case - size as i32).to_le_bytes());
        }
        (code, size)
    };
    let (orig_code, size) = code(40);
    let same = check_method_sized(&orig_code, size, &code(40).0, "void");
    assert_eq!(same.verdict, "equivalent", "{same:?}");
    assert_eq!(same.coverage, 1.0);
    // A candidate that differs only in case 5 is caught.
    let wrong = check_method_sized(&orig_code, size, &code(41).0, "void");
    assert_eq!(wrong.verdict, "differs", "{wrong:?}");
}

#[test]
fn guided_seeding_turns_a_branch_on_a_computed_float_by_trial() {
    // The middle block runs only while the cube of a field lies between two limits, about
    // 23.11 to 23.14 for the field: no value the function names, and nothing random finds it.
    let code = |result: u8| -> (Vec<u8>, usize) {
        let mut code: Vec<u8> = vec![
            0xf3, 0x0f, 0x10, 0x41, 0x10, // movss xmm0, [rcx+0x10]
            0x0f, 0x28, 0xc8, // movaps xmm1, xmm0
            0xf3, 0x0f, 0x59, 0xc1, // mulss xmm0, xmm1
            0xf3, 0x0f, 0x59, 0xc1, // mulss xmm0, xmm1
            0x0f, 0x2f, 0x05, 0x14, 0x00, 0x00,
            0x00, // comiss xmm0, [rip+0x14]: the lower limit
            0x76, 0x0f, // jbe N
            0x0f, 0x2f, 0x05, 0x0f, 0x00, 0x00,
            0x00, // comiss xmm0, [rip+0x0f]: the upper limit
            0x73, 0x06, // jae N
            0xb8, result, 0x00, 0x00, 0x00, 0xc3, // mov eax, result; ret
            0x31, 0xc0, 0xc3, // N: xor eax, eax; ret
        ];
        let size = code.len();
        code.extend_from_slice(&12345.0f32.to_le_bytes());
        code.extend_from_slice(&12400.0f32.to_le_bytes());
        (code, size)
    };
    let (orig_code, size) = code(7);
    let same = check_method_sized(&orig_code, size, &code(7).0, "void");
    assert_eq!(same.verdict, "equivalent", "{same:?}");
    assert_eq!(same.coverage, 1.0);
    // A candidate that differs only between the limits is caught.
    let wrong = check_method_sized(&orig_code, size, &code(8).0, "void");
    assert_eq!(wrong.verdict, "differs", "{wrong:?}");
}

/// A function that clears a field of a local object, hands the object to a callee and tests
/// the field: the game's code, and a candidate that keeps the object 0x10 higher in a larger
/// frame, tests the field at `tested` of its own frame and returns `result` behind the test.
fn cleared_field_codes(tested: u8, result: u8) -> (Vec<u8>, Vec<u8>) {
    let orig_code: Vec<u8> = vec![
        0x48, 0x83, 0xec, 0x58, // sub rsp, 0x58
        0x48, 0xc7, 0x44, 0x24, 0x48, 0x00, 0x00, 0x00, 0x00, // mov qword ptr [rsp+0x48], 0
        0x48, 0x8d, 0x4c, 0x24, 0x20, // lea rcx, [rsp+0x20]
        0xe8, 0xf1, 0x01, 0x00, 0x00, // call ADDR+0x208
        0x48, 0x8b, 0x54, 0x24, 0x48, // mov rdx, [rsp+0x48]
        0x48, 0x85, 0xd2, // test rdx, rdx
        0x74, 0x0a, // je +10
        0xb8, 0x07, 0x00, 0x00, 0x00, // mov eax, 7
        0x48, 0x83, 0xc4, 0x58, // add rsp, 0x58
        0xc3, // ret
        0x31, 0xc0, // xor eax, eax
        0x48, 0x83, 0xc4, 0x58, // add rsp, 0x58
        0xc3, // ret
    ];
    let mut recomp_code: Vec<u8> = vec![
        0x48, 0x83, 0xec, 0x68, // sub rsp, 0x68
        0x48, 0xc7, 0x44, 0x24, tested, 0x00, 0x00, 0x00,
        0x00, // mov qword ptr [rsp+tested], 0
        0x48, 0x8d, 0x4c, 0x24, 0x30, // lea rcx, [rsp+0x30]
        0x48, 0xb8, // mov rax, imm64
    ];
    recomp_code.extend_from_slice(&(ADDR + 0x208).to_le_bytes());
    recomp_code.extend_from_slice(&[
        0xff, 0xd0, // call rax
        0x48, 0x8b, 0x54, 0x24, tested, // mov rdx, [rsp+tested]
        0x48, 0x85, 0xd2, // test rdx, rdx
        0x74, 0x0a, // je +10
        0xb8, result, 0x00, 0x00, 0x00, // mov eax, result
        0x48, 0x83, 0xc4, 0x68, // add rsp, 0x68
        0xc3, // ret
        0x31, 0xc0, // xor eax, eax
        0x48, 0x83, 0xc4, 0x68, // add rsp, 0x68
        0xc3, // ret
    ]);
    (orig_code, recomp_code)
}

#[test]
fn guided_seeding_fills_a_field_the_function_cleared_before_the_call() {
    // The field lies 0x28 bytes into the object, past what a stand-in call fills unasked, and
    // the function cleared it itself before the call: the shape of a local object a getter
    // fills, whose destructor then frees what the getter put there.
    let (orig_code, same_code) = cleared_field_codes(0x58, 7);
    let same = check_method(&orig_code, &same_code, "void");
    assert_eq!(same.verdict, "equivalent", "{same:?}");
    assert_eq!(same.coverage, 1.0);
    // A candidate that differs behind the test is not accepted. The fill is a guess about the
    // game's frame, so the run that shows the difference is dropped, and the code behind the
    // test stays unreached.
    let (_, wrong_code) = cleared_field_codes(0x58, 8);
    let wrong = check_method(&orig_code, &wrong_code, "void");
    assert_eq!(wrong.verdict, "not-covered", "{wrong:?}");
    assert!(wrong.coverage < 1.0, "{wrong:?}");
}

#[test]
fn a_field_the_candidate_keeps_elsewhere_is_not_filled() {
    // The candidate clears and tests a slot 0x20 bytes into the object it passes, not 0x28: its
    // run does not bear the fill out, so the fill is not tried and the test stays unreached.
    let (orig_code, other_code) = cleared_field_codes(0x50, 7);
    let other = check_method(&orig_code, &other_code, "void");
    assert_ne!(other.verdict, "equivalent", "{other:?}");
    assert_ne!(other.verdict, "differs", "{other:?}");
    assert!(other.coverage < 1.0, "{other:?}");
}

#[test]
fn guided_seeding_solves_a_cell_a_constant_apart_from_the_tested_value() {
    // The test is on the cell's value plus 0x10 (the text of a counted string, or none): only
    // the one value -0x10 in the cell goes the other way.
    let code = |result: u8| -> Vec<u8> {
        vec![
            0x48, 0x8b, 0x01, // mov rax, [rcx]
            0x48, 0x8d, 0x50, 0x10, // lea rdx, [rax+0x10]
            0x48, 0x85, 0xd2, // test rdx, rdx
            0x75, 0x06, // jne +6
            0xb8, result, 0x00, 0x00, 0x00, // mov eax, result
            0xc3, // ret
            0x31, 0xc0, // xor eax, eax
            0xc3, // ret
        ]
    };
    let same = check_method(&code(7), &code(7), "void");
    assert_eq!(same.verdict, "equivalent", "{same:?}");
    assert_eq!(same.coverage, 1.0);
    let wrong = check_method(&code(7), &code(8), "void");
    assert_eq!(wrong.verdict, "differs", "{wrong:?}");
}

#[test]
fn guided_seeding_finds_a_compare_that_stands_far_before_its_jump() {
    // Five register loads stand between the compare and the jump that reads its flags, and the
    // compared constant is a sum no instruction holds.
    let code = |result: u8| -> Vec<u8> {
        vec![
            0x8b, 0x01, // mov eax, [rcx]
            0xba, 0x00, 0x00, 0x2c, 0x4d, // mov edx, 0x4d2c0000
            0x81, 0xc2, 0x57, 0x13, 0x00, 0x00, // add edx, 0x1357
            0x39, 0xd0, // cmp eax, edx
            0xba, 0x01, 0x00, 0x00, 0x00, // mov edx, 1
            0x41, 0xb8, 0x02, 0x00, 0x00, 0x00, // mov r8d, 2
            0x41, 0xb9, 0x03, 0x00, 0x00, 0x00, // mov r9d, 3
            0x41, 0xba, 0x04, 0x00, 0x00, 0x00, // mov r10d, 4
            0x41, 0xbb, 0x05, 0x00, 0x00, 0x00, // mov r11d, 5
            0x75, 0x06, // jne +6
            0xb8, result, 0x00, 0x00, 0x00, // mov eax, result
            0xc3, // ret
            0x31, 0xc0, // xor eax, eax
            0xc3, // ret
        ]
    };
    let same = check_method(&code(7), &code(7), "void");
    assert_eq!(same.verdict, "equivalent", "{same:?}");
    assert_eq!(same.coverage, 1.0);
    let wrong = check_method(&code(7), &code(8), "void");
    assert_eq!(wrong.verdict, "differs", "{wrong:?}");
}

#[test]
fn guided_seeding_finds_the_way_back_when_the_turning_value_changes_an_earlier_test() {
    // The value that turns the last jump (a constant in `[rcx+0x18]`) also selects which cell
    // the test before it compares, with no block of its own: the run then leaves at that test,
    // and only a second cell set to agree brings it back.
    let code = |result: u8| -> Vec<u8> {
        vec![
            0x8b, 0x41, 0x18, // mov eax, [rcx+0x18]
            0x8b, 0x51, 0x30, // mov edx, [rcx+0x30]
            0x81, 0xc2, 0x21, 0x43, 0x00, 0x00, // add edx, 0x4321
            0x44, 0x8b, 0x41, 0x34, // mov r8d, [rcx+0x34]
            0x3d, 0x34, 0x12, 0x5a, 0x5a, // cmp eax, 0x5a5a1234
            0x41, 0x0f, 0x45, 0xd0, // cmovne edx, r8d
            0x3b, 0x51, 0x28, // cmp edx, [rcx+0x28]
            0x75, 0x13, // jne out
            0x3d, 0x34, 0x12, 0x5a, 0x5a, // cmp eax, 0x5a5a1234
            0x74, 0x06, // je special
            0xb8, 0x01, 0x00, 0x00, 0x00, // mov eax, 1
            0xc3, // ret
            0xb8, result, 0x00, 0x00, 0x00, // special: mov eax, result
            0xc3, // ret
            0x31, 0xc0, // out: xor eax, eax
            0xc3, // ret
        ]
    };
    let same = check_method(&code(7), &code(7), "void");
    assert_eq!(same.verdict, "equivalent", "{same:?}");
    assert_eq!(same.coverage, 1.0);
    let wrong = check_method(&code(7), &code(8), "void");
    assert_eq!(wrong.verdict, "differs", "{wrong:?}");
}

#[test]
fn guided_seeding_starts_a_product_from_values_that_are_not_zero() {
    // The middle block runs only while the product of four fields lies between 50 and 200.
    // Where any of them is zero, no change of another one moves the product.
    let code = |result: u8| -> (Vec<u8>, usize) {
        let mut code: Vec<u8> = vec![
            0xf3, 0x0f, 0x10, 0x41, 0x10, // movss xmm0, [rcx+0x10]
            0xf3, 0x0f, 0x59, 0x41, 0x14, // mulss xmm0, [rcx+0x14]
            0xf3, 0x0f, 0x59, 0x41, 0x18, // mulss xmm0, [rcx+0x18]
            0xf3, 0x0f, 0x59, 0x41, 0x1c, // mulss xmm0, [rcx+0x1c]
            0x0f, 0x2f, 0x05, 0x14, 0x00, 0x00,
            0x00, // comiss xmm0, [rip+0x14]: the lower limit
            0x72, 0x0f, // jb N
            0x0f, 0x2f, 0x05, 0x0f, 0x00, 0x00,
            0x00, // comiss xmm0, [rip+0x0f]: the upper limit
            0x73, 0x06, // jae N
            0xb8, result, 0x00, 0x00, 0x00, 0xc3, // mov eax, result; ret
            0x31, 0xc0, 0xc3, // N: xor eax, eax; ret
        ];
        let size = code.len();
        code.extend_from_slice(&50.0f32.to_le_bytes());
        code.extend_from_slice(&200.0f32.to_le_bytes());
        (code, size)
    };
    let (orig_code, size) = code(7);
    let same = check_method_sized(&orig_code, size, &code(7).0, "void");
    assert_eq!(same.verdict, "equivalent", "{same:?}");
    assert_eq!(same.coverage, 1.0);
    let wrong = check_method_sized(&orig_code, size, &code(8).0, "void");
    assert_eq!(wrong.verdict, "differs", "{wrong:?}");
}

#[test]
fn guided_seeding_takes_another_history_for_a_flag_set_on_one_way() {
    // The last jump tests a flag that is cleared at the top and set only where two fields are a
    // constant apart, a sum no instruction holds: the test leads back to no input, and no value
    // the function names sets the flag. With the flag set, the test between compares another cell, so the run leaves
    // there until that cell agrees too.
    let code = |result: u8| -> Vec<u8> {
        vec![
            0x31, 0xc0, // xor eax, eax
            0x44, 0x8b, 0x49, 0x10, // mov r9d, [rcx+0x10]
            0x41, 0xba, 0x00, 0x00, 0x2c, 0x4d, // mov r10d, 0x4d2c0000
            0x41, 0x81, 0xc2, 0x57, 0x13, 0x00, 0x00, // add r10d, 0x1357
            0x45, 0x01, 0xd1, // add r9d, r10d
            0x44, 0x3b, 0x49, 0x20, // cmp r9d, [rcx+0x20]
            0x75, 0x02, // jne skip
            0xb0, 0x01, // mov al, 1
            // skip: four jumps that decide nothing stand between the flag and the test.
            0x39, 0xc9, 0x74, 0x00, // cmp ecx, ecx; je +0
            0x39, 0xc9, 0x74, 0x00, // cmp ecx, ecx; je +0
            0x39, 0xc9, 0x74, 0x00, // cmp ecx, ecx; je +0
            0x39, 0xc9, 0x74, 0x00, // cmp ecx, ecx; je +0
            0x8b, 0x51, 0x14, // mov edx, [rcx+0x14]
            0x44, 0x8b, 0x41, 0x18, // mov r8d, [rcx+0x18]
            0x41, 0x81, 0xc0, 0x21, 0x43, 0x00, 0x00, // add r8d, 0x4321
            0x84, 0xc0, // test al, al
            0x41, 0x0f, 0x45, 0xd0, // cmovne edx, r8d
            0x3b, 0x51, 0x1c, // cmp edx, [rcx+0x1c]
            0x75, 0x10, // jne out
            0x84, 0xc0, // test al, al
            0x74, 0x06, // je plain
            0xb8, result, 0x00, 0x00, 0x00, 0xc3, // mov eax, result; ret
            0xb8, 0x02, 0x00, 0x00, 0x00, 0xc3, // plain: mov eax, 2; ret
            0x31, 0xc0, 0xc3, // out: xor eax, eax; ret
        ]
    };
    let same = check_method(&code(7), &code(7), "void");
    assert_eq!(same.verdict, "equivalent", "{same:?}");
    assert_eq!(same.coverage, 1.0);
    let wrong = check_method(&code(7), &code(8), "void");
    assert_eq!(wrong.verdict, "differs", "{wrong:?}");
}

#[test]
fn guided_seeding_mends_a_run_that_faults_behind_the_jump_it_turns() {
    // Behind two tests (a field that is zero in some runs, and a constant no instruction
    // holds) the function counts up through the results of calls to three callees. A stand-in's
    // answer is seldom a pointer to memory that can be written, so the run faults there until
    // each call answers with an object; one answer for all calls of one callee mends one of
    // the three.
    const HEAD: usize = 24;
    let build = |result: u8, call: &dyn Fn(usize, u64) -> Vec<u8>| -> Vec<u8> {
        let mut body: Vec<u8> = Vec::new();
        for (slot, callee) in [(0x08u8, 0x208), (0x10, 0x218)] {
            body.extend(call(HEAD + body.len(), callee));
            body.extend([0x48, 0x89, 0x44, 0x24, slot]); // mov [rsp+slot], rax
        }
        body.extend(call(HEAD + body.len(), 0x228));
        body.extend([0xf0, 0xff, 0x40, 0x08]); // lock inc dword [rax+8]
        for slot in [0x08u8, 0x10] {
            body.extend([0x48, 0x8b, 0x44, 0x24, slot]); // mov rax, [rsp+slot]
            body.extend([0xf0, 0xff, 0x40, 0x08]); // lock inc dword [rax+8]
        }
        body.extend([0xb8, result, 0x00, 0x00, 0x00, 0xc3]); // mov eax, result; ret
        let out = HEAD + body.len();
        let mut code: Vec<u8> = vec![
            0x83,
            0x79,
            0x24,
            0x00, // cmp dword [rcx+0x24], 0
            0x75,
            (out - 6) as u8, // jne out
            0x8b,
            0x41,
            0x10, // mov eax, [rcx+0x10]
            0xba,
            0x00,
            0x00,
            0x2c,
            0x4d, // mov edx, 0x4d2c0000
            0x81,
            0xc2,
            0x57,
            0x13,
            0x00,
            0x00, // add edx, 0x1357
            0x39,
            0xd0, // cmp eax, edx
            0x75,
            (out - HEAD) as u8, // jne out
        ];
        code.extend(body);
        code.extend([0x31, 0xc0, 0xc3]); // out: xor eax, eax; ret
        code
    };
    // The game calls its callees by displacement, the candidate through a register.
    let near = |at: usize, callee: u64| -> Vec<u8> {
        let mut call = vec![0xe8];
        call.extend((callee as i32 - (at as i32 + 5)).to_le_bytes());
        call
    };
    let far = |_at: usize, callee: u64| -> Vec<u8> {
        let mut call = vec![0x48, 0xb8]; // mov rax, imm64
        call.extend((ADDR + callee).to_le_bytes());
        call.extend([0xff, 0xd0]); // call rax
        call
    };
    let orig_code = build(7, &near);
    let same = check_method(&orig_code, &build(7, &far), "void");
    assert_eq!(same.verdict, "equivalent", "{same:?}");
    assert_eq!(same.coverage, 1.0);
    let wrong = check_method(&orig_code, &build(8, &far), "void");
    assert_eq!(wrong.verdict, "differs", "{wrong:?}");
}

#[test]
fn guided_seeding_turns_a_jump_that_leads_out_of_the_function() {
    // The last test of a `switch` on the function's argument ends in a tail jump: every value
    // but 0x1236 leaves the function there, and the block behind the jump runs for that one.
    let orig_code = |result: u8| -> Vec<u8> {
        vec![
            0x81, 0xea, 0x34, 0x12, 0x00, 0x00, // sub edx, 0x1234
            0x74, 0x0f, // je A
            0x83, 0xfa, 0x02, // cmp edx, 2
            0x0f, 0x85, 0xf7, 0x01, 0x00, 0x00, // jne ADDR+0x208
            0xb8, result, 0x00, 0x00, 0x00, 0xc3, // mov eax, result; ret
            0x31, 0xc0, 0xc3, // A: xor eax, eax; ret
        ]
    };
    let recomp_code = |result: u8| -> Vec<u8> {
        let mut code: Vec<u8> = vec![
            0x81, 0xea, 0x34, 0x12, 0x00, 0x00, // sub edx, 0x1234
            0x74, 0x17, // je A
            0x83, 0xfa, 0x02, // cmp edx, 2
            0x74, 0x0c, // je B
            0x48, 0xb8, // mov rax, imm64
        ];
        code.extend_from_slice(&(ADDR + 0x208).to_le_bytes());
        code.extend_from_slice(&[
            0xff, 0xe0, // jmp rax
            0xb8, result, 0x00, 0x00, 0x00, 0xc3, // B: mov eax, result; ret
            0x31, 0xc0, 0xc3, // A: xor eax, eax; ret
        ]);
        code
    };
    let same = check_method(&orig_code(7), &recomp_code(7), "int");
    assert_eq!(same.verdict, "equivalent", "{same:?}");
    assert_eq!(same.coverage, 1.0);
    // A candidate that differs only behind the jump is caught.
    let wrong = check_method(&orig_code(7), &recomp_code(8), "int");
    assert_eq!(wrong.verdict, "differs", "{wrong:?}");
}
