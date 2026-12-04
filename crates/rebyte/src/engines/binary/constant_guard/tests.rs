use iced_x86::Register;

use super::{ConstantGuards, ConstantJump, GuardKind, HandedObjects};
use crate::engines::binary::signature::{Signature, Slot, SlotKind};

const BASE: u64 = 0x1_4000_1000;

fn analyze(bytes: &[u8]) -> ConstantGuards {
    ConstantGuards::analyze(bytes, BASE, &|_| None).expect("the function decodes")
}

#[test]
fn a_register_cleared_before_its_test_makes_the_jump_go_one_way() {
    let code = [
        0x31, 0xdb, // 0: xor ebx, ebx
        0x48, 0x85, 0xdb, // 2: test rbx, rbx
        0x74, 0x05, // 5: je 0xc
        0xb8, 0x01, 0x00, 0x00, 0x00, // 7: mov eax, 1
        0xc3, // c: ret
    ];
    let guards = analyze(&code);
    let jump = ConstantJump {
        address: BASE + 5,
        register: Register::RBX,
        value: 0,
        taken: true,
        kind: GuardKind::Constant,
    };
    assert_eq!(guards.constant_jumps(), vec![jump]);
    assert_eq!(guards.unreachable(), vec![BASE + 7]);
    assert_eq!(guards.guard_of(BASE + 7, GuardKind::Constant), Some(jump));
    assert_eq!(guards.guard_of(BASE + 0xc, GuardKind::Constant), None);
}

#[test]
fn a_register_set_on_one_path_proves_nothing() {
    let code = [
        0x31, 0xdb, // 0: xor ebx, ebx
        0x85, 0xc9, // 2: test ecx, ecx
        0x74, 0x02, // 4: je 8
        0x89, 0xcb, // 6: mov ebx, ecx
        0x48, 0x85, 0xdb, // 8: test rbx, rbx
        0x74, 0x05, // b: je 0x12
        0xb8, 0x01, 0x00, 0x00, 0x00, // d: mov eax, 1
        0xc3, // 12: ret
    ];
    let guards = analyze(&code);
    assert!(guards.constant_jumps().is_empty());
    assert!(guards.unreachable().is_empty());
}

#[test]
fn a_call_keeps_a_saved_register_and_loses_a_volatile_one() {
    let code = [
        0x31, 0xdb, // 0: xor ebx, ebx
        0x31, 0xc0, // 2: xor eax, eax
        0xe8, 0x00, 0x00, 0x00, 0x00, // 4: call 9
        0x48, 0x85, 0xc0, // 9: test rax, rax
        0x74, 0x02, // c: je 0x10
        0x90, 0x90, // e: nop, nop
        0x48, 0x85, 0xdb, // 10: test rbx, rbx
        0x75, 0x02, // 13: jne 0x17
        0x90, 0x90, // 15: nop, nop
        0xc3, // 17: ret
    ];
    let guards = analyze(&code);
    assert_eq!(
        guards.constant_jumps(),
        vec![ConstantJump {
            address: BASE + 0x13,
            register: Register::RBX,
            value: 0,
            taken: false,
            kind: GuardKind::Constant,
        }]
    );
    // The jump's target is also where the code below it falls to, so it can still run.
    assert!(guards.unreachable().is_empty());
}

#[test]
fn a_copied_constant_decides_a_compare_with_a_number() {
    let code = [
        0xbf, 0xff, 0xff, 0xff, 0xff, // 0: mov edi, 0xffffffff
        0x89, 0xf8, // 5: mov eax, edi
        0x83, 0xf8, 0x01, // 7: cmp eax, 1
        0x75, 0x03, // a: jne 0xf
        0x90, 0x90, 0x90, // c: nop, nop, nop
        0xc3, // f: ret
    ];
    let guards = analyze(&code);
    assert_eq!(
        guards.constant_jumps(),
        vec![ConstantJump {
            address: BASE + 0xa,
            register: Register::RAX,
            value: 0xffff_ffff,
            taken: true,
            kind: GuardKind::Constant,
        }]
    );
    assert_eq!(
        guards.unreachable(),
        vec![BASE + 0xc, BASE + 0xd, BASE + 0xe]
    );
}

#[test]
fn an_exchange_with_memory_changes_the_register() {
    let code = [
        0xbf, 0xff, 0xff, 0xff, 0xff, // 0: mov edi, 0xffffffff
        0x89, 0xf8, // 5: mov eax, edi
        0xf0, 0x0f, 0xc1, 0x02, // 7: lock xadd dword ptr [rdx], eax
        0x83, 0xf8, 0x01, // b: cmp eax, 1
        0x75, 0x01, // e: jne 0x11
        0x90, // 10: nop
        0xc3, // 11: ret
    ];
    assert!(analyze(&code).constant_jumps().is_empty());
}

#[test]
fn a_write_to_part_of_the_register_proves_nothing() {
    let code = [
        0x31, 0xdb, // 0: xor ebx, ebx
        0xb3, 0x01, // 2: mov bl, 1
        0x48, 0x85, 0xdb, // 4: test rbx, rbx
        0x74, 0x01, // 7: je 0xa
        0x90, // 9: nop
        0xc3, // a: ret
    ];
    assert!(analyze(&code).constant_jumps().is_empty());
}

#[test]
fn a_loop_that_leaves_the_register_alone_keeps_the_proof() {
    let code = [
        0x31, 0xdb, // 0: xor ebx, ebx
        0x48, 0x85, 0xdb, // 2: test rbx, rbx
        0x74, 0x01, // 5: je 8
        0x90, // 7: nop
        0xff, 0xc9, // 8: dec ecx
        0x75, 0xf6, // a: jne 2
        0xc3, // c: ret
    ];
    let guards = analyze(&code);
    assert_eq!(guards.constant_jumps().len(), 1);
    assert_eq!(guards.unreachable(), vec![BASE + 7]);
}

#[test]
fn a_loop_that_changes_the_register_ends_the_proof() {
    let code = [
        0x31, 0xdb, // 0: xor ebx, ebx
        0x48, 0x85, 0xdb, // 2: test rbx, rbx
        0x74, 0x01, // 5: je 8
        0x90, // 7: nop
        0xff, 0xc3, // 8: inc ebx
        0xff, 0xc9, // a: dec ecx
        0x75, 0xf4, // c: jne 2
        0xc3, // e: ret
    ];
    assert!(analyze(&code).constant_jumps().is_empty());
}

#[test]
fn the_callers_value_and_a_jump_through_a_register_are_not_followed() {
    let tests_an_argument = [
        0x48, 0x85, 0xdb, // 0: test rbx, rbx
        0x74, 0x01, // 3: je 6
        0x90, // 5: nop
        0xc3, // 6: ret
    ];
    assert!(analyze(&tests_an_argument).constant_jumps().is_empty());
    let jumps_through_rax = [0x31, 0xdb, 0xff, 0xe0]; // xor ebx, ebx; jmp rax
    assert!(ConstantGuards::analyze(&jumps_through_rax, BASE, &|_| None).is_none());
}

/// `sub rsp, 0x28`, the given load of `rdi` or `rdx`, a `lea rax` of a stack address, the
/// compare, `jne` over one `inc eax`, and the way out.
fn compare_with_a_stack_address(pointer: &[u8], stack_offset: u8, compare: &[u8]) -> Vec<u8> {
    let mut code = vec![0x48, 0x83, 0xec, 0x28]; // sub rsp, 0x28
    code.extend_from_slice(pointer);
    code.extend_from_slice(&[0x48, 0x8d, 0x44, 0x24, stack_offset]); // lea rax, [rsp + n]
    code.extend_from_slice(compare);
    code.extend_from_slice(&[0x75, 0x02, 0xff, 0xc0]); // jne +2; inc eax
    code.extend_from_slice(&[0x48, 0x83, 0xc4, 0x28, 0xc3]); // add rsp, 0x28; ret
    code
}

const CMP_RDI_RAX: [u8; 3] = [0x48, 0x3b, 0xf8];

#[test]
fn an_argument_is_never_the_address_of_an_own_local() {
    // lea rdi, [rcx + 0x10]
    let code = compare_with_a_stack_address(&[0x48, 0x8d, 0x79, 0x10], 0x20, &CMP_RDI_RAX);
    let guards = analyze(&code);
    let jump = ConstantJump {
        address: BASE + 0x10,
        register: Register::RAX,
        value: 0,
        taken: true,
        kind: GuardKind::OwnFrame,
    };
    assert_eq!(guards.constant_jumps(), vec![jump]);
    // Only the calling convention rules the `inc eax` out, so the plain list leaves it in.
    assert!(guards.unreachable().is_empty());
    assert_eq!(
        guards.unreachable_for_conforming_callers(),
        vec![BASE + 0x12]
    );
    assert_eq!(
        guards.guard_of(BASE + 0x12, GuardKind::OwnFrame),
        Some(jump)
    );
    assert_eq!(guards.guard_of(BASE + 0x12, GuardKind::Constant), None);
}

#[test]
fn a_constant_added_in_place_leaves_the_pointer_the_callers() {
    // mov rdi, rcx; add rdi, 0x1bf8
    let member = [0x48, 0x8b, 0xf9, 0x48, 0x81, 0xc7, 0xf8, 0x1b, 0x00, 0x00];
    let code = compare_with_a_stack_address(&member, 0x20, &CMP_RDI_RAX);
    let jumps = analyze(&code).constant_jumps();
    assert_eq!(jumps.len(), 1, "{jumps:?}");
    assert_eq!(jumps[0].kind, GuardKind::OwnFrame);
    // mov rdi, rcx; add rdi, rdx: with a register added it may point anywhere.
    let indexed = [0x48, 0x8b, 0xf9, 0x48, 0x03, 0xfa];
    let code = compare_with_a_stack_address(&indexed, 0x20, &CMP_RDI_RAX);
    assert!(analyze(&code).constant_jumps().is_empty());
}

#[test]
fn a_pointer_read_from_memory_counts_only_before_a_stack_address_is_taken() {
    // mov rdi, [rcx + 0x10], then the `lea` of the compare: nothing can have stored the
    // address of a local yet.
    let load = [0x48, 0x8b, 0x79, 0x10];
    let code = compare_with_a_stack_address(&load, 0x20, &CMP_RDI_RAX);
    let jumps = analyze(&code).constant_jumps();
    assert_eq!(jumps.len(), 1, "{jumps:?}");
    assert_eq!(jumps[0].kind, GuardKind::OwnFrame);
    // lea rdx, [rsp + 0x20]; call +0; then the load: the callee got the address of a local
    // and may have stored it where the load reads.
    let mut after_a_call = vec![0x48, 0x8d, 0x54, 0x24, 0x20, 0xe8, 0, 0, 0, 0];
    after_a_call.extend_from_slice(&load);
    let code = compare_with_a_stack_address(&after_a_call, 0x20, &CMP_RDI_RAX);
    assert!(analyze(&code).constant_jumps().is_empty());
    // mov rdx, rsp before the load: a copy of the stack pointer is such an address too.
    let mut after_a_copy = vec![0x48, 0x89, 0xe2];
    after_a_copy.extend_from_slice(&load);
    let code = compare_with_a_stack_address(&after_a_copy, 0x20, &CMP_RDI_RAX);
    assert!(analyze(&code).constant_jumps().is_empty());
}

#[test]
fn an_address_above_the_entry_stack_pointer_is_not_an_own_local() {
    // lea rdi, [rcx + 0x10]; the stack address lies in the home space of the caller's frame.
    let code = compare_with_a_stack_address(&[0x48, 0x8d, 0x79, 0x10], 0x30, &CMP_RDI_RAX);
    assert!(analyze(&code).constant_jumps().is_empty());
}

#[test]
fn a_call_ends_what_is_known_of_a_volatile_register() {
    // call +0, then `cmp rdx, rax`: the callee may have left anything in rdx.
    let code = compare_with_a_stack_address(&[0xe8, 0, 0, 0, 0], 0x20, &[0x48, 0x3b, 0xd0]);
    assert!(analyze(&code).constant_jumps().is_empty());
}

#[test]
fn a_cell_filled_and_loaded_in_a_straight_line_decides_the_test() {
    let code = [
        0x31, 0xff, // 0: xor edi, edi
        0x48, 0x89, 0x79, 0x20, // 2: mov [rcx+0x20], rdi
        0x89, 0x79, 0x28, // 6: mov [rcx+0x28], edi
        0x48, 0x89, 0x51, 0x08, // 9: mov [rcx+8], rdx
        0x48, 0x8b, 0x51, 0x20, // d: mov rdx, [rcx+0x20]
        0x48, 0x85, 0xd2, // 11: test rdx, rdx
        0x74, 0x01, // 14: je 0x17
        0x90, // 16: nop
        0xc3, // 17: ret
    ];
    let guards = analyze(&code);
    let jump = ConstantJump {
        address: BASE + 0x14,
        register: Register::RCX,
        value: 0,
        taken: true,
        kind: GuardKind::StoredConstant,
    };
    assert_eq!(guards.constant_jumps(), vec![jump]);
    assert_eq!(guards.unreachable(), vec![BASE + 0x16]);
    assert_eq!(
        guards.guard_of(BASE + 0x16, GuardKind::Constant),
        Some(jump)
    );
}

#[test]
fn a_cell_compared_right_after_its_store_decides_the_jump() {
    let code = [
        0x48, 0xc7, 0x41, 0x20, 0x00, 0x00, 0x00, 0x00, // 0: mov qword ptr [rcx+0x20], 0
        0x48, 0x83, 0x79, 0x20, 0x00, // 8: cmp qword ptr [rcx+0x20], 0
        0x74, 0x01, // d: je 0x10
        0x90, // f: nop
        0xc3, // 10: ret
    ];
    let guards = analyze(&code);
    assert_eq!(
        guards.constant_jumps(),
        vec![ConstantJump {
            address: BASE + 0xd,
            register: Register::RCX,
            value: 0,
            taken: true,
            kind: GuardKind::StoredConstant,
        }]
    );
    assert_eq!(guards.unreachable(), vec![BASE + 0xf]);
}

#[test]
fn a_store_through_another_register_between_proves_nothing() {
    let code = [
        0x31, 0xff, // 0: xor edi, edi
        0x48, 0x89, 0x79, 0x20, // 2: mov [rcx+0x20], rdi
        0x48, 0x89, 0x42, 0x08, // 6: mov [rdx+8], rax
        0x48, 0x83, 0x79, 0x20, 0x00, // a: cmp qword ptr [rcx+0x20], 0
        0x74, 0x01, // f: je 0x12
        0x90, // 11: nop
        0xc3, // 12: ret
    ];
    assert!(analyze(&code).constant_jumps().is_empty());
}

#[test]
fn a_store_that_overlaps_the_cell_between_proves_nothing() {
    let code = [
        0x31, 0xff, // 0: xor edi, edi
        0x48, 0x89, 0x79, 0x20, // 2: mov [rcx+0x20], rdi
        0x89, 0x41, 0x24, // 6: mov [rcx+0x24], eax
        0x48, 0x8b, 0x51, 0x20, // 9: mov rdx, [rcx+0x20]
        0x48, 0x85, 0xd2, // d: test rdx, rdx
        0x74, 0x01, // 10: je 0x13
        0x90, // 12: nop
        0xc3, // 13: ret
    ];
    assert!(analyze(&code).constant_jumps().is_empty());
}

#[test]
fn a_call_between_store_and_compare_proves_nothing() {
    let code = [
        0x48, 0xc7, 0x43, 0x20, 0x00, 0x00, 0x00, 0x00, // 0: mov qword ptr [rbx+0x20], 0
        0xe8, 0x00, 0x00, 0x00, 0x00, // 8: call 0xd
        0x48, 0x83, 0x7b, 0x20, 0x00, // d: cmp qword ptr [rbx+0x20], 0
        0x74, 0x01, // 12: je 0x15
        0x90, // 14: nop
        0xc3, // 15: ret
    ];
    assert!(analyze(&code).constant_jumps().is_empty());
}

#[test]
fn a_jump_that_passes_the_store_proves_nothing() {
    let code = [
        0x85, 0xd2, // 0: test edx, edx
        0x74, 0x08, // 2: je 0xc
        0x48, 0xc7, 0x41, 0x20, 0x00, 0x00, 0x00, 0x00, // 4: mov qword ptr [rcx+0x20], 0
        0x48, 0x83, 0x79, 0x20, 0x00, // c: cmp qword ptr [rcx+0x20], 0
        0x74, 0x01, // 11: je 0x14
        0x90, // 13: nop
        0xc3, // 14: ret
    ];
    assert!(analyze(&code).constant_jumps().is_empty());
}

#[test]
fn a_changed_address_register_proves_nothing() {
    let code = [
        0x48, 0xc7, 0x41, 0x20, 0x00, 0x00, 0x00, 0x00, // 0: mov qword ptr [rcx+0x20], 0
        0x48, 0x83, 0xc1, 0x08, // 8: add rcx, 8
        0x48, 0x83, 0x79, 0x20, 0x00, // c: cmp qword ptr [rcx+0x20], 0
        0x74, 0x01, // 11: je 0x14
        0x90, // 13: nop
        0xc3, // 14: ret
    ];
    assert!(analyze(&code).constant_jumps().is_empty());
}

#[test]
fn a_negative_register_shifted_right_stays_below_a_positive_number() {
    let code = [
        0x8b, 0x43, 0x60, // 0: mov eax, [rbx+0x60]
        0x85, 0xc0, // 3: test eax, eax
        0x79, 0x0d, // 5: jns 0x14
        0xd1, 0xf8, // 7: sar eax, 1
        0xba, 0x1f, 0x00, 0x00, 0x00, // 9: mov edx, 0x1f
        0x83, 0xf8, 0x20, // e: cmp eax, 0x20
        0x7c, 0x01, // 11: jl 0x14
        0x90, // 13: nop
        0xc3, // 14: ret
    ];
    let guards = analyze(&code);
    let jump = ConstantJump {
        address: BASE + 0x11,
        register: Register::RAX,
        value: 0x20,
        taken: true,
        kind: GuardKind::KnownSign,
    };
    assert_eq!(guards.constant_jumps(), vec![jump]);
    assert_eq!(guards.unreachable(), vec![BASE + 0x13]);
    assert_eq!(
        guards.guard_of(BASE + 0x13, GuardKind::Constant),
        Some(jump)
    );
}

#[test]
fn a_shift_that_clears_the_sign_proves_nothing() {
    let code = [
        0x8b, 0x43, 0x60, // 0: mov eax, [rbx+0x60]
        0x85, 0xc0, // 3: test eax, eax
        0x79, 0x0d, // 5: jns 0x14
        0xd1, 0xe8, // 7: shr eax, 1
        0xba, 0x1f, 0x00, 0x00, 0x00, // 9: mov edx, 0x1f
        0x83, 0xf8, 0x20, // e: cmp eax, 0x20
        0x7c, 0x01, // 11: jl 0x14
        0x90, // 13: nop
        0xc3, // 14: ret
    ];
    assert!(analyze(&code).constant_jumps().is_empty());
}

#[test]
fn a_second_way_to_the_compare_leaves_the_sign_open() {
    let code = [
        0x85, 0xc9, // 0: test ecx, ecx
        0x74, 0x06, // 2: je 0xa
        0x85, 0xc0, // 4: test eax, eax
        0x79, 0x08, // 6: jns 0x10
        0xd1, 0xf8, // 8: sar eax, 1
        0x83, 0xf8, 0x20, // a: cmp eax, 0x20
        0x7c, 0x01, // d: jl 0x10
        0x90, // f: nop
        0xc3, // 10: ret
    ];
    assert!(analyze(&code).constant_jumps().is_empty());
}

#[test]
fn the_taken_way_of_a_sign_test_fixes_the_sign_too() {
    let code = [
        0x85, 0xc0, // 0: test eax, eax
        0x78, 0x01, // 2: js 5
        0xc3, // 4: ret
        0x83, 0xf8, 0x20, // 5: cmp eax, 0x20
        0x7d, 0x01, // 8: jge 0xb
        0x90, // a: nop
        0xc3, // b: ret
    ];
    assert_eq!(
        analyze(&code).constant_jumps(),
        vec![ConstantJump {
            address: BASE + 8,
            register: Register::RAX,
            value: 0x20,
            taken: false,
            kind: GuardKind::KnownSign,
        }]
    );
}

#[test]
fn a_register_that_is_not_negative_is_above_a_negative_number() {
    let code = [
        0x85, 0xc0, // 0: test eax, eax
        0x78, 0x06, // 2: js 0xa
        0x83, 0xf8, 0xff, // 4: cmp eax, -1
        0x7f, 0x01, // 7: jg 0xa
        0x90, // 9: nop
        0xc3, // a: ret
    ];
    let guards = analyze(&code);
    assert_eq!(
        guards.constant_jumps(),
        vec![ConstantJump {
            address: BASE + 7,
            register: Register::RAX,
            value: 0xffff_ffff,
            taken: true,
            kind: GuardKind::KnownSign,
        }]
    );
    assert_eq!(guards.unreachable(), vec![BASE + 9]);
}

#[test]
fn a_jump_behind_two_that_settled_the_sign_goes_one_way() {
    let code = [
        0x85, 0xc0, // 0: test eax, eax
        0x74, 0x07, // 2: je 0xb
        0x79, 0x05, // 4: jns 0xb
        0x7f, 0x01, // 6: jg 9
        0xc3, // 8: ret
        0x90, 0x90, // 9: nop, nop
        0xc3, // b: ret
    ];
    let guards = analyze(&code);
    let jump = ConstantJump {
        address: BASE + 6,
        register: Register::None,
        value: 0,
        taken: false,
        kind: GuardKind::SettledFlags,
    };
    assert_eq!(guards.constant_jumps(), vec![jump]);
    assert_eq!(guards.unreachable(), vec![BASE + 9, BASE + 0xa]);
    assert_eq!(guards.guard_of(BASE + 9, GuardKind::Constant), Some(jump));
}

#[test]
fn a_jump_the_earlier_one_leaves_open_proves_nothing() {
    let code = [
        0x85, 0xc0, // 0: test eax, eax
        0x74, 0x05, // 2: je 9
        0x7f, 0x01, // 4: jg 7
        0xc3, // 6: ret
        0x90, 0x90, // 7: nop, nop
        0xc3, // 9: ret
    ];
    assert!(analyze(&code).constant_jumps().is_empty());
}

#[test]
fn new_flags_between_the_jumps_prove_nothing() {
    let code = [
        0x85, 0xc0, // 0: test eax, eax
        0x74, 0x09, // 2: je 0xd
        0x79, 0x07, // 4: jns 0xd
        0x85, 0xc9, // 6: test ecx, ecx
        0x7f, 0x01, // 8: jg 0xb
        0xc3, // a: ret
        0x90, 0x90, // b: nop, nop
        0xc3, // d: ret
    ];
    assert!(analyze(&code).constant_jumps().is_empty());
}

#[test]
fn a_float_compare_that_is_not_below_or_equal_is_above() {
    let code = [
        0x0f, 0x2f, 0xc1, // 0: comiss xmm0, xmm1
        0x76, 0x05, // 3: jbe 0xa
        0x77, 0x01, // 5: ja 8
        0x90, // 7: nop
        0x90, // 8: nop
        0xc3, // 9: ret
        0xc3, // a: ret
    ];
    let guards = analyze(&code);
    assert_eq!(
        guards.constant_jumps(),
        vec![ConstantJump {
            address: BASE + 5,
            register: Register::None,
            value: 0,
            taken: true,
            kind: GuardKind::SettledFlags,
        }]
    );
    assert_eq!(guards.unreachable(), vec![BASE + 7]);
}

/// The inlined growth of an array, with `lea eax, [r8 + plus]` for the count plus one and
/// `first` as the jump behind `cmp r8d, ecx`.
fn growth_code(plus: u8, first: u8) -> Vec<u8> {
    vec![
        0x8b, 0x4f, 0x10, // 0: mov ecx, [rdi+0x10]
        0x44, 0x8b, 0x47, 0x08, // 3: mov r8d, [rdi+8]
        0x44, 0x3b, 0xc1, // 7: cmp r8d, ecx
        first, 0x16, // 10: jl 34
        0x8b, 0xc1, // 12: mov eax, ecx
        0xd1, 0xf8, // 14: sar eax, 1
        0x41, 0x8d, 0x14, 0x00, // 16: lea edx, [r8+rax]
        0x41, 0x8d, 0x40, plus, // 20: lea eax, [r8+1]
        0x3b, 0xc8, // 24: cmp ecx, eax
        0x7c, 0x04, // 26: jl 32
        0x3b, 0xca, // 28: cmp ecx, edx
        0x7e, 0x02, // 30: jle 34
        0x33, 0xc0, // 32: xor eax, eax
        0xc3, // 34: ret
    ]
}

#[test]
fn growth_asks_for_room_only_where_the_count_is_at_its_limit() {
    let guards = analyze(&growth_code(1, 0x7c));
    let jump = ConstantJump {
        address: BASE + 26,
        register: Register::R8,
        value: 0x7fff_ffff,
        taken: true,
        kind: GuardKind::CountAtLimit,
    };
    assert_eq!(guards.constant_jumps(), vec![jump]);
    // Not from the bytes alone, and not by the calling convention: only below the largest count.
    assert!(guards.unreachable().is_empty());
    assert!(guards.unreachable_for_conforming_callers().is_empty());
    assert_eq!(
        guards.unreachable_below_the_count_limit(),
        vec![BASE + 28, BASE + 30]
    );
    assert_eq!(
        guards.guard_of(BASE + 28, GuardKind::CountAtLimit),
        Some(jump)
    );
    assert_eq!(guards.guard_of(BASE + 28, GuardKind::OwnFrame), None);
}

#[test]
fn growth_is_not_proved_for_another_sum_or_another_first_jump() {
    // The count plus two can exceed the capacity without wrapping.
    assert!(analyze(&growth_code(2, 0x7c)).constant_jumps().is_empty());
    // Behind `jg` the way past the first jump has `count <= capacity`.
    assert!(analyze(&growth_code(1, 0x7f)).constant_jumps().is_empty());
    // A count written between the two compares is another count.
    let mut written = growth_code(1, 0x7c);
    written[12..16].copy_from_slice(&[0x41, 0xff, 0xc0, 0x90]); // inc r8d; nop
    assert!(analyze(&written).constant_jumps().is_empty());
}

#[test]
fn an_indirect_jump_is_followed_only_as_a_tail_call() {
    let with_way_out = |way_out: &[u8]| -> Vec<u8> {
        let mut code = vec![
            0x48, 0x83, 0xec, 0x28, // 0: sub rsp, 0x28
            0x31, 0xdb, // 4: xor ebx, ebx
            0x48, 0x85, 0xdb, // 6: test rbx, rbx
            0x74, 0x05, // 9: je 16
            0xb8, 0x01, 0x00, 0x00, 0x00, // 11: mov eax, 1
        ];
        code.extend_from_slice(way_out);
        code
    };
    // add rsp, 0x28; jmp rax: the frame is given back, so the jump leaves the function.
    let tail_call = with_way_out(&[0x48, 0x83, 0xc4, 0x28, 0xff, 0xe0]);
    assert_eq!(analyze(&tail_call).unreachable(), vec![BASE + 11]);
    // pop rdi; jmp [rax + 0x10] gives back 8 bytes of 0x28, and a bare jmp rax none: with the
    // frame in place either may go through a jump table.
    let part_given_back = with_way_out(&[0x5f, 0xff, 0x60, 0x10]);
    assert!(ConstantGuards::analyze(&part_given_back, BASE, &|_| None).is_none());
    let frame_in_place = with_way_out(&[0xff, 0xe0]);
    assert!(ConstantGuards::analyze(&frame_in_place, BASE, &|_| None).is_none());
}

/// Where the float tests keep the one constant their code reads.
const FLOAT_CONSTANT: u64 = BASE + 0x100;
/// xorps xmm3, xmm3; movss xmm2, [rip + 0xf5]: zero, and the limit from the constant.
const ZERO_AND_LIMIT: [u8; 11] = [
    0x0f, 0x57, 0xdb, 0xf3, 0x0f, 0x10, 0x15, 0xf5, 0x00, 0x00, 0x00,
];
const ANDPS_XMM0_XMM4: [u8; 3] = [0x0f, 0x54, 0xc4];
const JBE: u8 = 0x76;

/// `if (fabs(x) > limit) x = sign(x) * limit` as MSVC lays it out: `x` in `xmm1`, its masked
/// copy in `xmm0`, the limit in `xmm2`, zero in `xmm3`. `set_up` fills the registers, `mask`
/// masks the copy, `gate` is the jump that skips a magnitude not above the limit, `between`
/// stands between that jump and the compare with zero. Returns the code and the offset of
/// the jump that asks for an `x` equal to zero.
fn limited_sign(set_up: &[u8], mask: &[u8], gate: u8, between: &[u8]) -> (Vec<u8>, u64) {
    let mut code = set_up.to_vec();
    code.extend_from_slice(&[0x0f, 0x28, 0xc1]); // movaps xmm0, xmm1
    code.extend_from_slice(mask);
    code.extend_from_slice(&[0x0f, 0x2f, 0xc2]); // comiss xmm0, xmm2
    code.extend_from_slice(&[gate, 0x19 + between.len() as u8]); // to `skip`
    code.extend_from_slice(between);
    code.extend_from_slice(&[0x0f, 0x2f, 0xcb, 0x76, 0x06]); // comiss xmm1, xmm3; jbe not_above
    code.extend_from_slice(&[0xb8, 1, 0, 0, 0, 0xc3]); // mov eax, 1; ret
    let asks = code.len() as u64;
    code.extend_from_slice(&[0x73, 0x06]); // not_above: jae equal
    code.extend_from_slice(&[0xb8, 2, 0, 0, 0, 0xc3]); // mov eax, 2; ret
    code.extend_from_slice(&[0xb8, 3, 0, 0, 0, 0xc3]); // equal: mov eax, 3; ret
    code.extend_from_slice(&[0x31, 0xc0, 0xc3]); // skip: xor eax, eax; ret
    (code, asks)
}

/// The one-way jumps of `code` when the image holds the float bits `constant`.
fn jumps_with_constant(code: &[u8], constant: u32) -> Vec<ConstantJump> {
    let read = move |address: u64| (address == FLOAT_CONSTANT).then_some(constant);
    ConstantGuards::analyze(code, BASE, &read)
        .expect("the function decodes")
        .constant_jumps()
}

#[test]
fn a_float_above_a_limit_that_is_not_negative_is_not_zero() {
    let one = 1.0f32.to_bits();
    let (code, asks) = limited_sign(&ZERO_AND_LIMIT, &ANDPS_XMM0_XMM4, JBE, &[]);
    let jump = ConstantJump {
        address: BASE + asks,
        register: Register::None,
        value: 0,
        taken: false,
        kind: GuardKind::AboveALimit,
    };
    assert_eq!(jumps_with_constant(&code, one), vec![jump]);
    let read = |address: u64| (address == FLOAT_CONSTANT).then_some(one);
    let guards = ConstantGuards::analyze(&code, BASE, &read).expect("the function decodes");
    // mov eax, 3; ret
    assert_eq!(
        guards.unreachable(),
        vec![BASE + asks + 8, BASE + asks + 13]
    );
    assert_eq!(
        guards.guard_of(BASE + asks + 8, GuardKind::Constant),
        Some(jump)
    );
    // A zero limit serves as well, a negative one does not: zero is above it.
    assert_eq!(jumps_with_constant(&code, 0), vec![jump]);
    assert!(jumps_with_constant(&code, (-1.0f32).to_bits()).is_empty());
    // Without the image the limit is unknown.
    assert!(analyze(&code).constant_jumps().is_empty());
}

#[test]
fn a_limit_is_not_negative_after_an_and_that_clears_its_sign() {
    // xorps xmm3, xmm3; movaps xmm5, [rip + 0xf6]; andps xmm2, xmm5
    let masked_limit = [
        0x0f, 0x57, 0xdb, 0x0f, 0x28, 0x2d, 0xf6, 0x00, 0x00, 0x00, 0x0f, 0x54, 0xd5,
    ];
    let (code, asks) = limited_sign(&masked_limit, &ANDPS_XMM0_XMM4, JBE, &[]);
    let jumps = jumps_with_constant(&code, 0x7fff_ffff);
    assert_eq!(jumps.len(), 1, "{jumps:?}");
    assert_eq!(jumps[0].address, BASE + asks);
    // A mask that keeps the sign leaves a limit that may be negative.
    assert!(jumps_with_constant(&code, 0xffff_ffff).is_empty());
}

#[test]
fn a_float_may_be_zero_when_the_limit_says_nothing_of_it() {
    let one = 1.0f32.to_bits();
    let proved = |set_up: &[u8], mask: &[u8], gate: u8, between: &[u8]| {
        !jumps_with_constant(&limited_sign(set_up, mask, gate, between).0, one).is_empty()
    };
    assert!(proved(&ZERO_AND_LIMIT, &ANDPS_XMM0_XMM4, JBE, &[]));
    // Two masks one after the other still leave only bits of the number.
    let twice = [ANDPS_XMM0_XMM4, ANDPS_XMM0_XMM4].concat();
    assert!(proved(&ZERO_AND_LIMIT, &twice, JBE, &[]));
    // andnps xmm0, xmm4 leaves bits the number did not have.
    assert!(!proved(&ZERO_AND_LIMIT, &[0x0f, 0x55, 0xc4], JBE, &[]));
    // jb lets a magnitude equal to the limit through: zero, for a limit of zero.
    assert!(!proved(&ZERO_AND_LIMIT, &ANDPS_XMM0_XMM4, 0x72, &[]));
    // movaps xmm1, xmm4 between the compares: the second one reads another number.
    assert!(!proved(
        &ZERO_AND_LIMIT,
        &ANDPS_XMM0_XMM4,
        JBE,
        &[0x0f, 0x28, 0xcc]
    ));
    // movaps xmm6, xmm4 there touches neither the number nor its copy.
    assert!(proved(
        &ZERO_AND_LIMIT,
        &ANDPS_XMM0_XMM4,
        JBE,
        &[0x0f, 0x28, 0xf4]
    ));
    // movss xmm2, [rip + 0xf8] alone: the register compared with is the caller's, not zero.
    let no_zero = [0xf3, 0x0f, 0x10, 0x15, 0xf8, 0x00, 0x00, 0x00];
    assert!(!proved(&no_zero, &ANDPS_XMM0_XMM4, JBE, &[]));
    // xorps xmm3, xmm3 alone: the limit is the caller's.
    assert!(!proved(&[0x0f, 0x57, 0xdb], &ANDPS_XMM0_XMM4, JBE, &[]));
}

/// `mov qword ptr [rsp + 0x30], 0`: the local the functions below test.
const NULL_THE_LOCAL: [u8; 9] = [0x48, 0xc7, 0x44, 0x24, 0x30, 0, 0, 0, 0];
/// `lea rdx, [rsp + 0x20]`: an object that ends where the local starts if it has 16 bytes.
const HAND_BELOW: [u8; 5] = [0x48, 0x8d, 0x54, 0x24, 0x20];

/// A function with 0x48 bytes of frame that runs `store` and `hand`, calls through
/// `[rax + 0x248]`, and then jumps over one instruction if the local is null. With its code,
/// the address of that jump.
fn local_tested_behind_a_call(store: &[u8], hand: &[u8]) -> (Vec<u8>, u64) {
    let mut code = vec![0x48, 0x83, 0xec, 0x48]; // sub rsp, 0x48
    code.extend_from_slice(store);
    code.extend_from_slice(hand);
    code.extend_from_slice(&[0xff, 0x90, 0x48, 0x02, 0x00, 0x00]); // call [rax + 0x248]
    code.extend_from_slice(&[0x48, 0x8b, 0x4c, 0x24, 0x30]); // mov rcx, [rsp + 0x30]
    code.extend_from_slice(&[0x48, 0x85, 0xc9]); // test rcx, rcx
    let jump = BASE + code.len() as u64;
    code.extend_from_slice(&[0x74, 0x05]); // je over the next instruction
    code.extend_from_slice(&[0xb8, 0x01, 0x00, 0x00, 0x00]); // mov eax, 1
    code.extend_from_slice(&[0x48, 0x83, 0xc4, 0x48, 0xc3]); // add rsp, 0x48; ret
    (code, jump)
}

/// A declaration that returns an object of `size` bytes by value, through the address in the
/// second argument; 24 stands for an object of any size.
fn second_argument_of(size: u8) -> Signature {
    let slot = Slot {
        kind: SlotKind::Int,
        bits: 64,
    };
    Signature {
        result: slot,
        slots: vec![slot; 2],
        stack_write_caps: vec![24, size],
        by_value: vec![false, true],
        text: String::new(),
    }
}

/// What our code says of the calls through `[register + 0x248]`: one call for each of `sizes`.
fn handed(sizes: &[u8]) -> HandedObjects {
    let mut handed = HandedObjects::default();
    for &size in sizes {
        handed.note_through(0x248, &second_argument_of(size));
    }
    handed
}

fn kept(code: &[u8], handed: &HandedObjects) -> Vec<ConstantJump> {
    ConstantGuards::analyze_with(code, BASE, &|_| None, Some(handed))
        .expect("the function decodes")
        .constant_jumps()
}

#[test]
fn a_local_set_to_null_and_handed_to_no_call_is_null_behind_the_call() {
    let (code, jump) = local_tested_behind_a_call(&NULL_THE_LOCAL, &HAND_BELOW);
    let guards = ConstantGuards::analyze_with(&code, BASE, &|_| None, Some(&handed(&[16])))
        .expect("the function decodes");
    let proved = ConstantJump {
        address: jump,
        register: Register::RSP,
        value: 0,
        taken: true,
        kind: GuardKind::KeptLocal,
    };
    assert_eq!(guards.constant_jumps(), vec![proved]);
    // The proof rests on what called functions do: the stricter lists leave the instruction in.
    assert!(guards.unreachable().is_empty());
    assert!(guards.unreachable_below_the_count_limit().is_empty());
    let dead = jump + 2;
    assert_eq!(
        guards.unreachable_while_calls_keep_to_their_objects(),
        vec![dead]
    );
    assert_eq!(guards.guard_of(dead, GuardKind::KeptLocal), Some(proved));
    assert_eq!(guards.guard_of(dead, GuardKind::CountAtLimit), None);
    // Without our declarations the proof is not tried.
    assert!(analyze(&code).constant_jumps().is_empty());
    // xor r12d, r12d; mov [rsp + 0x30], r12: the null may come from a register.
    let from_register = [0x45, 0x31, 0xe4, 0x4c, 0x89, 0x64, 0x24, 0x30];
    let (code, _) = local_tested_behind_a_call(&from_register, &HAND_BELOW);
    assert_eq!(kept(&code, &handed(&[16])).len(), 1);
}

#[test]
fn an_object_that_may_reach_the_local_proves_nothing() {
    let (code, _) = local_tested_behind_a_call(&NULL_THE_LOCAL, &HAND_BELOW);
    // No declaration, an object of any size, one of 17 bytes where 16 fit, and two calls
    // through the one table entry of which one may reach the local.
    for sizes in [&[][..], &[24], &[17], &[16, 24], &[8, 17]] {
        assert!(kept(&code, &handed(sizes)).is_empty(), "{sizes:?}");
    }
    assert_eq!(kept(&code, &handed(&[8, 16])).len(), 1);
    // A direct call is known by where it goes: lea rdx, [rsp + 0x20]; call to the next
    // instruction, which is 0x17 bytes into the function.
    let direct = [HAND_BELOW.as_slice(), &[0xe8, 0, 0, 0, 0]].concat();
    let (code, _) = local_tested_behind_a_call(&NULL_THE_LOCAL, &direct);
    let mut known = HandedObjects::default();
    assert!(kept(&code, &known).is_empty());
    known.note_direct(BASE + 0x17, &second_argument_of(16));
    assert_eq!(kept(&code, &known).len(), 1);
    known.note_direct(BASE + 0x17, &second_argument_of(24));
    assert!(kept(&code, &known).is_empty());
    // A pointer to a type of 16 bytes: an array of them may stand behind it.
    let mut pointer = second_argument_of(16);
    pointer.by_value[1] = false;
    known.note_direct(BASE + 0x17, &pointer);
    assert!(kept(&code, &known).is_empty());
}

#[test]
fn an_address_that_does_not_go_straight_to_a_call_proves_nothing() {
    let known = handed(&[16]);
    let hands: [&[u8]; 5] = [
        &[0x48, 0x8d, 0x54, 0x24, 0x30], // lea rdx, [rsp + 0x30]: the local itself
        &[0x48, 0x8d, 0x54, 0x24, 0x34], // lea rdx, [rsp + 0x34]: its upper half
        &[0x48, 0x8d, 0x5c, 0x24, 0x20], // lea rbx, [rsp + 0x20]: a register calls keep
        &[0x48, 0x8d, 0x54, 0x24, 0x20, 0x48, 0x89, 0xd3], // lea rdx, [rsp + 0x20]; mov rbx, rdx
        &[0x48, 0x8d, 0x54, 0xcc, 0x20], // lea rdx, [rsp + rcx*8 + 0x20]
    ];
    for hand in hands {
        let (code, _) = local_tested_behind_a_call(&NULL_THE_LOCAL, hand);
        assert!(kept(&code, &known).is_empty(), "{hand:x?}");
    }
    // lea r8, [rsp + 0x38]: an object above the local does not reach it. Alone it leaves open
    // whether the local lies among the arguments of the call, which the called function may
    // write; with an object below the local it does not.
    let above = [0x4c, 0x8d, 0x44, 0x24, 0x38];
    let (code, _) = local_tested_behind_a_call(&NULL_THE_LOCAL, &above);
    assert!(kept(&code, &known).is_empty());
    let both = [HAND_BELOW.as_slice(), &above].concat();
    let (code, _) = local_tested_behind_a_call(&NULL_THE_LOCAL, &both);
    assert_eq!(kept(&code, &known).len(), 1);
}

/// `test ecx, ecx`, then a store of null to the local on one way and one of `other` on the
/// other.
fn stores_on_two_ways(other: u8) -> Vec<u8> {
    let mut code = vec![0x85, 0xc9, 0x74, 0x0b]; // test ecx, ecx; je to the second store
    code.extend_from_slice(&NULL_THE_LOCAL);
    code.extend_from_slice(&[0xeb, 0x09]); // jmp over the second store
    code.extend_from_slice(&[0x48, 0xc7, 0x44, 0x24, 0x30, other, 0, 0, 0]);
    code
}

#[test]
fn a_store_that_may_leave_something_else_in_the_local_proves_nothing() {
    let known = handed(&[16]);
    let proved = |store: &[u8]| {
        let (code, _) = local_tested_behind_a_call(store, &HAND_BELOW);
        !kept(&code, &known).is_empty()
    };
    assert!(proved(&NULL_THE_LOCAL));
    // No store at all: the local holds what was there.
    assert!(!proved(&[]));
    // mov [rsp + 0x30], rcx: no constant.
    assert!(!proved(&[0x48, 0x89, 0x4c, 0x24, 0x30]));
    // mov dword ptr [rsp + 0x34], 1 behind the null: half of the local is written again.
    let half = [0xc7, 0x44, 0x24, 0x34, 1, 0, 0, 0];
    assert!(!proved(&[NULL_THE_LOCAL.as_slice(), &half].concat()));
    // mov [rsp + rcx*8 + 0x20], rax behind the null: a store somewhere into the frame.
    let indexed = [0x48, 0x89, 0x44, 0xcc, 0x20];
    assert!(!proved(&[NULL_THE_LOCAL.as_slice(), &indexed].concat()));
    // test ecx, ecx; je over the store: one way passes it.
    let passed = [[0x85, 0xc9, 0x74, 0x09].as_slice(), &NULL_THE_LOCAL].concat();
    assert!(!proved(&passed));
    // A store on each of two ways: the same constant on both, or not.
    assert!(proved(&stores_on_two_ways(0)));
    assert!(!proved(&stores_on_two_ways(1)));
}

/// A function that addresses its locals off `rbp`, set through a copy of `rsp` in `rax`.
/// `after_entry` runs first; then the local at `[rbp + 7]` is set to null, the 16 bytes below
/// it are handed to a call, and a jump tests the local. With its code, the address of the jump.
fn local_off_a_frame_pointer(after_entry: &[u8]) -> (Vec<u8>, u64) {
    let mut code = vec![0x48, 0x8b, 0xc4, 0x55, 0x57]; // mov rax, rsp; push rbp; push rdi
    code.extend_from_slice(&[0x48, 0x8d, 0x68, 0xa1]); // lea rbp, [rax - 0x5f]
    code.extend_from_slice(&[0x48, 0x81, 0xec, 0x88, 0x00, 0x00, 0x00]); // sub rsp, 0x88
    code.extend_from_slice(after_entry);
    code.extend_from_slice(&[0x45, 0x33, 0xe4]); // xor r12d, r12d
    code.extend_from_slice(&[0x4c, 0x89, 0x65, 0x07]); // mov [rbp + 7], r12
    code.extend_from_slice(&[0x48, 0x8d, 0x55, 0xf7]); // lea rdx, [rbp - 9]
    code.extend_from_slice(&[0x49, 0x8b, 0xcf]); // mov rcx, r15
    code.extend_from_slice(&[0xff, 0x90, 0x48, 0x02, 0x00, 0x00]); // call [rax + 0x248]
    code.extend_from_slice(&[0x48, 0x8b, 0x4d, 0x07]); // mov rcx, [rbp + 7]
    code.extend_from_slice(&[0x48, 0x85, 0xc9]); // test rcx, rcx
    let jump = BASE + code.len() as u64;
    code.extend_from_slice(&[0x74, 0x05, 0xb8, 0x01, 0x00, 0x00, 0x00]); // je; mov eax, 1
    code.extend_from_slice(&[0x48, 0x81, 0xc4, 0x88, 0x00, 0x00, 0x00]); // add rsp, 0x88
    code.extend_from_slice(&[0x5f, 0x5d, 0xc3]); // pop rdi; pop rbp; ret
    (code, jump)
}

#[test]
fn a_local_addressed_off_the_frame_pointer_is_placed_like_one_off_rsp() {
    // mov rax, [r15]: the copy of rsp in rax is gone before the local is set.
    let (code, jump) = local_off_a_frame_pointer(&[0x49, 0x8b, 0x07]);
    let proved = ConstantJump {
        address: jump,
        register: Register::RBP,
        value: 0,
        taken: true,
        kind: GuardKind::KeptLocal,
    };
    assert_eq!(kept(&code, &handed(&[16])), vec![proved]);
    assert!(kept(&code, &handed(&[17])).is_empty());
    // With the copy still in rax, a store through it could write the local unseen.
    let (code, _) = local_off_a_frame_pointer(&[]);
    assert!(kept(&code, &handed(&[16])).is_empty());
    // lea rcx, [r15 + 8] before rax is loaded: an address that has nothing to do with the copy.
    let (code, _) = local_off_a_frame_pointer(&[0x49, 0x8d, 0x4f, 0x08, 0x49, 0x8b, 0x07]);
    assert_eq!(kept(&code, &handed(&[16])).len(), 1);
    // lea rcx, [rax - 0x20] there: an address of the frame that is formed off the copy.
    let (code, _) = local_off_a_frame_pointer(&[0x48, 0x8d, 0x48, 0xe0, 0x49, 0x8b, 0x07]);
    assert!(kept(&code, &handed(&[16])).is_empty());
}
