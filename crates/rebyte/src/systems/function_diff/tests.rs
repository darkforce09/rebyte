//! Unit tests for decoding, call alignment, regions, frame, histograms and constants.

use std::collections::HashMap;

use iced_x86::Instruction;

use super::analysis::{Analysis, Side};
use super::calls::{CallSite, PairKind, align, call_sites};
use super::constants::{constant_deltas, render_constant};
use super::decoded::{CallSig, Insn, Reference, References, StackBase, decode};
use super::frame::{prologue, stack_slots};
use super::regions::{
    RegionSpec, opcode_deltas, parse_ranges, parse_region_count, plan, render_deltas,
};

/// References by field offset, for hand-assembled code decoded at `ip = 0`.
#[derive(Default)]
struct TestRefs {
    fields: HashMap<u32, Reference>,
}

impl References for TestRefs {
    fn resolve(&self, _instruction: &Instruction, field: u32) -> Option<Reference> {
        self.fields.get(&field).cloned()
    }

    fn read_only(&self, _address: u64, _size: usize) -> Option<Vec<u8>> {
        None
    }
}

const HALF: [u8; 4] = 0.5f32.to_le_bytes();

/// A small function with an MSVC-shaped prologue, two calls, a float constant and stack use.
fn fixture(first: Reference, second: Reference, constant: [u8; 4]) -> (Vec<u8>, Vec<Insn>) {
    let code: Vec<u8> = [
        &[0x48, 0x8B, 0xC4][..],               // 00 mov rax, rsp
        &[0x55],                               // 03 push rbp
        &[0x41, 0x55],                         // 04 push r13
        &[0x48, 0x8D, 0x68, 0xE8],             // 06 lea rbp, [rax-0x18]
        &[0x48, 0x83, 0xEC, 0x40],             // 0a sub rsp, 0x40
        &[0x0F, 0x29, 0x70, 0xD8],             // 0e movaps [rax-0x28], xmm6
        &[0x44, 0x0F, 0x29, 0x70, 0xC8],       // 12 movaps [rax-0x38], xmm14
        &[0x48, 0x8D, 0x4D, 0xF0],             // 17 lea rcx, [rbp-0x10]
        &[0xE8, 0, 0, 0, 0],                   // 1b call (field 1c)
        &[0xF3, 0x0F, 0x10, 0x05, 0, 0, 0, 0], // 20 movss xmm0, [rip] (field 24)
        &[0x89, 0x45, 0x08],                   // 28 mov [rbp+8], eax
        &[0xE8, 0, 0, 0, 0],                   // 2b call (field 2c)
        &[0xC3],                               // 30 ret
    ]
    .concat();
    let refs = TestRefs {
        fields: HashMap::from([
            (0x1c, first),
            (0x24, Reference::Literal(constant.to_vec())),
            (0x2c, second),
        ]),
    };
    let insns = decode(&code, 0, &refs);
    (code, insns)
}

#[test]
fn decode_resolves_calls_constants_and_stack_slots() {
    let (_, insns) = fixture(
        Reference::Address(0x1401437e0),
        Reference::Name("memset".into()),
        HALF,
    );
    assert_eq!(insns.len(), 13);
    let calls = call_sites(&insns);
    assert_eq!(
        calls
            .iter()
            .map(|c| (c.off, c.sig.clone()))
            .collect::<Vec<_>>(),
        vec![
            (0x1b, CallSig::Address(0x1401437e0)),
            (0x2b, CallSig::Name("memset".into()))
        ]
    );
    // The call's rel32 and the rip displacement are masked; other bytes stay.
    assert_eq!(insns[8].masked, vec![0xE8, 0, 0, 0, 0]);
    assert_eq!(insns[9].constant.as_deref(), Some(&HALF[..]));
    let lea = insns[7].stack.expect("lea rcx, [rbp-0x10]");
    assert_eq!(
        (lea.base, lea.disp, lea.address_taken),
        (StackBase::Rbp, -0x10, true)
    );
    let store = insns[10].stack.expect("mov [rbp+8], eax");
    assert_eq!((store.disp, store.address_taken), (8, false));
}

#[test]
fn prologue_reads_pushes_frame_allocation_and_xmm_save_order() {
    let (_, insns) = fixture(Reference::Address(1), Reference::Address(2), HALF);
    let p = prologue(&insns);
    assert_eq!(p.pushes, vec!["rbp", "r13"]);
    assert_eq!(p.frame_pointer.as_deref(), Some("lea rbp,[rax-0x18]"));
    assert_eq!(p.stack_alloc, Some(0x40));
    let saves: Vec<(&str, &str)> = p
        .xmm_saves
        .iter()
        .map(|s| (s.register.as_str(), s.slot.as_str()))
        .collect();
    assert_eq!(saves, vec![("xmm6", "[rax-0x28]"), ("xmm14", "[rax-0x38]")]);
    assert_eq!(
        p.render(),
        "push rbp r13 | lea rbp,[rax-0x18] | sub rsp,0x40 | xmm saves xmm6 xmm14"
    );
}

#[test]
fn stack_slots_count_distinct_address_taken_and_accessed_slots() {
    let (_, insns) = fixture(Reference::Address(1), Reference::Address(2), HALF);
    let slots = stack_slots(&insns);
    assert_eq!(
        slots.address_taken.into_iter().collect::<Vec<_>>(),
        vec![(StackBase::Rbp, -0x10)]
    );
    assert_eq!(
        slots.accessed.into_iter().collect::<Vec<_>>(),
        vec![(StackBase::Rbp, -0x10), (StackBase::Rbp, 8)]
    );
}

fn site(insn: usize, sig: CallSig) -> CallSite {
    CallSite {
        insn,
        off: insn as u32,
        sig,
    }
}

#[test]
fn call_alignment_pairs_exact_soft_and_mismatched_calls() {
    let orig = vec![
        site(1, CallSig::Address(0xA)),
        site(2, CallSig::Address(0xB)),
        site(3, CallSig::Slot(0x18)),
        site(4, CallSig::Address(0xC)),
        site(5, CallSig::Address(0xD)),
    ];
    let recomp = vec![
        site(1, CallSig::Address(0xA)),
        site(2, CallSig::Name("memcpy".into())),
        site(3, CallSig::Slot(0x20)),
        site(4, CallSig::Address(0xC)),
    ];
    let a = align(&orig, &recomp);
    let kinds: Vec<(usize, usize, PairKind)> =
        a.pairs.iter().map(|p| (p.orig, p.recomp, p.kind)).collect();
    assert_eq!(
        kinds,
        vec![
            (0, 0, PairKind::Exact),
            (1, 1, PairKind::Soft),
            (2, 2, PairKind::Mismatch),
            (3, 3, PairKind::Exact),
        ]
    );
    assert_eq!(a.orig_only, vec![4]);
    assert!(a.recomp_only.is_empty());
    assert_eq!((a.matched(), a.soft()), (3, 1));
}

/// `nop` runs separated by calls to `0x140000000 + k`; `extra[k]` extra nops before call k.
fn call_program(gaps: &[usize]) -> (Vec<u8>, Vec<Insn>) {
    let mut code = Vec::new();
    let mut refs = TestRefs::default();
    for (k, &gap) in gaps.iter().enumerate() {
        code.extend(std::iter::repeat_n(0x90u8, gap));
        refs.fields.insert(
            code.len() as u32 + 1,
            Reference::Address(0x140000000 + k as u64),
        );
        code.extend([0xE8, 0, 0, 0, 0]);
    }
    code.push(0xC3);
    let insns = decode(&code, 0, &refs);
    (code, insns)
}

fn regions_of(orig: &[usize], recomp: &[usize], spec: &RegionSpec) -> Vec<(usize, usize)> {
    let (_, o) = call_program(orig);
    let (_, r) = call_program(recomp);
    let (oc, rc) = (call_sites(&o), call_sites(&r));
    plan(&o, &r, &oc, &rc, &align(&oc, &rc), spec)
        .iter()
        .map(|region| (region.orig.start, region.recomp.start))
        .collect()
}

#[test]
fn per_call_regions_start_at_each_aligned_call_on_both_sides() {
    // Calls sit at insn 2, 6, 8 (orig) and 3, 7, 9 (recomp: one extra nop up front).
    let starts = regions_of(&[2, 3, 1], &[3, 3, 1], &RegionSpec::PerCall);
    assert_eq!(starts, vec![(0, 0), (2, 3), (6, 7), (8, 9)]);
}

#[test]
fn counted_regions_cut_at_the_aligned_call_nearest_each_even_boundary() {
    // Orig calls at byte 10, 25, 40, 85; function ends at 91.
    let starts = regions_of(&[10, 10, 10, 40], &[10, 10, 10, 40], &RegionSpec::Count(2));
    // 91 / 2 = 45: the call at byte 40 (insn 32) is nearest.
    assert_eq!(starts, vec![(0, 0), (32, 32)]);
}

#[test]
fn ranges_cut_at_the_first_aligned_call_inside_each_range() {
    let spec = parse_ranges("0x0-0x14,0x14-0x30,0x30-0x60").expect("ranges");
    // Calls at byte 10, 25, 40, 85.
    let starts = regions_of(&[10, 10, 10, 40], &[10, 10, 10, 40], &spec);
    // Each range's first call starts a region: byte 10 (insn 10), byte 25 (insn 21), and
    // byte 85 (insn 73); the call at byte 40 is the second call of the middle range.
    assert_eq!(starts, vec![(0, 0), (10, 10), (21, 21), (73, 73)]);
}

#[test]
fn region_flags_parse_counts_calls_and_ranges() {
    assert_eq!(parse_region_count("12"), Ok(RegionSpec::Count(12)));
    assert_eq!(parse_region_count("calls"), Ok(RegionSpec::PerCall));
    assert!(parse_region_count("0").is_err());
    assert_eq!(
        parse_ranges("0x9c-0x4b9, 0-0x9c"),
        Ok(RegionSpec::Ranges(vec![(0, 0x9c), (0x9c, 0x4b9)]))
    );
    assert!(parse_ranges("0x10-0x10").is_err());
}

#[test]
fn opcode_deltas_list_only_changed_mnemonics_largest_first() {
    let (_, o) = call_program(&[3, 1]);
    let (_, r) = call_program(&[1, 1, 0]);
    let deltas = opcode_deltas(&o, &r);
    assert_eq!(render_deltas(&deltas, 8), "nop:-2 call:+1");
    assert_eq!(render_deltas(&deltas, 1), "nop:-2 (+1 more)");
    assert!(opcode_deltas(&o, &o).is_empty());
}

#[test]
fn constant_deltas_count_references_by_value() {
    let (_, o) = fixture(Reference::Address(1), Reference::Address(2), HALF);
    let (_, r) = fixture(
        Reference::Address(1),
        Reference::Address(2),
        40.0f32.to_le_bytes(),
    );
    let deltas: Vec<(String, usize, usize)> = constant_deltas(&o, &r, false)
        .into_iter()
        .map(|d| (d.value, d.orig, d.recomp))
        .collect();
    assert_eq!(
        deltas,
        vec![("0.5f".to_string(), 1, 0), ("40.0f".to_string(), 0, 1)]
    );
    assert!(constant_deltas(&o, &o, false).is_empty());
    assert_eq!(constant_deltas(&o, &o, true).len(), 1);
    assert_eq!(render_constant(&2.0f64.to_le_bytes()), "2.0");
    let mut mask = [0u8; 16];
    mask[3] = 0x80;
    assert_eq!(
        render_constant(&mask),
        "xmm@00000000000000000000000080000000"
    );
}

#[test]
fn analysis_finds_first_mismatch_in_lockstep_and_identical_regions() {
    let (oc, o) = fixture(Reference::Address(1), Reference::Address(2), HALF);
    let same = Analysis::new(
        Side::new(oc.clone(), o.clone()),
        Side::new(oc.clone(), o.clone()),
        &RegionSpec::PerCall,
    );
    assert_eq!(same.first_mismatch(), None);
    assert!(same.stats.iter().all(|s| s.identical));
    assert_eq!(same.fuzzy().pct(), 100.0);

    let (rc, r) = fixture(Reference::Address(1), Reference::Address(3), HALF);
    let differs = Analysis::new(Side::new(oc, o), Side::new(rc, r), &RegionSpec::PerCall);
    // Regions start at call 1 (insn 8) only: call 2 no longer aligns.
    assert_eq!(differs.regions.len(), 2);
    // The second call (orig insn 11) is the first lockstep difference: region 1, index 3.
    assert_eq!(differs.first_mismatch(), Some((1, 3)));
    assert_eq!(differs.position_of(0x2c), Some((1, 3)));
    assert_eq!(differs.stats[1].call_mismatches, 1);
    assert!(differs.stats[0].identical && !differs.stats[1].identical);
}
