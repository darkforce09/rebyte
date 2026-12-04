use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::engines::binary::signature::Signature;
use crate::engines::emulator::{Run, Status, WriteMap};
use crate::systems::verify::emulation_check::tests::{
    ADDRESS, NAME, image_with, object_with, undecorated,
};
use crate::systems::verify::emulation_check::{
    Options, Target, check, diagnose_single_seed, differences, format_divergence,
};

fn blank_run() -> Run {
    Run {
        status: Status::Ok,
        fault: String::new(),
        calls: Vec::new(),
        writes: WriteMap::default(),
        covered: HashSet::new(),
        rax: 0,
        xmm0: 0,
    }
}

#[test]
fn differences_name_the_first_divergence() {
    let own = Signature::parse("int __cdecl f(int)").expect("parse");
    let orig = Run {
        rax: 7,
        ..blank_run()
    };
    let recomp = Run {
        rax: 8,
        ..blank_run()
    };
    assert_eq!(
        differences(&orig, &recomp, Some(&own)),
        vec!["returns 0x8, the game returns 0x7".to_string()]
    );

    let hanging = Run {
        status: Status::Hang,
        ..blank_run()
    };
    assert_eq!(differences(&orig, &hanging, Some(&own)).len(), 1);

    let written = Run {
        writes: WriteMap::from_iter([(0x100u64, 9u8)]),
        ..blank_run()
    };
    let lines = differences(&orig, &written, Some(&own));
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("1 bytes of memory")),
        "{lines:?}"
    );
}

#[test]
fn parallel_wave_verdict_matches_serial_and_finds_lowest_diff_seed() {
    // 600 runs exercises multiple parallel waves (> 32 prefix + >= 128 remaining).
    // Game: `cmp ecx, 0x2a; jne ok; mov eax, 1; ret; ok: xor eax, eax; ret`
    // Ours: `xor eax, eax; ret` (differs only when ecx == 42).
    let orig_code = [
        0x83, 0xf9, 0x2a, // cmp ecx, 0x2a
        0x75, 0x06, // jne +6
        0xb8, 0x01, 0x00, 0x00, 0x00, // mov eax, 1
        0xc3, // ret
        0x31, 0xc0, // xor eax, eax
        0xc3, // ret
    ];
    let recomp_code = [0x31, 0xc0, 0xc3];
    let orig = image_with(&orig_code);
    let coff = object_with(&recomp_code);
    let symbols = HashMap::new();
    let undecorated = undecorated();
    let options = Options {
        runs: 600,
        min_runs: 600,
        min_coverage: 1.0,
        seconds: 60.0,
        strict_float: false,
    };
    let report1 = check(
        &coff,
        &orig,
        &Target {
            address: ADDRESS,
            size: orig_code.len(),
            decorated: "",
            symbols: &symbols,
            undecorated: &undecorated,
            export: Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check 1");
    let report2 = check(
        &coff,
        &orig,
        &Target {
            address: ADDRESS,
            size: orig_code.len(),
            decorated: "",
            symbols: &symbols,
            undecorated: &undecorated,
            export: Path::new(""),
            cache: None,
            options: &options,
            progress: None,
        },
    )
    .expect("check 2");
    assert_eq!(report1.verdict, "differs");
    assert_eq!(report1.seed, report2.seed);
    assert_eq!(report1.runs, report2.runs);
    assert_eq!(report1.detail, report2.detail);
    assert_eq!(report1.divergence, report2.divergence);
    let div = report1.divergence.as_ref().expect("divergence report");
    assert!(
        div.inputs.iter().any(|line| line.contains("0x2a (42)")),
        "expected failing rcx=42 in inputs: {:?}",
        div.inputs
    );
    assert!(
        div.first_difference.contains("return value"),
        "{:?}",
        div.first_difference
    );
}

#[test]
fn divergence_captures_pointer_reads_writes_and_calls() {
    // Signature: `public: void __cdecl Foo::f(int)` -> rcx = this (ptr), edx = int.
    let mut undec = HashMap::new();
    undec.insert(
        NAME.to_string(),
        "public: void __cdecl Foo::f(int)".to_string(),
    );
    // Game:
    //   mov eax, [rcx+0x10]          ; 8b 41 10  (read 4B at this+0x10)
    //   mov dword ptr [rcx+0x18], 0x3f800000 ; c7 41 18 00 00 80 3f  (write 1.0f at this+0x18)
    //   call +0x200                  ; e8 fb 01 00 00  (call #1 to ADDRESS+0x20f)
    //   call +0x300                  ; e8 f6 02 00 00  (call #2 to ADDRESS+0x314)
    //   ret                          ; c3
    let orig_code: Vec<u8> = vec![
        0x8b, 0x41, 0x10, // mov eax, [rcx+0x10]
        0xc7, 0x41, 0x18, 0x00, 0x00, 0x80, 0x3f, // mov dword ptr [rcx+0x18], 0x3f800000
        0xe8, 0xfb, 0x01, 0x00, 0x00, // call rel32 -> ADDRESS + 15 + 0x1fb = ADDRESS + 0x210
        0xe8, 0xf6, 0x02, 0x00, 0x00, // call rel32 -> ADDRESS + 20 + 0x2f6 = ADDRESS + 0x316
        0xc3, // ret
    ];
    // Ours: omits the write to [rcx+0x18] and makes no calls -> just `ret`.
    let recomp_code = [0xc3];
    let orig = image_with(&orig_code);
    let coff = object_with(&recomp_code);
    let symbols = HashMap::from([
        ("HelperA".to_string(), ADDRESS + 0x20a),
        ("HelperB".to_string(), ADDRESS + 0x30a),
    ]);
    let options = Options {
        runs: 32,
        min_runs: 32,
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
    assert_eq!(report.verdict, "differs");
    let div = report.divergence.as_ref().expect("divergence");
    assert!(
        div.inputs.iter().any(|l| l.starts_with("rcx (this) =")),
        "{:?}",
        div.inputs
    );
    assert!(
        div.memory_reads
            .iter()
            .any(|l| l.contains("this+0x10 (4B)")),
        "{:?}",
        div.memory_reads
    );
    assert!(
        div.write_diffs
            .iter()
            .any(|l| l.contains("this+0x18 (4B, before any call)") && l.contains("1f")),
        "{:?}",
        div.write_diffs
    );
    assert!(
        div.orig_calls.iter().any(|l| l.contains("HelperA")),
        "{:?}",
        div.orig_calls
    );
    // The write at this+0x18 happened before call #1, so it is the earliest divergence.
    assert!(
        div.first_difference.contains("this+0x18"),
        "{:?}",
        div.first_difference
    );
    let formatted = format_divergence(div);
    assert!(
        formatted.contains("First difference:")
            && formatted.contains("Failing run inputs:")
            && formatted.contains("Game calls up to divergence:"),
        "{formatted}"
    );
}

#[test]
fn divergence_lists_game_calls_up_to_second_call_mismatch() {
    let mut undec = HashMap::new();
    undec.insert(
        NAME.to_string(),
        "public: void __cdecl Foo::g(int)".to_string(),
    );
    // Game calls HelperA (ADDRESS + 0x205) then HelperB (ADDRESS + 0x30a).
    let orig_code: Vec<u8> = vec![
        0xe8, 0x00, 0x02, 0x00, 0x00, // call +0x200 -> ADDRESS + 0x205
        0xe8, 0x00, 0x03, 0x00, 0x00, // call +0x300 -> ADDRESS + 0x30a
        0xc3,
    ];
    // Ours calls HelperA (ADDRESS + 0x205) then stops (missing call #2).
    // Note: recomp_code executes at SCRATCH, so use absolute indirect call via mov rax, imm64; call rax.
    let target_a = (ADDRESS + 0x205).to_le_bytes();
    let mut recomp_code: Vec<u8> = vec![0x48, 0xb8]; // mov rax, target_a
    recomp_code.extend_from_slice(&target_a);
    recomp_code.extend_from_slice(&[0xff, 0xd0, 0xc3]); // call rax; ret
    let orig = image_with(&orig_code);
    let coff = object_with(&recomp_code);
    let symbols = HashMap::from([
        ("HelperA".to_string(), ADDRESS + 0x205),
        ("HelperB".to_string(), ADDRESS + 0x30a),
    ]);
    let options = Options {
        runs: 16,
        min_runs: 16,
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
    assert_eq!(report.verdict, "differs");
    let div = report.divergence.as_ref().expect("divergence");
    assert_eq!(div.orig_calls.len(), 2, "{:?}", div.orig_calls);
    assert!(
        div.orig_calls[0].contains("HelperA"),
        "{:?}",
        div.orig_calls
    );
    assert!(
        div.orig_calls[1].contains("HelperB") && div.orig_calls[1].contains("DIVERGENCE"),
        "{:?}",
        div.orig_calls
    );
    assert_eq!(div.recomp_calls.len(), 1, "{:?}", div.recomp_calls);
    assert!(
        div.first_difference.contains("call #2") && div.first_difference.contains("HelperB"),
        "{:?}",
        div.first_difference
    );
}

#[test]
fn diagnose_single_seed_replays_agreeing_and_differing_seeds() {
    let mut undec = HashMap::new();
    undec.insert(NAME.to_string(), "int __cdecl f(int)".to_string());
    // Game: `mov eax, ecx; add eax, 1; ret`
    let orig_code: Vec<u8> = vec![0x89, 0xc8, 0x83, 0xc0, 0x01, 0xc3];
    // Same behavior: `lea eax, [rcx + 1]; ret`
    let same_code: Vec<u8> = vec![0x8d, 0x41, 0x01, 0xc3];
    // Differing behavior: `lea eax, [rcx + 2]; ret`
    let diff_code: Vec<u8> = vec![0x8d, 0x41, 0x02, 0xc3];

    let orig = image_with(&orig_code);
    let symbols = HashMap::new();
    let options = Options {
        runs: 1,
        min_runs: 1,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };
    let target = Target {
        address: ADDRESS,
        size: orig_code.len(),
        decorated: "",
        symbols: &symbols,
        undecorated: &undec,
        export: Path::new(""),
        cache: None,
        options: &options,
        progress: None,
    };

    let (agreed, _) =
        diagnose_single_seed(&object_with(&same_code), &orig, &target, 7).expect("diagnose same");
    assert!(agreed);

    let (agreed, div) =
        diagnose_single_seed(&object_with(&diff_code), &orig, &target, 7).expect("diagnose diff");
    assert!(!agreed);
    assert!(!div.inputs.is_empty());
    assert!(
        div.first_difference.contains("return value"),
        "{:?}",
        div.first_difference
    );
}

#[test]
fn fastvm_checkpoints_localize_write_call_divergence_and_trace_false_is_clean() {
    use crate::systems::verify::emulation_check::format_divergence_with_options;

    let mut undec = HashMap::new();
    undec.insert(
        NAME.to_string(),
        "public: void __cdecl Foo::two_calls(int)".to_string(),
    );
    // Game:
    //   mov dword ptr [rcx+0x10], 1   ; c7 41 10 01 00 00 00
    //   call +0x200                   ; call #1 -> ADDRESS + 0x20c
    //   mov dword ptr [rcx+0x14], 2   ; c7 41 14 02 00 00 00
    //   call +0x300                   ; call #2 -> ADDRESS + 0x318
    //   ret                           ; c3
    let orig_code: Vec<u8> = vec![
        0xc7, 0x41, 0x10, 0x01, 0x00, 0x00, 0x00, // [rcx+0x10] = 1
        0xe8, 0x00, 0x02, 0x00, 0x00, // call HelperA (ADDRESS + 0x20c)
        0xc7, 0x41, 0x14, 0x02, 0x00, 0x00, 0x00, // [rcx+0x14] = 2
        0xe8, 0x00, 0x03, 0x00, 0x00, // call HelperB (ADDRESS + 0x318)
        0xc3,
    ];
    // Ours: matches [rcx+0x10] = 1 and Call #1 (HelperA), then writes 9 (wrong!) before Call #2.
    let target_a = (ADDRESS + 0x20c).to_le_bytes();
    let target_b = (ADDRESS + 0x318).to_le_bytes();
    let mut recomp_code: Vec<u8> = vec![
        0xc7, 0x41, 0x10, 0x01, 0x00, 0x00, 0x00, // [rcx+0x10] = 1 (matches)
        0x48, 0xb8, // mov rax, HelperA
    ];
    recomp_code.extend_from_slice(&target_a);
    recomp_code.extend_from_slice(&[
        0xff, 0xd0, // call rax (Call #1 matches!)
        0xc7, 0x41, 0x14, 0x09, 0x00, 0x00, 0x00, // [rcx+0x14] = 9 (diverges!)
        0x48, 0xb8, // mov rax, HelperB
    ]);
    recomp_code.extend_from_slice(&target_b);
    recomp_code.extend_from_slice(&[0xff, 0xd0, 0xc3]);

    let orig = image_with(&orig_code);
    let coff = object_with(&recomp_code);
    let symbols = HashMap::from([
        ("HelperA".to_string(), ADDRESS + 0x20c),
        ("HelperB".to_string(), ADDRESS + 0x318),
    ]);
    let options = Options {
        runs: 16,
        min_runs: 16,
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
    assert_eq!(report.verdict, "differs");
    let div = report.divergence.as_ref().expect("divergence");
    assert!(
        div.region_checkpoints
            .iter()
            .any(|l| l.contains("Last matching checkpoint #0")),
        "{:?}",
        div.region_checkpoints
    );
    assert!(
        div.region_checkpoints
            .iter()
            .any(|l| l.contains("Checkpoint #1")
                && l.contains("diverged after 1 matching checkpoints")),
        "{:?}",
        div.region_checkpoints
    );
    let with_cp = format_divergence_with_options(div, true);
    let without_cp = format_divergence_with_options(div, false);
    assert!(with_cp.contains("Region checkpoints:"), "{with_cp}");
    assert!(!without_cp.contains("Region checkpoints:"), "{without_cp}");
}

#[test]
fn fastvm_checkpoints_localize_hang_back_edge_and_induction_reg() {
    use crate::systems::verify::emulation_check::DivergenceKind;

    let mut undec = HashMap::new();
    undec.insert(NAME.to_string(), "int __cdecl f(int)".to_string());
    // Game terminates cleanly: `xor eax, eax; ret`.
    let orig_code: Vec<u8> = vec![0x31, 0xc0, 0xc3];
    // Ours spins forever on a backward loop edge with induction register `eax`:
    //   xor eax, eax       ; 31 c0
    // loop:
    //   inc eax            ; ff c0
    //   cmp eax, 0         ; 83 f8 00
    //   jne loop (-7)      ; 75 f9
    //   ret                ; c3
    let recomp_code: Vec<u8> = vec![0x31, 0xc0, 0xff, 0xc0, 0x83, 0xf8, 0x00, 0x75, 0xf9, 0xc3];
    let orig = image_with(&orig_code);
    let coff = object_with(&recomp_code);
    let symbols = HashMap::new();
    let options = Options {
        runs: 1,
        min_runs: 1,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };
    let (agreed, div) = diagnose_single_seed(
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
        1,
    )
    .expect("diagnose hang");
    assert!(!agreed);
    assert_eq!(div.kind, DivergenceKind::Hang);
    assert!(
        div.region_checkpoints.iter().any(|l| {
            l.contains("Hang localized in our loop")
                && l.contains("iterations")
                && l.contains("induction/exit reg rax=")
        }),
        "{:?}",
        div.region_checkpoints
    );
}

#[test]
fn format_divergence_caps_long_lists_while_retaining_diverging_tail() {
    use crate::systems::verify::emulation_check::{Divergence, DivergenceKind};

    let div = Divergence {
        kind: DivergenceKind::Call,
        first_difference: "call #30 mismatch".to_string(),
        inputs: vec!["rcx = 0x1".to_string()],
        memory_reads: (1..=30).map(|i| format!("read #{i}")).collect(),
        orig_calls: (1..=30).map(|i| format!("#{i} call_orig")).collect(),
        recomp_calls: (1..=30).map(|i| format!("#{i} call_ours")).collect(),
        write_diffs: (1..=20).map(|i| format!("write #{i}")).collect(),
        orig_slice: (1..=35).map(|i| format!("orig_insn #{i}")).collect(),
        recomp_slice: (1..=35).map(|i| format!("ours_insn #{i}")).collect(),
        region_checkpoints: (1..=20).map(|i| format!("cp #{i}")).collect(),
    };
    let text = format_divergence(&div);
    assert!(text.contains("14 more reads omitted"), "{text}");
    assert!(text.contains("14 earlier calls omitted"), "{text}");
    assert!(
        text.contains("#30 call_orig"),
        "must keep diverging tail call"
    );
    assert!(!text.contains("#1 call_orig"), "must elide early calls");
    assert!(text.contains("8 more write diffs omitted"), "{text}");
    assert!(
        text.contains("15 earlier slice instructions omitted"),
        "{text}"
    );
    assert!(text.contains("orig_insn #35"), "must keep tail slice");
    assert!(text.contains("8 more checkpoints omitted"), "{text}");
}
