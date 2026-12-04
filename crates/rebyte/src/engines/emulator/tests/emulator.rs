//! Unit tests for core Unicorn emulation semantics, paging, hooks, and stand-in calls.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::super::*;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::recomp_link::LinkedRecomp;
use rebyte_core::project::DEFAULT_X64_IMAGE_BASE as IMAGE_BASE;

fn image_with(code: &[u8]) -> Arc<OrigImage> {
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
    Arc::new(OrigImage::from_bytes(data).expect("parse the fixture"))
}

fn emulator(code: &[u8]) -> (Emulator, Arc<OrigImage>) {
    let game = image_with(code);
    let linked = LinkedRecomp {
        entry: 0,
        blobs: Vec::new(),
        code: Vec::new(),
        section_bases: HashMap::new(),
        notes: Vec::new(),
    };
    (
        Emulator::new(game.clone(), &linked).expect("map the emulator"),
        game,
    )
}

const ADDRESS: u64 = IMAGE_BASE + 0x1000;

fn run_case(emulator: &mut Emulator, size: usize, seed: u64) -> Run {
    run_probed(emulator, size, seed, &[])
}

/// The same, with the stack probe standing at `probes`.
fn run_probed(emulator: &mut Emulator, size: usize, seed: u64, probes: &[u64]) -> Run {
    run_spec(emulator, size, seed, probes, false)
}

/// The same, saying whether the function tests the sign of an indirect call's result.
fn run_spec(
    emulator: &mut Emulator,
    size: usize,
    seed: u64,
    probes: &[u64],
    signed_results: bool,
) -> Run {
    let signatures = Arc::new(HashMap::new());
    emulator.run(&RunSpec {
        entry: ADDRESS,
        low: ADDRESS,
        high: ADDRESS + size as u64,
        extra: &[],
        seed,
        own: None,
        signatures: &signatures,
        preserved_volatiles: None,
        probes,
        noreturn: &[],
        field_offsets: &[],
        extra_ints: &[],
        extra_floats: &[],
        extra_ptrs: &[],
        extra_pointers: &[],
        signed_results,
        counted_objects: false,
        overrides: None,
        call_sites: None,
        indirect_hints: &[],
        indirect_stack_slots: 0,
        need_coverage: true,
    })
}

#[test]
fn runs_return_cover_and_agree() {
    let (mut emulator, _) = emulator(&[0x89, 0xc8, 0xc3]);
    let run = run_case(&mut emulator, 3, 1);
    assert_eq!(run.status, Status::Ok);
    assert_eq!(run.covered, HashSet::from([(0, 3)]));
    assert!(run.calls.is_empty());
    assert!(run.writes.is_empty());
    assert_eq!(run, run_case(&mut emulator, 3, 1));
    assert_ne!(run, run_case(&mut emulator, 3, 2));
}

#[test]
fn calls_out_are_stubbed_and_resumed() {
    let (mut emulator, _) = emulator(&[0xe8, 0x00, 0x10, 0x00, 0x00, 0xc3]);
    let run = run_case(&mut emulator, 6, 4);
    assert_eq!(run.status, Status::Ok);
    assert_eq!(run.calls.len(), 1);
    assert_eq!(run.calls[0].target, ADDRESS + 0x1005);
    assert!(run.calls[0].arguments.is_empty());
    assert!(run.calls[0].loose.iter().all(|(_, set)| *set));
    assert_eq!(run, run_case(&mut emulator, 6, 4));
}

#[test]
fn an_unknown_call_answers_with_a_sign_where_one_is_tested() {
    // lea rax, [rip + 0xff9]; call rax; ret: the stub's answer is the result.
    let code = [0x48, 0x8d, 0x05, 0xf9, 0x0f, 0x00, 0x00, 0xff, 0xd0, 0xc3];
    let (mut emulator, _) = emulator(&code);
    let (mut plain, mut signed) = (HashSet::new(), HashSet::new());
    for seed in 1..=300 {
        let before = run_case(&mut emulator, code.len(), seed);
        assert_eq!(before.status, Status::Ok, "seed {seed}: {}", before.fault);
        assert_eq!(before.calls.len(), 1, "seed {seed}");
        plain.insert(before.rax);
        let after = run_spec(&mut emulator, code.len(), seed, &[], true);
        assert_eq!(after.status, Status::Ok, "seed {seed}: {}", after.fault);
        signed.insert(after.rax);
    }
    assert!(!plain.contains(&u64::MAX), "no negative result unasked");
    for value in [u64::MAX, 0, 1] {
        assert!(signed.contains(&value), "{value:#x} among {}", signed.len());
    }
    assert!(signed.iter().any(|value| *value > 1 << 32), "pointers stay");
}

/// A function with a two-page frame, and the probe it calls at offset 0x40 of the section:
/// the first argument goes through the frame's lowest cell and comes back as the result.
fn probed_function() -> (Vec<u8>, usize) {
    let function = code_of(&[
        &[0xb8, 0x00, 0x20, 0x00, 0x00],             // mov eax, 0x2000
        &[0xe8, 0x36, 0x00, 0x00, 0x00],             // call the probe
        &[0x48, 0x2b, 0xe0],                         // sub rsp, rax
        &[0x89, 0x0c, 0x24],                         // mov [rsp], ecx
        &[0x8b, 0x04, 0x24],                         // mov eax, [rsp]
        &[0x48, 0x81, 0xc4, 0x00, 0x20, 0x00, 0x00], // add rsp, 0x2000
        &[0xc3],
    ]);
    let size = function.len();
    let mut code = function;
    code.resize(0x40, 0xcc);
    code.extend_from_slice(&crate::engines::binary::disasm::STACK_PROBE);
    (code, size)
}

#[test]
fn the_stack_probe_returns_at_once_and_changes_nothing() {
    let (code, size) = probed_function();
    let (mut probed, _) = emulator(&code);
    // `mov eax, ecx; ret`: what the function comes to once its frame is there.
    let (mut plain, _) = emulator(&[0x89, 0xc8, 0xc3]);
    let mut answers = HashSet::new();
    for seed in 1..=32 {
        let run = run_probed(&mut probed, size, seed, &[ADDRESS + 0x40]);
        assert_eq!(run.status, Status::Ok, "seed {seed}: {}", run.fault);
        assert!(run.calls.is_empty(), "seed {seed}");
        assert!(run.writes.is_empty(), "seed {seed}");
        assert_eq!(run.rax, run_case(&mut plain, 3, seed).rax, "seed {seed}");
        assert_eq!(
            run,
            run_probed(&mut probed, size, seed, &[ADDRESS + 0x40]),
            "seed {seed}"
        );
        answers.insert(run.rax);
    }
    assert!(answers.len() > 1, "{answers:?}");
}

#[test]
fn the_same_call_is_stubbed_where_no_probe_is_named() {
    let (code, size) = probed_function();
    let (mut emulator, _) = emulator(&code);
    // The stub answers with a seeded `rax`, the stack pointer goes astray, and what follows is
    // not the function any more: only the first call is certain.
    let run = run_case(&mut emulator, size, 1);
    assert_eq!(
        run.calls.first().map(|call| call.target),
        Some(ADDRESS + 0x40)
    );
}

#[test]
fn runaway_loops_hang() {
    let (mut emulator, _) = emulator(&[0xeb, 0xfe]);
    emulator.set_block_limit(10);
    let run = run_case(&mut emulator, 2, 1);
    assert_eq!(run.status, Status::Hang);
}

#[test]
fn access_to_the_last_page_faults_the_same_every_run() {
    // rax = -5, then eax = [rax]: a read in the last page of the address space.
    let code = [0x48, 0xc7, 0xc0, 0xfb, 0xff, 0xff, 0xff, 0x8b, 0x00, 0xc3];
    let (mut emulator, _) = emulator(&code);
    let first = run_case(&mut emulator, code.len(), 1);
    assert_eq!(first.status, Status::Fault);
    assert!(first.fault.starts_with("READ_UNMAPPED"), "{}", first.fault);
    for _ in 0..2000 {
        assert_eq!(run_case(&mut emulator, code.len(), 1), first);
    }
}

#[test]
fn jump_into_the_last_page_is_a_fault_not_a_call() {
    // rax = -5, then jmp rax.
    let code = [0x48, 0xc7, 0xc0, 0xfb, 0xff, 0xff, 0xff, 0xff, 0xe0];
    let (mut emulator, _) = emulator(&code);
    let first = run_case(&mut emulator, code.len(), 1);
    assert_eq!(first.status, Status::Fault);
    assert!(first.fault.starts_with("FETCH_UNMAPPED"), "{}", first.fault);
    assert!(first.calls.is_empty());
    for _ in 0..2000 {
        assert_eq!(run_case(&mut emulator, code.len(), 1), first);
    }
}

#[test]
fn callee_saved_registers_do_not_leak_run_to_run() {
    // eax = ebx, then ebx = 0x2a: the second run must still read a clean ebx.
    let (mut emulator, _) = emulator(&[0x89, 0xd8, 0xbb, 0x2a, 0, 0, 0, 0xc3]);
    assert_eq!(run_case(&mut emulator, 8, 1).rax, 0);
    assert_eq!(run_case(&mut emulator, 8, 1).rax, 0);
}

#[test]
fn a_run_that_tries_to_rewrite_ro_code_faults_and_leaves_the_next_run_clean() {
    // On an odd first argument the function attempts to overwrite the immediate inside non-writable
    // `.text`; it must fault `WRITE_PROT` without mutating code, while even arguments return 0x11.
    let code = [
        0xf6, 0xc1, 0x01, // test cl, 1
        0x74, 0x07, // jz to the return
        0xc6, 0x05, 0x01, 0x00, 0x00, 0x00,
        0x55, // mov byte [the constant], 0x55 -> WRITE_PROT
        0xb8, 0x11, 0x00, 0x00, 0x00, // mov eax, 0x11
        0xc3,
    ];
    let alone: Vec<Run> = (1..=64)
        .map(|seed| run_case(&mut emulator(&code).0, code.len(), seed))
        .collect();
    assert!(
        alone
            .iter()
            .any(|run| run.status == Status::Fault && run.fault.starts_with("WRITE_PROT"))
    );
    assert!(
        alone
            .iter()
            .any(|run| run.status == Status::Ok && run.rax == 0x11)
    );
    assert!(
        alone
            .iter()
            .filter(|run| run.status == Status::Ok)
            .all(|run| run.rax == 0x11)
    );
    let (mut emulator, _) = emulator(&code);
    for (seed, run) in (1..=64).zip(&alone) {
        assert_eq!(
            &run_case(&mut emulator, code.len(), seed),
            run,
            "seed {seed}"
        );
    }
}

/// `mov rax, ARENA + 0x100040; call rax; ret`: every run jumps into an on-demand page.
const CALL_INTO_THE_ARENA: [u8; 13] = [
    0x48, 0xb8, 0x40, 0x00, 0x10, 0x00, 0x00, 0x20, 0x00, 0x00, 0xff, 0xd0, 0xc3,
];

#[test]
fn enough_jumps_into_on_demand_pages_drop_the_translations() {
    let code = CALL_INTO_THE_ARENA;
    let alone: Vec<Run> = (1..=24)
        .map(|seed| run_case(&mut emulator(&code).0, code.len(), seed))
        .collect();
    let (mut emulator, _) = emulator(&code);
    emulator.set_fetched_limit(5);
    let mut counted = Vec::new();
    for (seed, run) in (1..=24).zip(&alone) {
        assert_eq!(run.calls.len(), 1);
        assert_eq!(
            &run_case(&mut emulator, code.len(), seed),
            run,
            "seed {seed}"
        );
        counted.push(emulator.ensure_unicorn_mut().emu.get_data().fetched);
    }
    // Every run adds at least its one jump, and at five the count starts again.
    assert!(counted.iter().all(|count| *count < 5), "{counted:?}");
    assert!(counted[0] >= 1, "{counted:?}");
    let restarts = counted.windows(2).filter(|pair| pair[1] < pair[0]).count();
    assert!(restarts >= 4, "{counted:?}");
}

/// `mov rcx, ARENA + 0x100000`: a pointer into the pool's arena.
const BASE: [u8; 10] = [0x48, 0xb9, 0x00, 0x00, 0x10, 0x00, 0x00, 0x20, 0x00, 0x00];
/// `mov [rax], edx; add rax, 0x1000; dec edx; jnz` back: one write to a fresh page each turn.
const WALK: [u8; 12] = [
    0x89, 0x10, 0x48, 0x05, 0x00, 0x10, 0x00, 0x00, 0xff, 0xca, 0x75, 0xf4,
];

fn code_of(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// The same code and seed with `pages` on-demand pages mapped at one time.
fn run_with(code: &[u8], seed: u64, pages: usize) -> Run {
    run_within(code, seed, pages, LAZY_PAGE_LIMIT)
}

/// The same, for a run that may have `limit` on-demand pages.
fn run_within(code: &[u8], seed: u64, pages: usize, limit: usize) -> Run {
    let (mut emulator, _) = emulator(code);
    emulator.set_lazy_pages(pages, limit);
    let run = run_case(&mut emulator, code.len(), seed);
    emulator.assert_clean_test();
    assert_eq!(
        run,
        run_case(&mut emulator, code.len(), seed),
        "a second run"
    );
    run
}

/// More pages than a run of these tests touches: nothing is ever parked.
const ALL_MAPPED: usize = 2 * LAZY_PAGE_LIMIT;

#[test]
fn parked_pages_come_back_as_the_run_left_them() {
    // Write 40, 39, ... to 40 pages, then return [first] + [second] + a seeded cell of the first.
    let code = code_of(&[
        &BASE,
        &[0xba, 0x28, 0x00, 0x00, 0x00], // mov edx, 40
        &[0x48, 0x89, 0xc8],             // mov rax, rcx
        &WALK,
        &[0x8b, 0x01],                         // mov eax, [rcx]
        &[0x03, 0x81, 0x00, 0x10, 0x00, 0x00], // add eax, [rcx + 0x1000]
        &[0x03, 0x41, 0x08],                   // add eax, [rcx + 8]
        &[0xc3],
    ]);
    for seed in 1..=8 {
        let all = run_with(&code, seed, ALL_MAPPED);
        assert_eq!(all.status, Status::Ok);
        assert_eq!(all.writes.len(), 40 * 4);
        for pages in [4, 5, 16, LAZY_MAPPED] {
            assert_eq!(
                run_with(&code, seed, pages),
                all,
                "seed {seed}, {pages} pages mapped"
            );
        }
    }
}

#[test]
fn an_access_across_two_pages_finds_both() {
    // Eight 8-byte writes, each across a page boundary, then read the first one back.
    let code = code_of(&[
        &BASE,
        &[0xba, 0x08, 0x00, 0x00, 0x00],             // mov edx, 8
        &[0x48, 0x89, 0xc8],                         // mov rax, rcx
        &[0x48, 0x89, 0x90, 0xfc, 0x0f, 0x00, 0x00], // mov [rax + 0xffc], rdx
        &[0x48, 0x05, 0x00, 0x20, 0x00, 0x00],       // add rax, 0x2000
        &[0xff, 0xca],                               // dec edx
        &[0x75, 0xef],                               // jnz to the write
        &[0x48, 0x8b, 0x81, 0xfc, 0x0f, 0x00, 0x00], // mov rax, [rcx + 0xffc]
        &[0xc3],
    ]);
    let all = run_with(&code, 3, ALL_MAPPED);
    assert_eq!(all.status, Status::Ok);
    assert_eq!(all.rax, 8);
    for pages in [4, 5, 7] {
        assert_eq!(run_with(&code, 3, pages), all, "{pages} pages mapped");
    }
}

#[test]
fn a_call_writes_through_a_pointer_to_a_parked_page() {
    // Write 10 to the first of ten pages, call out with rcx at it, then return its first cell.
    let code = code_of(&[
        &BASE,
        &[0x48, 0x89, 0xcb],             // mov rbx, rcx
        &[0xba, 0x0a, 0x00, 0x00, 0x00], // mov edx, 10
        &[0x48, 0x89, 0xc8],             // mov rax, rcx
        &WALK,
        &[0xe8, 0x00, 0x10, 0x00, 0x00], // call out
        &[0x8b, 0x03],                   // mov eax, [rbx]
        &[0xc3],
    ]);
    let mut answers = HashSet::new();
    for seed in 1..=24 {
        let all = run_with(&code, seed, ALL_MAPPED);
        assert_eq!(all.status, Status::Ok);
        assert_eq!(all.calls.len(), 1);
        assert_eq!(run_with(&code, seed, 4), all, "seed {seed}");
        answers.insert(all.rax);
    }
    // The cell is still 10 where the stub left the pointer alone, and something else where it
    // wrote through it: these seeds cover both.
    assert!(answers.contains(&10) && answers.len() > 1, "{answers:?}");
}

#[test]
fn the_page_limit_counts_parked_pages_and_still_serves_them() {
    // Touch as many pages as the run may have. Call out with rcx at the first one (parked
    // long ago) and rdx at a page the run cannot get. Read the first page, then write to
    // that one page too many.
    let code = code_of(&[
        &BASE,
        &[0x48, 0x89, 0xcb],             // mov rbx, rcx
        &[0xba, 0x40, 0x00, 0x00, 0x00], // mov edx, 64
        &[0x48, 0x89, 0xc8],             // mov rax, rcx
        &WALK,
        &[0x49, 0x89, 0xc4],             // mov r12, rax
        &[0x48, 0x89, 0xc2],             // mov rdx, rax
        &[0xe8, 0x00, 0x10, 0x00, 0x00], // call out
        &[0x8b, 0x03],                   // mov eax, [rbx]
        &[0x41, 0x89, 0x04, 0x24],       // mov [r12], eax
        &[0xc3],
    ]);
    let mut answers = HashSet::new();
    for seed in 1..=16 {
        let all = run_within(&code, seed, ALL_MAPPED, 64);
        assert_eq!(all.status, Status::Fault);
        assert!(all.fault.starts_with("WRITE_UNMAPPED"), "{}", all.fault);
        assert_eq!(all.calls.len(), 1);
        assert_eq!(run_within(&code, seed, 4, 64), all, "seed {seed}");
        answers.insert(all.rax);
    }
    // The first page still holds 64 where the stub left rcx alone, and something else where
    // it wrote through it: these seeds cover both.
    assert!(answers.contains(&64) && answers.len() > 1, "{answers:?}");
}

#[test]
fn a_refused_access_ends_the_run_the_same_with_pages_parked() {
    // Touch as many pages as the run may have, then in one block reach for a page it cannot
    // get, by a write or by a read, and read the first page, parked long ago.
    for refused in [[0x89, 0x10], [0x8b, 0x10]] {
        let code = code_of(&[
            &BASE,
            &[0x48, 0x89, 0xcb],             // mov rbx, rcx
            &[0xba, 0x40, 0x00, 0x00, 0x00], // mov edx, 64
            &[0x48, 0x89, 0xc8],             // mov rax, rcx
            &WALK,
            &refused,      // mov [rax], edx or mov edx, [rax]: one page too many
            &[0x8b, 0x03], // mov eax, [rbx]
            &[0xc3],
        ]);
        for seed in 1..=4 {
            let all = run_within(&code, seed, ALL_MAPPED, 64);
            assert_eq!(all.status, Status::Fault);
            assert_eq!(run_within(&code, seed, 4, 64), all, "seed {seed}");
        }
    }
}

#[test]
fn a_run_at_the_real_page_limit_ends_the_same_and_fast() {
    // Touch as many pages as a run may have, read the first again, then touch one more.
    let limit = (LAZY_PAGE_LIMIT as u32).to_le_bytes();
    let code = code_of(&[
        &BASE,
        &[0xba, limit[0], limit[1], limit[2], limit[3]], // mov edx, LAZY_PAGE_LIMIT
        &[0x48, 0x89, 0xc8],                             // mov rax, rcx
        &WALK,
        &[0x8b, 0x19], // mov ebx, [rcx]: the first page, parked long ago
        &[0x89, 0x18], // mov [rax], ebx: one page too many
        &[0xc3],
    ]);
    let started = std::time::Instant::now();
    let run = run_with(&code, 5, LAZY_MAPPED);
    assert_eq!(run.status, Status::Fault);
    assert!(run.fault.starts_with("WRITE_UNMAPPED"), "{}", run.fault);
    // With every page mapped, each of the two runs took most of a minute.
    assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
}

#[test]
fn writes_are_recorded_then_undone() {
    let (mut emulator, _) = emulator(&[0xc7, 0x01, 0x2a, 0x00, 0x00, 0x00, 0xc3]);
    let run = run_case(&mut emulator, 7, 11);
    assert_eq!(run.status, Status::Ok);
    assert!(!run.writes.is_empty());
    assert!(run.writes.values().any(|byte| *byte == 0x2a));
    assert_eq!(run, run_case(&mut emulator, 7, 11));
}

#[test]
fn non_canonical_write_aliasing_fake_matches_across_game_and_ours() {
    use crate::engines::binary::signature::Signature;
    // Regression test for seed 3701 AutoArray<Elem32>::Add (`0x14138f120`, `0x1410861b0`, etc.):
    // `arg1->data = 0x4120_0000_0000_0064` + `count * 32 = 0x1_5800_0000` lands at `FAKE + 0x64`
    // after Unicorn's 52-bit address truncation. With `FAKE` mapped `Prot::ALL`, Unicorn 2.1.5
    // misclassified writes to `FAKE` as SMC against code at `SCRATCH`, double-firing `on_write`
    // and dropping the trailing `arg1+0x8` store only on `ours`.
    let call_target = IMAGE_BASE + 0x2000;
    let game_rel = (call_target as i64 - (ADDRESS + 0x2f + 5) as i64) as i32;
    let ours_rel = (call_target as i64
        - (crate::engines::binary::recomp_link::SCRATCH + 0x2f + 5) as i64)
        as i32;
    let orig_code = code_of(&[
        &[0x48, 0x89, 0x5c, 0x24, 0x08, 0x57, 0x48, 0x83, 0xec, 0x20],
        &[
            0x8b, 0x41, 0x10, 0x48, 0x8b, 0xfa, 0x8b, 0x51, 0x08, 0x48, 0x8b, 0xd9,
        ],
        &[
            0x3b, 0xd0, 0x7c, 0x1a, 0xd1, 0xf8, 0xb9, 0x20, 0x00, 0x00, 0x00,
        ],
        &[
            0x3b, 0xc1, 0x0f, 0x4c, 0xc1, 0x48, 0x8b, 0xcb, 0x44, 0x8d, 0x04, 0x10, 0xff, 0xc2,
        ],
        &[0xe8],
        &game_rel.to_le_bytes(),
        &[
            0x48, 0x63, 0x4b, 0x08, 0x8b, 0x07, 0x48, 0xc1, 0xe1, 0x05, 0x48, 0x03, 0x0b,
        ],
        &[
            0x89, 0x01, 0x8b, 0x47, 0x04, 0x89, 0x41, 0x04, 0x8b, 0x47, 0x08, 0x89, 0x41, 0x08,
        ],
        &[
            0x8b, 0x47, 0x0c, 0x89, 0x41, 0x0c, 0x0f, 0xb6, 0x47, 0x10, 0x88, 0x41, 0x10,
        ],
        &[
            0x0f, 0xb6, 0x47, 0x11, 0x88, 0x41, 0x11, 0x0f, 0xb6, 0x47, 0x12, 0x88, 0x41, 0x12,
        ],
        &[
            0x0f, 0xb6, 0x47, 0x13, 0x88, 0x41, 0x13, 0x48, 0x8b, 0x47, 0x18, 0x48, 0x89, 0x41,
            0x18,
        ],
        &[0x8b, 0x43, 0x08, 0x8d, 0x48, 0x01, 0x89, 0x4b, 0x08],
        &[
            0x48, 0x8b, 0x5c, 0x24, 0x30, 0x48, 0x83, 0xc4, 0x20, 0x5f, 0xc3,
        ],
    ]);
    let ours_code = code_of(&[
        &[0x48, 0x89, 0x5c, 0x24, 0x08, 0x57, 0x48, 0x83, 0xec, 0x20],
        &[
            0x8b, 0x41, 0x10, 0x48, 0x8b, 0xfa, 0x8b, 0x51, 0x08, 0x48, 0x8b, 0xd9,
        ],
        &[
            0x3b, 0xc2, 0x7f, 0x1a, 0xd1, 0xf8, 0xb9, 0x20, 0x00, 0x00, 0x00,
        ],
        &[
            0x3b, 0xc1, 0x0f, 0x4c, 0xc1, 0x48, 0x8b, 0xcb, 0x44, 0x8d, 0x04, 0x10, 0xff, 0xc2,
        ],
        &[0xe8],
        &ours_rel.to_le_bytes(),
        &[
            0x48, 0x63, 0x4b, 0x08, 0x8b, 0x07, 0x48, 0xc1, 0xe1, 0x05, 0x48, 0x03, 0x0b,
        ],
        &[
            0x89, 0x01, 0x8b, 0x47, 0x04, 0x89, 0x41, 0x04, 0x8b, 0x47, 0x08, 0x89, 0x41, 0x08,
        ],
        &[
            0x8b, 0x47, 0x0c, 0x89, 0x41, 0x0c, 0x0f, 0xb6, 0x47, 0x10, 0x88, 0x41, 0x10,
        ],
        &[
            0x0f, 0xb6, 0x47, 0x11, 0x88, 0x41, 0x11, 0x0f, 0xb6, 0x47, 0x12, 0x88, 0x41, 0x12,
        ],
        &[
            0x0f, 0xb6, 0x47, 0x13, 0x88, 0x41, 0x13, 0x48, 0x8b, 0x47, 0x18, 0x48, 0x89, 0x41,
            0x18,
        ],
        &[0x8b, 0x43, 0x08, 0xff, 0xc0, 0x89, 0x43, 0x08],
        &[
            0x48, 0x8b, 0x5c, 0x24, 0x30, 0x48, 0x83, 0xc4, 0x20, 0x5f, 0xc3,
        ],
    ]);
    let game = image_with(&orig_code);
    let scratch = crate::engines::binary::recomp_link::SCRATCH;
    let linked = LinkedRecomp {
        entry: scratch,
        blobs: vec![(scratch, ours_code.clone())],
        code: vec![(scratch, scratch + ours_code.len() as u64)],
        section_bases: HashMap::new(),
        notes: Vec::new(),
    };
    let mut emulator = Emulator::new(game, &linked).expect("map emulator");
    let own =
        Signature::parse("void __cdecl FUN_14138f120(__int64 * __ptr64,unsigned int * __ptr64)")
            .expect("parse own sig");
    let callee = Signature::parse("void __cdecl FUN_1413a39a0(__int64 * __ptr64,int,int)")
        .expect("parse callee sig");
    let signatures = Arc::new(HashMap::from([(call_target, callee)]));
    let extra_ints = [32i64, 31, 33, 0x10, 0x18, 8, 4, 1, 0, 5];
    let spec_orig = RunSpec {
        entry: ADDRESS,
        low: ADDRESS,
        high: ADDRESS + orig_code.len() as u64,
        extra: &[],
        seed: 3701,
        own: Some(&own),
        signatures: &signatures,
        preserved_volatiles: None,
        probes: &[],
        noreturn: &[],
        field_offsets: &[],
        extra_ints: &extra_ints,
        extra_floats: &[],
        extra_ptrs: &[],
        extra_pointers: &[],
        signed_results: false,
        counted_objects: false,
        overrides: None,
        call_sites: None,
        indirect_hints: &[],
        indirect_stack_slots: 0,
        need_coverage: true,
    };
    let spec_recomp = RunSpec {
        entry: scratch,
        low: ADDRESS,
        high: ADDRESS,
        extra: &linked.code,
        seed: 3701,
        own: Some(&own),
        signatures: &signatures,
        preserved_volatiles: None,
        probes: &[],
        noreturn: &[],
        field_offsets: &[],
        extra_ints: &extra_ints,
        extra_floats: &[],
        extra_ptrs: &[],
        extra_pointers: &[],
        signed_results: false,
        counted_objects: false,
        overrides: None,
        call_sites: None,
        indirect_hints: &[],
        indirect_stack_slots: 0,
        need_coverage: true,
    };
    let orig = emulator.run_traced(&spec_orig);
    let recomp = emulator.run_traced(&spec_recomp);
    assert_eq!(orig.run.status, Status::Ok);
    assert_eq!(recomp.run.status, Status::Ok);
    assert_eq!(orig.run.writes, recomp.run.writes);
    assert_eq!(orig.writes_ordered.len(), 10);
    assert_eq!(recomp.writes_ordered.len(), 10);
}

#[test]
fn calls_to_fake_stand_in_are_still_stubbed() {
    // `mov rax, FAKE; call rax; ret`: calling an unresolved external stand-in at `FAKE`
    // must still trap via `FETCH_PROT -> leave()` and record the call target.
    let fake = crate::engines::binary::recomp_link::FAKE;
    let code = code_of(&[&[0x48, 0xb8], &fake.to_le_bytes(), &[0xff, 0xd0, 0xc3]]);
    let (mut emulator, _) = emulator(&code);
    let run = run_case(&mut emulator, code.len(), 1);
    assert_eq!(run.status, Status::Ok, "fault={}", run.fault);
    assert_eq!(run.calls.len(), 1);
    assert_eq!(run.calls[0].target, fake);
}

#[test]
fn write_into_scratch_faults_identically_without_self_overwriting_ours() {
    use crate::engines::emulator::seeded_values::ARENA;
    // Regression test for `simul-weather` matrix loops (`0x1418cb9c0` seed 49, etc.):
    // with `data = 0`, `stride = 0x3e80_0000`, `count = 1000`, `idx = 8`, iteration
    // `i = 456` computes `(uint32_t)(stride * 456 + 8) * 4 = 0x1_5000_0020 == SCRATCH + 0x20`.
    // With `SCRATCH` mapped `Prot::ALL`, `ours` overwrote its own instructions at `+0x20`
    // while `game` succeeded. With `SCRATCH` mapped `Prot::READ | Prot::EXEC`, both sides
    // fault identically with `WRITE_PROT` after the exact same 456 stores.
    let loop_code = code_of(&[
        &[0x31, 0xc0],             // 0x00: xor eax, eax
        &[0x39, 0x41, 0x10],       // 0x02: cmp [rcx+0x10], eax
        &[0x76, 0x22],             // 0x05: jbe +0x22 (0x29)
        &[0x44, 0x8b, 0x41, 0x0c], // 0x07: mov r8d, [rcx+0xc]
        &[0x4c, 0x8b, 0x09],       // 0x0b: mov r9, [rcx]
        &[0x44, 0x0f, 0xaf, 0xc0], // 0x0e: imul r8d, eax
        &[0x41, 0x01, 0xd0],       // 0x12: add r8d, edx
        &[0xff, 0xc0],             // 0x15: inc eax
        &[0x90; 9],                // 0x17..0x20: align store onto SCRATCH + 0x20
        &[0x43, 0x89, 0x04, 0x81], // 0x20: mov [r9 + r8*4], eax
        &[0x3b, 0x41, 0x10],       // 0x24: cmp eax, [rcx+0x10]
        &[0x72, 0xde],             // 0x27: jb -0x22 (0x07)
        &[0xc3],                   // 0x29: ret
    ]);
    let game = image_with(&loop_code);
    let scratch = crate::engines::binary::recomp_link::SCRATCH;
    let linked = LinkedRecomp {
        entry: scratch,
        blobs: vec![(scratch, loop_code.clone())],
        code: vec![(scratch, scratch + loop_code.len() as u64)],
        section_bases: HashMap::new(),
        notes: Vec::new(),
    };
    let mut emulator = Emulator::new(game, &linked).expect("map emulator");
    let arr_addr = ARENA + 0x10000;
    let mut arr_bytes = Vec::with_capacity(20);
    arr_bytes.extend_from_slice(&0u64.to_le_bytes()); // data = NULL
    arr_bytes.extend_from_slice(&0u32.to_le_bytes()); // pad8
    arr_bytes.extend_from_slice(&0x3e80_0000u32.to_le_bytes()); // stride = 0.25f
    arr_bytes.extend_from_slice(&1000u32.to_le_bytes()); // count = 1000
    let overrides = Overrides {
        args: vec![(0, arr_addr), (1, 8)],
        mem: vec![(arr_addr, arr_bytes)],
        calls: Vec::new(),
        callees: Vec::new(),
        value_bias: ValueSourceBias::default(),
    };
    let signatures = Arc::new(HashMap::new());
    let spec_orig = RunSpec {
        entry: ADDRESS,
        low: ADDRESS,
        high: ADDRESS + loop_code.len() as u64,
        extra: &[],
        seed: 49,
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
        overrides: Some(&overrides),
        call_sites: None,
        indirect_hints: &[],
        indirect_stack_slots: 0,
        need_coverage: true,
    };
    let spec_recomp = RunSpec {
        entry: scratch,
        low: ADDRESS,
        high: ADDRESS,
        extra: &linked.code,
        seed: 49,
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
        overrides: Some(&overrides),
        call_sites: None,
        indirect_hints: &[],
        indirect_stack_slots: 0,
        need_coverage: true,
    };
    let orig = emulator.run(&spec_orig);
    let recomp = emulator.run(&spec_recomp);
    assert_eq!(orig.status, Status::Fault, "game: {}", orig.fault);
    assert_eq!(recomp.status, Status::Fault, "ours: {}", recomp.fault);
    assert!(
        orig.fault.starts_with("WRITE_PROT"),
        "game fault: {}",
        orig.fault
    );
    assert!(
        recomp.fault.starts_with("WRITE_PROT"),
        "ours fault: {}",
        recomp.fault
    );
    assert_eq!(orig.writes, recomp.writes);
    // Iterations 0..=455 complete and iteration 456's attempted store at `SCRATCH + 0x20`
    // is observed identically by `on_write` before Unicorn aborts with `WRITE_PROT`.
    assert_eq!(orig.writes.len(), 457 * 4);
    assert!(recomp.writes.contains_key(&(scratch + 0x20)));
    let mut code_at_20 = [0u8; 4];
    emulator.read_scratch_test(scratch + 0x20, &mut code_at_20);
    assert_eq!(code_at_20, [0x43, 0x89, 0x04, 0x81]);
    assert_eq!(emulator.run(&spec_recomp), recomp);
}

#[test]
fn write_into_orig_text_faults_identically_without_self_overwriting_game() {
    // Regression test for `shared/free_1401438d0` (`0x140144500` seed 14): when a seeded pointer
    // lands inside non-writable PE `.text` (e.g. a function pointer like `0x140143f30` reused as
    // a buffer base), writing into `.text` previously mapped `Prot::ALL` let `orig` overwrite its
    // own instructions (`INSN_INVALID`) while `recomp` (mapped in `SCRATCH`) kept running.
    // With `.text` mapped `Prot::READ | Prot::EXEC`, BOTH `orig` and `recomp` fault identically
    // with `WRITE_PROT` on the very first store across both FastVM and Unicorn.
    let loop_code = code_of(&[
        &[0x31, 0xc0],                         // xor eax, eax
        &[0xc7, 0x01, 0x78, 0x56, 0x34, 0x12], // mov dword ptr [rcx], 0x12345678 -> WRITE_PROT
        &[0x48, 0x83, 0xc1, 0x04],             // add rcx, 4
        &[0xff, 0xc0],                         // inc eax
        &[0x83, 0xf8, 0x08],                   // cmp eax, 8
        &[0x72, 0xef],                         // jb loop
        &[0xc3],                               // ret
    ]);
    let game = image_with(&loop_code);
    let scratch = crate::engines::binary::recomp_link::SCRATCH;
    let linked = LinkedRecomp {
        entry: scratch,
        blobs: vec![(scratch, loop_code.clone())],
        code: vec![(scratch, scratch + loop_code.len() as u64)],
        section_bases: HashMap::new(),
        notes: Vec::new(),
    };
    let overrides = Overrides {
        args: vec![(0, ADDRESS)],
        mem: Vec::new(),
        calls: Vec::new(),
        callees: Vec::new(),
        value_bias: ValueSourceBias::default(),
    };
    let signatures = Arc::new(HashMap::new());
    let spec_orig = RunSpec {
        entry: ADDRESS,
        low: ADDRESS,
        high: ADDRESS + loop_code.len() as u64,
        extra: &[],
        seed: 14,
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
        overrides: Some(&overrides),
        call_sites: None,
        indirect_hints: &[],
        indirect_stack_slots: 0,
        need_coverage: true,
    };
    let spec_recomp = RunSpec {
        entry: scratch,
        low: ADDRESS,
        high: ADDRESS,
        extra: &linked.code,
        ..spec_orig
    };
    for force_unicorn in [false, true] {
        let mut emulator = Emulator::new(game.clone(), &linked).expect("map emulator");
        emulator.set_force_unicorn(force_unicorn);
        let orig = emulator.run(&spec_orig);
        let recomp = emulator.run(&spec_recomp);
        assert_eq!(orig.status, Status::Fault, "unicorn={force_unicorn}");
        assert_eq!(recomp.status, Status::Fault, "unicorn={force_unicorn}");
        assert!(orig.fault.starts_with("WRITE_PROT"), "orig={}", orig.fault);
        assert!(
            recomp.fault.starts_with("WRITE_PROT"),
            "recomp={}",
            recomp.fault
        );
        assert_eq!(orig.writes, recomp.writes, "unicorn={force_unicorn}");
        assert_eq!(orig.writes.len(), 4);
        assert!(orig.writes.contains_key(&ADDRESS));
    }
}

#[test]
fn reload_linked_replaces_blobs_in_read_exec_scratch() {
    let game = image_with(&[0xc3]);
    let scratch = crate::engines::binary::recomp_link::SCRATCH;
    let blob_a = vec![0xb8, 0x11, 0x00, 0x00, 0x00, 0xc3]; // mov eax, 0x11; ret
    let blob_b = vec![0xb8, 0x22, 0x00, 0x00, 0x00, 0xc3]; // mov eax, 0x22; ret
    let linked_a = LinkedRecomp {
        entry: scratch,
        blobs: vec![(scratch, blob_a.clone())],
        code: vec![(scratch, scratch + blob_a.len() as u64)],
        section_bases: HashMap::new(),
        notes: Vec::new(),
    };
    let linked_b = LinkedRecomp {
        entry: scratch,
        blobs: vec![(scratch, blob_b.clone())],
        code: vec![(scratch, scratch + blob_b.len() as u64)],
        section_bases: HashMap::new(),
        notes: Vec::new(),
    };
    let signatures = Arc::new(HashMap::new());
    let run_scratch = |emulator: &mut Emulator, code_ranges: &[(u64, u64)]| {
        emulator.run(&RunSpec {
            entry: scratch,
            low: ADDRESS,
            high: ADDRESS,
            extra: code_ranges,
            seed: 1,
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
            overrides: None,
            call_sites: None,
            indirect_hints: &[],
            indirect_stack_slots: 0,
            need_coverage: true,
        })
    };
    let r1 = Emulator::with_cached(game.clone(), &linked_a, |m| run_scratch(m, &linked_a.code))
        .expect("run blob A");
    assert_eq!(r1.status, Status::Ok);
    assert_eq!(r1.rax, 0x11);
    let r2 = Emulator::with_cached(game, &linked_b, |m| run_scratch(m, &linked_b.code))
        .expect("run blob B");
    assert_eq!(r2.status, Status::Ok);
    assert_eq!(r2.rax, 0x22);
}

#[test]
fn stack_stand_in_write_len_protects_sentinel_home_slots_and_pointer_to_pointer() {
    use super::super::core::memory_map::ENTRY_RSP;
    use super::super::core::registers::{note_home_write, stack_stand_in_write_len};

    // Local frame below ENTRY_RSP never bleeds into SENTINEL at [ENTRY_RSP..+8).
    assert_eq!(stack_stand_in_write_len(ENTRY_RSP - 0x20, 24, 0), 24);
    assert_eq!(stack_stand_in_write_len(ENTRY_RSP - 8, 24, 0), 8);
    assert_eq!(stack_stand_in_write_len(ENTRY_RSP - 0x20, 8, 0), 8);
    // SENTINEL slot itself is never overwritten.
    assert_eq!(stack_stand_in_write_len(ENTRY_RSP, 24, 0), 0);
    assert_eq!(stack_stand_in_write_len(ENTRY_RSP + 4, 24, 0), 0);

    // Win64 home space [ENTRY_RSP+8..+0x28): unwritten adjacent slots allow multi-slot structs,
    // while already-written register spills or locals stop the write at the slot boundary.
    assert_eq!(stack_stand_in_write_len(ENTRY_RSP + 8, 24, 0), 24);
    let mut home = 0u8;
    note_home_write(&mut home, ENTRY_RSP + 0x10, ENTRY_RSP + 0x18); // saved rbx at slot 1
    assert_eq!(home, 0b0010);
    // Writing through &key at slot 0 stops at slot 1 (8 bytes), preserving saved rbx and slot 2.
    assert_eq!(stack_stand_in_write_len(ENTRY_RSP + 8, 24, home), 8);
    // Slot 2 (+0x18) followed by written slot 3 (+0x20, saved rsi) stops at slot 3 (8 bytes).
    note_home_write(&mut home, ENTRY_RSP + 0x20, ENTRY_RSP + 0x28);
    assert_eq!(stack_stand_in_write_len(ENTRY_RSP + 0x18, 24, home), 8);
    // Incoming stack arguments at +0x28.. are bounded to their 8-byte slot.
    assert_eq!(stack_stand_in_write_len(ENTRY_RSP + 0x28, 24, 0), 8);
}

#[test]
fn stand_in_call_on_home_slot_preserves_adjacent_saved_register_and_local() {
    // Reproduces the MSVC /O2 RStringB home-space layout (MineTrigger / ParamClassArrayItem):
    //   [entry_rsp + 0x08] = &key (passed in rdx to callee)
    //   [entry_rsp + 0x10] = saved rbx (written in prologue)
    //   [entry_rsp + 0x18] = live local pointer (written before callee)
    // Stubbing the call with rdx = entry_rsp + 0x08 must NOT clobber +0x10 or +0x18.
    let code = code_of(&[
        &[0x48, 0x89, 0x5c, 0x24, 0x10], // mov [rsp + 0x10], rbx
        &[0x48, 0x83, 0xec, 0x28],       // sub rsp, 0x28 (entry_rsp = rsp + 0x28)
        &[0x48, 0xb8],
        &0x1122_3344_5566_7788u64.to_le_bytes(), // movabs rax, sentinel_local
        &[0x48, 0x89, 0x44, 0x24, 0x40],         // mov [rsp + 0x40], rax  (entry_rsp + 0x18)
        &[0x48, 0x89, 0x4c, 0x24, 0x30],         // mov [rsp + 0x30], rcx  (entry_rsp + 0x08)
        &[0x48, 0x8d, 0x54, 0x24, 0x30],         // lea rdx, [rsp + 0x30]  (&key)
        &[0xe8, 0x00, 0x10, 0x00, 0x00],         // call stubbed callee
        &[0x48, 0x8b, 0x44, 0x24, 0x40],         // mov rax, [rsp + 0x40]  (reload local)
        &[0x48, 0x33, 0x44, 0x24, 0x38],         // xor rax, [rsp + 0x38]  (saved rbx)
        &[0x48, 0x83, 0xc4, 0x28],               // add rsp, 0x28
        &[0xc3],                                 // ret
    ]);
    let (mut m, _) = emulator(&code);
    for seed in 1..=16 {
        let run = run_case(&mut m, code.len(), seed);
        assert_eq!(run.status, Status::Ok, "seed {seed}: {}", run.fault);
        // Saved rbx at entry is 0 (Unicorn initial GP register), so rax ^ rbx == sentinel_local.
        assert_eq!(
            run.rax, 0x1122_3344_5566_7788,
            "seed {seed}: adjacent home-space local or saved rbx was clobbered by stub write"
        );
    }
}

impl Emulator {
    fn set_lazy_pages(&mut self, _mapped: usize, limit: usize) {
        self.set_lazy_limit_test(limit);
    }

    fn set_fetched_limit(&mut self, limit: usize) {
        self.set_force_unicorn(true);
        self.ensure_unicorn_mut().emu.get_data_mut().fetched_limit = limit;
    }
}
