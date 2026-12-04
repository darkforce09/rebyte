use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use super::super::runner::cache_key::DIGEST_SOURCES;
use super::super::*;
use super::*;

#[test]
fn a_function_that_probes_its_stack_is_checked() {
    let (orig, size) = framed_orig();
    let recomp = object_calling_the_probe(&framed(0, false), 6);
    let report = check_object(&orig, size, &recomp, None);
    assert_eq!(report.verdict, "equivalent", "{:?}", report.detail);
    assert_eq!(report.runs, 250);
    assert_eq!(report.skipped, 0);
    assert_eq!(report.coverage, 1.0);
    assert!(report.detail.is_empty(), "{:?}", report.detail);
}

#[test]
fn the_probe_is_no_call_of_the_function() {
    // Ours needs no frame, so it calls no probe: the same function all the same.
    let (orig, size) = framed_orig();
    let report = check_object(&orig, size, &object_with(&[0x89, 0xc8, 0xc3]), None);
    assert_eq!(report.verdict, "equivalent", "{:?}", report.detail);
    assert_eq!(report.runs, 250);
}

#[test]
fn a_wrong_function_that_probes_its_stack_differs() {
    let (orig, size) = framed_orig();
    let recomp = object_calling_the_probe(&framed(0, true), 6);
    let report = check_object(&orig, size, &recomp, None);
    assert_eq!(report.verdict, "differs", "{:?}", report.detail);
    assert!(
        report.detail.iter().any(|line| line.contains("returns")),
        "{:?}",
        report.detail
    );
}

#[test]
fn identical_behaviour_is_equivalent() {
    let code = [0x89, 0xc8, 0xc3];
    let report = check_case(&code, &code, None);
    assert_eq!(report.verdict, "equivalent");
    assert_eq!(report.runs, 250);
    assert_eq!(report.coverage, 1.0);
    assert_eq!(report.stopped, "every instruction reached");
}

#[test]
fn different_behaviour_differs_on_the_first_seed() {
    let report = check_case(&[0xb8, 0x2a, 0, 0, 0, 0xc3], &[0x31, 0xc0, 0xc3], None);
    assert_eq!(report.verdict, "differs");
    assert_eq!(report.seed, 1);
    assert!(
        report
            .detail
            .iter()
            .any(|line| line.contains("returns 0x0")),
        "{:?}",
        report.detail
    );
}

#[test]
fn verdicts_are_kept_on_disk() {
    let code = [0x89, 0xc8, 0xc3];
    let cache = tempfile::tempdir().expect("scratch cache");
    let db_path = cache.path().join("rebyte.db");
    let first = check_case(&code, &code, Some(&db_path));
    assert!(!first.cached);
    let second = check_case(&code, &code, Some(&db_path));
    assert!(second.cached);
    assert_eq!(second.verdict, "equivalent");
    assert_eq!(second.runs, first.runs);
}

#[test]
fn missing_functions_have_no_verdict() {
    let orig = image_with(&[0xc3]);
    let coff = object_with(&[0xc3]);
    let symbols = HashMap::new();
    let undecorated = undecorated();
    let options = Options::default();
    let report = check(
        &coff,
        &orig,
        &Target {
            address: ADDRESS + 0x50,
            size: 1,
            decorated: "",
            symbols: &symbols,
            undecorated: &undecorated,
            export: Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check");
    assert_eq!(report.verdict, "no-function");
}

#[test]
fn zero_time_budget_verdict_is_marked_time_budget_and_not_cached_to_disk() {
    let code = [0x89, 0xc8, 0xc3];
    let orig = image_with(&code);
    let coff = object_with(&code);
    let symbols = HashMap::new();
    let undec = undecorated();
    let cache = tempfile::tempdir().expect("scratch cache");
    let db_path = cache.path().join("rebyte.db");
    let options = Options {
        runs: 250,
        min_runs: 250,
        min_coverage: 1.0,
        seconds: 0.0,
        strict_float: false,
    };
    let report = check(
        &coff,
        &orig,
        &Target {
            address: ADDRESS,
            size: code.len(),
            decorated: "",
            symbols: &symbols,
            undecorated: &undec,
            export: Path::new(""),
            cache: Some(&db_path),
            options: &options,
            progress: None,
        },
    )
    .expect("check");
    assert_eq!(report.stopped, "time budget");
    let cached_count = if db_path.is_file() {
        rebyte_storage::Database::open_ro(&db_path)
            .expect("open db")
            .verdicts()
            .count()
            .expect("count verdicts")
    } else {
        0
    };
    assert_eq!(
        cached_count, 0,
        "timed-out verdicts must never be cached to disk"
    );
}

#[test]
fn checker_digest_covers_every_non_test_file_in_digest_folders() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let src_root = manifest_dir.join("src");
    let repo_src_prefix = Path::new("crates/rebyte/src");
    let folders = [
        "engines/binary",
        "engines/emulator",
        "systems/verify/coverage_search",
        "systems/verify/emulation_check",
    ];
    let mut on_disk = BTreeSet::new();
    let mut stack: Vec<PathBuf> = folders.iter().map(|f| src_root.join(f)).collect();
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("read digest dir") {
            let entry = entry.expect("dir entry");
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().and_then(|n| n.to_str()) == Some("tests") {
                    continue;
                }
                if path.starts_with(src_root.join("engines/binary/byte_compare")) {
                    continue;
                }
                stack.push(path);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                if path.file_name().and_then(|n| n.to_str()) == Some("tests.rs") {
                    continue;
                }
                let rel = path.strip_prefix(&src_root).expect("strip src");
                on_disk.insert(
                    repo_src_prefix
                        .join(rel)
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
    }
    let listed: BTreeSet<String> = DIGEST_SOURCES
        .iter()
        .map(|(path, _)| (*path).to_string())
        .collect();
    let missing: Vec<_> = on_disk.difference(&listed).cloned().collect();
    let extra: Vec<_> = listed.difference(&on_disk).cloned().collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "DIGEST_SOURCES out of sync; missing={missing:?}, extra={extra:?}"
    );
}

#[test]
fn orig_cache_key_sensitivity_and_coverage_upgrade() {
    use std::collections::HashSet;
    use std::sync::Arc;

    use super::super::runner::orig_cache::{
        OrigRunKey, compute_orig_context_hash, get, hash_indirect_hints, insert,
    };
    use crate::engines::binary::signature::{Signature, Slot, SlotKind};
    use crate::engines::emulator::{IndirectHint, Run, Status, WriteMap};

    let own = Signature::parse("int __cdecl f(int)").expect("own");
    let sig_a = Signature::parse("void __cdecl g(int * __ptr64)").expect("sig_a");
    let sig_b = Signature::parse("void __cdecl h(int * __ptr64 * __ptr64)").expect("sig_b");
    let sigs_ab = HashMap::from([
        (0x140002000u64, sig_a.clone()),
        (0x140003000, sig_b.clone()),
    ]);
    let sigs_ba = HashMap::from([
        (0x140003000u64, sig_b.clone()),
        (0x140002000, sig_a.clone()),
    ]);
    let vol_ab = HashMap::from([(0x140002000u64, 0x03u16), (0x140003000, 0x10u16)]);
    let vol_ba = HashMap::from([(0x140003000u64, 0x10u16), (0x140002000, 0x03u16)]);

    let base = compute_orig_context_hash(
        7,
        ADDRESS,
        32,
        Some(&own),
        &sigs_ab,
        2,
        &[1, 2],
        &[1.5],
        &[0x140004000],
        &[0x140005000],
        false,
        false,
        &vol_ab,
        &[0x140006000],
        false,
    );
    // Seeded counts change what the game's runs read: the flag is part of the key.
    assert_ne!(
        base,
        compute_orig_context_hash(
            7,
            ADDRESS,
            32,
            Some(&own),
            &sigs_ab,
            2,
            &[1, 2],
            &[1.5],
            &[0x140004000],
            &[0x140005000],
            false,
            true,
            &vol_ab,
            &[0x140006000],
            false,
        )
    );
    // Order-independent for HashMap inputs.
    assert_eq!(
        base,
        compute_orig_context_hash(
            7,
            ADDRESS,
            32,
            Some(&own),
            &sigs_ba,
            2,
            &[1, 2],
            &[1.5],
            &[0x140004000],
            &[0x140005000],
            false,
            false,
            &vol_ba,
            &[0x140006000],
            false,
        )
    );
    // Sensitive to every Guardrail G3 input.
    assert_ne!(
        base,
        compute_orig_context_hash(
            8,
            ADDRESS,
            32,
            Some(&own),
            &sigs_ab,
            2,
            &[1, 2],
            &[1.5],
            &[0x140004000],
            &[0x140005000],
            false,
            false,
            &vol_ab,
            &[0x140006000],
            false,
        )
    );
    assert_ne!(
        base,
        compute_orig_context_hash(
            7,
            ADDRESS,
            32,
            None,
            &sigs_ab,
            2,
            &[1, 2],
            &[1.5],
            &[0x140004000],
            &[0x140005000],
            false,
            false,
            &vol_ab,
            &[0x140006000],
            false,
        )
    );
    assert_ne!(
        base,
        compute_orig_context_hash(
            7,
            ADDRESS,
            32,
            Some(&own),
            &sigs_ab,
            3,
            &[1, 2],
            &[1.5],
            &[0x140004000],
            &[0x140005000],
            false,
            false,
            &vol_ab,
            &[0x140006000],
            false,
        )
    );
    assert_ne!(
        base,
        compute_orig_context_hash(
            7,
            ADDRESS,
            32,
            Some(&own),
            &sigs_ab,
            2,
            &[1, 2],
            &[1.5],
            &[0x140004000],
            &[0x140005000],
            true,
            false,
            &vol_ab,
            &[0x140006000],
            false,
        )
    );
    assert_ne!(
        base,
        compute_orig_context_hash(
            7,
            ADDRESS,
            32,
            Some(&own),
            &sigs_ab,
            2,
            &[1, 2],
            &[1.5],
            &[0x140004000],
            &[0x140005000],
            false,
            false,
            &HashMap::new(),
            &[0x140006000],
            false,
        )
    );

    // strict_float must also separate orig_context_hash so strict audits never collide with
    // standard `/fp:fast` cached orig runs.
    assert_ne!(
        base,
        compute_orig_context_hash(
            7,
            ADDRESS,
            32,
            Some(&own),
            &sigs_ab,
            2,
            &[1, 2],
            &[1.5],
            &[0x140004000],
            &[0x140005000],
            false,
            false,
            &vol_ab,
            &[0x140006000],
            true,
        )
    );

    // Indirect hints hashing: empty & all-None -> 0; distinct targets/caps -> distinct non-zero hashes.
    assert_eq!(hash_indirect_hints(&[]), 0);
    assert_eq!(hash_indirect_hints(&[None, None]), 0);
    let h1 = hash_indirect_hints(&[Some(IndirectHint {
        target: 0x140009000,
        slots: vec![Slot {
            kind: SlotKind::Int,
            bits: 64,
        }],
        stack_write_caps: vec![24],
    })]);
    let h2 = hash_indirect_hints(&[Some(IndirectHint {
        target: 0x140009000,
        slots: vec![Slot {
            kind: SlotKind::Int,
            bits: 64,
        }],
        stack_write_caps: vec![8],
    })]);
    assert_ne!(h1, 0);
    assert_ne!(h2, 0);
    assert_ne!(h1, h2);

    // Coverage upgrade & non-downgrade behavior.
    let key = OrigRunKey {
        context: base ^ 0xdead_beef_cafe_babe_1234_5678_9abc_def0,
        seed: 77,
        hints_hash: h1,
        block_limit: 5000,
    };
    let no_cov = Arc::new(Run {
        status: Status::Ok,
        fault: String::new(),
        calls: Vec::new(),
        writes: WriteMap::default(),
        covered: HashSet::new(),
        rax: 11,
        xmm0: 0,
    });
    let with_cov = Arc::new(Run {
        status: Status::Ok,
        fault: String::new(),
        calls: Vec::new(),
        writes: WriteMap::default(),
        covered: HashSet::from([(0u64, 4u32)]),
        rax: 11,
        xmm0: 0,
    });
    insert(key, Arc::clone(&no_cov), false);
    assert!(get(key, false).is_some());
    assert!(get(key, true).is_none());

    insert(key, Arc::clone(&with_cov), true);
    let upgraded = get(key, true).expect("upgraded entry");
    assert!(upgraded.covered.contains(&(0, 4)));

    // Inserting a coverage-less run must not downgrade an existing covered entry.
    insert(key, no_cov, false);
    let still_covered = get(key, true).expect("must remain covered");
    assert!(still_covered.covered.contains(&(0, 4)));

    // Different block_limit must miss.
    let other_limit = OrigRunKey {
        block_limit: 40_000,
        ..key
    };
    assert!(get(other_limit, false).is_none());
}

#[test]
fn hang_vs_fault_mismatch_is_reported_as_differs_not_skipped() {
    // Infinite loop (`jmp -2`) -> Status::Hang; illegal instruction (`ud2`) -> Status::Fault.
    let hang_code = [0xeb, 0xfe];
    let fault_code = [0x0f, 0x0b];

    let rep_hf = check_case(&hang_code, &fault_code, None);
    assert_eq!(rep_hf.verdict, "differs", "{rep_hf:?}");
    assert!(
        rep_hf
            .detail
            .iter()
            .any(|line| line.contains("hang") && line.contains("fault")),
        "{:?}",
        rep_hf.detail
    );

    let rep_fh = check_case(&fault_code, &hang_code, None);
    assert_eq!(rep_fh.verdict, "differs", "{rep_fh:?}");
    assert!(
        rep_fh
            .detail
            .iter()
            .any(|line| line.contains("fault") && line.contains("hang")),
        "{:?}",
        rep_fh.detail
    );

    // Dual-Fault on both sides is still skipped (not reported as differs).
    let rep_ff = check_case(&fault_code, &fault_code, None);
    assert_ne!(rep_ff.verdict, "differs", "{rep_ff:?}");
    assert!(rep_ff.skipped > 0);
}

#[test]
fn strict_float_rejects_signed_zero_and_nan_payloads_while_standard_keeps_nan_tolerance() {
    use std::collections::HashSet;

    use crate::engines::binary::signature::Signature;
    use crate::engines::emulator::{Call, Run, Status, WriteMap};

    let sig_f32 = Signature::parse("float __cdecl f(float)").expect("f32 sig");
    let make_run = |xmm0: u64, call_arg: Option<u64>| Run {
        status: Status::Ok,
        fault: String::new(),
        calls: call_arg
            .map(|arg| {
                let mut arguments = crate::engines::emulator::core::run_result::CallSlots::new();
                arguments.push(crate::engines::binary::signature::Slot {
                    kind: crate::engines::binary::signature::SlotKind::Float,
                    bits: 32,
                });
                let mut values = crate::engines::emulator::core::run_result::CallValues::new();
                values.push(arg);
                Call {
                    target: 0x140002000,
                    arguments,
                    values,
                    loose: [(0, false); 4],
                    raw_ints: [0; 4],
                    raw_xmms: [arg, 0, 0, 0],
                    raw_stack: Vec::new(),
                    site_known: false,
                    site_arguments: Vec::new(),
                    site_values: Vec::new(),
                    site_stack_write_caps: Vec::new(),
                }
            })
            .into_iter()
            .collect(),
        writes: WriteMap::default(),
        covered: HashSet::new(),
        rax: 0,
        xmm0,
    };

    // 1. Differing NaN payloads: tolerated in standard mode, rejected in strict_float mode.
    let orig_nan = make_run(0x7fc0_0000, Some(0x7fc0_0000));
    let recomp_nan = make_run(0x7fc0_0001, Some(0x7fc0_0002));
    assert!(
        differences(&orig_nan, &recomp_nan, Some(&sig_f32)).is_empty(),
        "standard mode must preserve NaN-to-NaN tolerance"
    );
    let strict_nan_diffs = differences_with_options(&orig_nan, &recomp_nan, Some(&sig_f32), true);
    assert_eq!(strict_nan_diffs.len(), 2, "{strict_nan_diffs:?}");
    assert!(strict_nan_diffs[0].contains("NaN payload/sign mismatch"));
    assert!(strict_nan_diffs[1].contains("NaN payload/sign mismatch"));

    // 2. Signed zero (-0.0f vs +0.0f): rejected with explicit signed-zero label in strict mode.
    let orig_pzero = make_run(0x0000_0000, None);
    let recomp_nzero = make_run(0x8000_0000, None);
    let strict_zero_diffs =
        differences_with_options(&orig_pzero, &recomp_nzero, Some(&sig_f32), true);
    assert_eq!(strict_zero_diffs.len(), 1, "{strict_zero_diffs:?}");
    assert!(strict_zero_diffs[0].contains("signed-zero mismatch"));

    // 3. 1-ULP difference reports exact ULP distance.
    let orig_one = make_run(1.0f32.to_bits() as u64, None);
    let recomp_ulp = make_run((1.0f32.to_bits() + 1) as u64, None);
    let strict_ulp_diffs = differences_with_options(&orig_one, &recomp_ulp, Some(&sig_f32), true);
    assert_eq!(strict_ulp_diffs.len(), 1, "{strict_ulp_diffs:?}");
    assert!(strict_ulp_diffs[0].contains("1 ULP"));
}

#[test]
fn strict_float_corner_bank_catches_reassociation_and_separates_disk_verdict_cache() {
    use crate::engines::binary::signature::Signature;

    // 1. Verify the 256-seed bank injects key IEEE-754 corners deterministically.
    let sig3 = Signature::parse("float __cdecl f(float, float, float)").expect("f32x3");
    let mut seen_bits = BTreeSet::new();
    for idx in 0..STRICT_FLOAT_BANK_SEEDS {
        let (seed, ov) = bank_seed_overrides(idx, Some(&sig3));
        assert_eq!(seed, 0x7f54_0000 + idx as u64);
        assert_eq!(ov.args.len(), 3);
        for &(_, bits) in &ov.args {
            seen_bits.insert(bits as u32);
        }
    }
    for required in [
        0x0000_0000u32, // +0.0f
        0x8000_0000,    // -0.0f
        0x0000_0001,    // subnormal
        0x7f7f_ffff,    // FLT_MAX
        0x7f80_0000,    // +Inf
        0xff80_0000,    // -Inf
        0x7fc0_0000,    // qNaN
        0x7f80_0001,    // sNaN
        0x3380_0000,    // 2^-24 rounding boundary
    ] {
        assert!(
            seen_bits.contains(&required),
            "corner bank missing f32 bit pattern {required:#010x}"
        );
    }

    // 2. End-to-end reassociation divergence caught by the 256-seed corner bank:
    //    orig:   addss xmm0, xmm1; addss xmm0, xmm2; ret   -> (a + b) + c
    //    recomp: addss xmm1, xmm2; addss xmm0, xmm1; ret   -> a + (b + c)
    let orig_reassoc = [0xf3, 0x0f, 0x58, 0xc1, 0xf3, 0x0f, 0x58, 0xc2, 0xc3];
    let recomp_reassoc = [0xf3, 0x0f, 0x58, 0xca, 0xf3, 0x0f, 0x58, 0xc1, 0xc3];
    let orig = image_with(&orig_reassoc);
    let coff = object_with(&recomp_reassoc);
    let symbols = HashMap::new();
    let undec = HashMap::from([(
        NAME.to_string(),
        "float __cdecl f(float, float, float)".to_string(),
    )]);
    let strict_opts = Options {
        runs: 256,
        min_runs: 256,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: true,
    };
    let rep_reassoc = check(
        &coff,
        &orig,
        &Target {
            address: ADDRESS,
            size: orig_reassoc.len(),
            decorated: "",
            symbols: &symbols,
            undecorated: &undec,
            export: Path::new(""),
            cache: None,
            options: &strict_opts,
            progress: None,
        },
    )
    .expect("strict reassoc check");
    assert_eq!(rep_reassoc.verdict, "differs", "{rep_reassoc:?}");
    assert_eq!(rep_reassoc.stopped, "strict-float corner bank divergence");

    // 3. Disk cache isolation: distinct NaN payloads pass in standard mode and cache as
    //    `equivalent`, then MUST NOT hit that cache entry when run with `strict_float: true`.
    //    orig:   mov eax, 0x7fc00000; movd xmm0, eax; ret
    //    recomp: mov eax, 0x7fc00001; movd xmm0, eax; ret
    let orig_nan_code = [0xb8, 0x00, 0x00, 0xc0, 0x7f, 0x66, 0x0f, 0x6e, 0xc0, 0xc3];
    let recomp_nan_code = [0xb8, 0x01, 0x00, 0xc0, 0x7f, 0x66, 0x0f, 0x6e, 0xc0, 0xc3];
    let orig_nan = image_with(&orig_nan_code);
    let coff_nan = object_with(&recomp_nan_code);
    let undec_f = HashMap::from([(NAME.to_string(), "float __cdecl f(float)".to_string())]);
    let cache_dir = tempfile::tempdir().expect("cache tempdir");
    let db_path = cache_dir.path().join("rebyte.db");

    let std_opts = Options {
        runs: 250,
        min_runs: 250,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };
    let std_rep = check(
        &coff_nan,
        &orig_nan,
        &Target {
            address: ADDRESS,
            size: orig_nan_code.len(),
            decorated: "",
            symbols: &symbols,
            undecorated: &undec_f,
            export: Path::new(""),
            cache: Some(&db_path),
            options: &std_opts,
            progress: None,
        },
    )
    .expect("standard nan check");
    assert_eq!(std_rep.verdict, "equivalent", "{std_rep:?}");

    let strict_nan_rep = check(
        &coff_nan,
        &orig_nan,
        &Target {
            address: ADDRESS,
            size: orig_nan_code.len(),
            decorated: "",
            symbols: &symbols,
            undecorated: &undec_f,
            export: Path::new(""),
            cache: Some(&db_path),
            options: &Options {
                strict_float: true,
                ..std_opts
            },
            progress: None,
        },
    )
    .expect("strict nan check");
    assert!(!strict_nan_rep.cached);
    assert_eq!(strict_nan_rep.verdict, "differs", "{strict_nan_rep:?}");
    assert!(
        strict_nan_rep
            .detail
            .iter()
            .any(|line| line.contains("NaN payload/sign mismatch")),
        "{:?}",
        strict_nan_rep.detail
    );

    // Explicit fingerprint separation between standard and strict_float modes.
    let empty_linked = crate::engines::binary::recomp_link::LinkedRecomp {
        entry: 0x1_5000_0000,
        blobs: vec![(0x1_5000_0000, vec![0xc3])],
        code: vec![(0x1_5000_0000, 0x1_5000_0001)],
        section_bases: HashMap::new(),
        notes: Vec::new(),
    };
    let empty_sites = crate::engines::binary::call_sites::CallSites::default();
    let empty_sigs = HashMap::new();
    let fp_std = fingerprint(
        &empty_linked,
        &empty_sites,
        None,
        &empty_sigs,
        ADDRESS,
        1,
        250,
        250,
        1.0,
    );
    let fp_std_explicit = fingerprint_with_strict(
        &empty_linked,
        &empty_sites,
        None,
        &empty_sigs,
        ADDRESS,
        1,
        250,
        250,
        1.0,
        false,
    );
    let fp_strict = fingerprint_with_strict(
        &empty_linked,
        &empty_sites,
        None,
        &empty_sigs,
        ADDRESS,
        1,
        250,
        250,
        1.0,
        true,
    );
    assert_eq!(fp_std, fp_std_explicit);
    assert_ne!(fp_std, fp_strict);
}
