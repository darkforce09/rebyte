#[test]
#[ignore = "requires pinned MSVC 19.43"]
fn live_msvc_z7_extracts_indirect_calls_virtuals_tail_calls_and_catches_arg_bugs() {
    use std::collections::HashMap;
    use std::sync::Arc;

    use rebyte::engines::binary::call_sites::{CallSites, extract_call_sites};
    use rebyte::engines::binary::object_file::{self, ObjectFile};
    use rebyte::engines::binary::orig_image::OrigImage;
    use rebyte::engines::binary::recomp_link::{NoVftables, link};
    use rebyte::engines::binary::signature::{Signature, Slot, SlotKind};
    use rebyte::engines::msvc;
    use rebyte::systems::verify::emulation_check;
    use rebyte_core::project::DEFAULT_X64_IMAGE_BASE as IMAGE_BASE;
    use rebyte_core::workspace as paths;

    let dir = paths::trials().expect("trials dir").join("test-m6");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test-m6 dir");

    let cpp_base = r#"
struct Small4 { int v; };
struct Small4Ctor { int v; Small4Ctor(int x) : v(x) {} };
struct Big12 { float x, y, z; };

struct Base {
virtual int Virt(float a, int b, bool c, void* d, double e) = 0;
virtual Small4 RetSmall(int x) = 0;
};

typedef void (*ZeroFn)();
typedef int (*SixFn)(void* p, float f, int i, bool b, double d, int s);
typedef int (*TailFn)(void* p, int k, float w);
typedef Small4 (*FreeRetSmallFn)(int x);
typedef int (*UdtParamFn)(Small4 a, Small4Ctor b, Big12 c);

int FUN_140001000(ZeroFn fn, int x) {
int r = x + 1;
fn();
return r;
}

int FUN_140001100(SixFn fn, void* p, float f, int i, bool b, double d, int s) {
return fn(p, f, i, b, d, s);
}

int FUN_140001200(Base* obj, float a, int b, bool c, void* d, double e) {
return obj->Virt(a, b, c, d, e);
}

int FUN_140001300(TailFn fn, void* p, int k, float w) {
return fn(p, k, w);
}

int FUN_140001400(Base* obj, FreeRetSmallFn ffn, UdtParamFn ufn, int x) {
Small4 a = obj->RetSmall(x);
Small4 b = ffn(x);
Small4Ctor c(x);
Big12 big = { 1.0f, 2.0f, 3.0f };
return a.v + b.v + ufn(a, c, big);
}
"#;

    let cpp_buggy = r#"
struct Base {
virtual int Virt(float a, int b, bool c, void* d, double e) = 0;
};

typedef void (*ZeroFn)();
typedef int (*SixFn)(void* p, float f, int i, bool b, double d, int s);
typedef int (*TailFn)(void* p, int k, float w);

// Dead rcx differs (we compute x+1 in a different order), 0-arg indirect call should STILL agree!
int FUN_140001000(ZeroFn fn, int x) {
fn();
return x + 1;
}

// Wrong stack arg 6 (s + 1 instead of s) — only M6 can catch this!
int FUN_140001100(SixFn fn, void* p, float f, int i, bool b, double d, int s) {
return fn(p, f, i, b, d, s + 1);
}

// Wrong bool arg 3 (!c instead of c) in virtual call!
int FUN_140001200(Base* obj, float a, int b, bool c, void* d, double e) {
return obj->Virt(a, b, !c, d, e);
}

// Wrong arg 2 (k + 1 instead of k) in indirect tail call!
int FUN_140001300(TailFn fn, void* p, int k, float w) {
return fn(p, k + 1, w);
}
"#;

    let src_base = dir.join("base.cpp");
    let src_bug = dir.join("buggy.cpp");
    std::fs::write(&src_base, cpp_base).expect("write base.cpp");
    std::fs::write(&src_bug, cpp_buggy).expect("write buggy.cpp");

    let (obj_base, log_base) =
        msvc::compile_unit(&src_base, &[], msvc::toolset::FLAGS, Some("m6_test_base"))
            .expect("compile base");
    let obj_base = obj_base.unwrap_or_else(|| panic!("base compile failed:\n{log_base}"));
    let (obj_bug, log_bug) =
        msvc::compile_unit(&src_bug, &[], msvc::toolset::FLAGS, Some("m6_test_bug"))
            .expect("compile buggy");
    let obj_bug = obj_bug.unwrap_or_else(|| panic!("buggy compile failed:\n{log_bug}"));

    let coff_base = ObjectFile::load(&obj_base).expect("load base coff");
    let coff_bug = ObjectFile::load(&obj_bug).expect("load buggy coff");

    // Build a minimal PE image holding each base function's code at its game address.
    let mut pe = vec![0u8; 0x2000];
    pe[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    pe[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
    pe[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    let at = 0x80 + 24 + 0xf0;
    pe[at + 8..at + 12].copy_from_slice(&0x1000u32.to_le_bytes());
    pe[at + 12..at + 16].copy_from_slice(&0x1000u32.to_le_bytes());
    pe[at + 16..at + 20].copy_from_slice(&0x1000u32.to_le_bytes());
    pe[at + 20..at + 24].copy_from_slice(&0x400u32.to_le_bytes());
    pe[at + 36..at + 40].copy_from_slice(&0x6000_0020u32.to_le_bytes());

    let mut sizes = HashMap::new();
    for addr in [
        0x140001000u64,
        0x140001100,
        0x140001200,
        0x140001300,
        0x140001400,
    ] {
        let (sym, sec) = coff_base
            .function(addr, "")
            .unwrap_or_else(|| panic!("missing {addr:#x} in base coff"));
        let bytes = coff_base.code_of(sym, sec);
        let off = (addr - (IMAGE_BASE + 0x1000)) as usize;
        pe[0x400 + off..0x400 + off + bytes.len()].copy_from_slice(&bytes);
        sizes.insert(addr, bytes.len());
    }
    let game = Arc::new(OrigImage::from_bytes(pe).expect("pe image"));

    // Undecorate symbols from both objects.
    let mut all_names: Vec<String> = coff_base
        .symbols
        .iter()
        .chain(coff_bug.symbols.iter())
        .flatten()
        .filter(|s| object_file::address_of_name(&s.name).is_some())
        .map(|s| s.name.clone())
        .collect();
    all_names.sort();
    all_names.dedup();
    let undec = msvc::demangle(&all_names).expect("demangle");
    let syms = HashMap::new();

    // 1. Verify CodeView extraction on every function of base.obj.
    let extract_for = |coff: &ObjectFile, addr: u64| -> CallSites {
        let found = coff.function(addr, "").expect("fn");
        let linked = link(coff, &game, found, &syms, &[], &NoVftables, &undec).expect("link");
        extract_call_sites(coff, &linked.section_bases)
    };

    let cs0 = extract_for(&coff_base, 0x140001000);
    assert_eq!(
        cs0.by_return_addr.len() + cs0.by_tail_addr.len(),
        1,
        "{cs0:?}"
    );
    assert_eq!(cs0.max_arity, 0, "{cs0:?}");

    let cs6 = extract_for(&coff_base, 0x140001100);
    assert_eq!(cs6.max_arity, 6, "{cs6:?}");
    let sig6 = cs6
        .by_return_addr
        .values()
        .chain(cs6.by_tail_addr.values())
        .next()
        .expect("6-arg sig");
    assert_eq!(
        sig6.slots,
        vec![
            Slot {
                kind: SlotKind::Int,
                bits: 64
            },
            Slot {
                kind: SlotKind::Float,
                bits: 32
            },
            Slot {
                kind: SlotKind::Int,
                bits: 32
            },
            Slot {
                kind: SlotKind::Int,
                bits: 8
            },
            Slot {
                kind: SlotKind::Float,
                bits: 64
            },
            Slot {
                kind: SlotKind::Int,
                bits: 32
            },
        ]
    );

    let csv = extract_for(&coff_base, 0x140001200);
    assert_eq!(csv.max_arity, 6, "{csv:?}");
    let sigv = csv
        .by_return_addr
        .values()
        .chain(csv.by_tail_addr.values())
        .next()
        .expect("virtual sig");
    assert_eq!(
        sigv.slots,
        vec![
            Slot {
                kind: SlotKind::Int,
                bits: 64
            }, // this
            Slot {
                kind: SlotKind::Float,
                bits: 32
            }, // float
            Slot {
                kind: SlotKind::Int,
                bits: 32
            }, // int
            Slot {
                kind: SlotKind::Int,
                bits: 8
            }, // bool
            Slot {
                kind: SlotKind::Int,
                bits: 64
            }, // void*
            Slot {
                kind: SlotKind::Float,
                bits: 64
            }, // double
        ]
    );

    let cst = extract_for(&coff_base, 0x140001300);
    assert_eq!(
        cst.by_tail_addr.len(),
        1,
        "expected indirect tail jmp: {cst:?}"
    );
    let sigt = cst.by_tail_addr.values().next().expect("tail sig");
    assert_eq!(
        sigt.slots,
        vec![
            Slot {
                kind: SlotKind::Int,
                bits: 64
            },
            Slot {
                kind: SlotKind::Int,
                bits: 32
            },
            Slot {
                kind: SlotKind::Float,
                bits: 32
            },
        ]
    );

    // Verify UDT calls (member ret Small4 -> hidden ret*, free ret Small4 -> eax, UDT params).
    let csu = extract_for(&coff_base, 0x140001400);
    let mut udt_sigs: Vec<&Signature> = csu
        .by_return_addr
        .values()
        .chain(csu.by_tail_addr.values())
        .collect();
    udt_sigs.sort_by_key(|s| (s.slots.len(), s.result.bits));
    assert_eq!(udt_sigs.len(), 3, "expected 3 UDT indirect calls: {csu:?}");
    // Free fn returning 4B POD Small4: no hidden return pointer.
    assert_eq!(
        udt_sigs[0].result,
        Slot {
            kind: SlotKind::Int,
            bits: 32
        }
    );
    assert_eq!(
        udt_sigs[0].slots,
        vec![Slot {
            kind: SlotKind::Int,
            bits: 32
        }]
    );
    // Member fn returning 4B POD Small4: `this` + hidden ret* + int.
    assert!(
        udt_sigs.iter().any(|s| {
            s.result
                == Slot {
                    kind: SlotKind::Int,
                    bits: 64,
                }
                && s.slots
                    == vec![
                        Slot {
                            kind: SlotKind::Int,
                            bits: 64,
                        },
                        Slot {
                            kind: SlotKind::Int,
                            bits: 64,
                        },
                        Slot {
                            kind: SlotKind::Int,
                            bits: 32,
                        },
                    ]
        }),
        "expected member fn hidden-ret signature in {udt_sigs:?}"
    );
    // UdtParamFn(Small4, Small4Ctor, Big12): 3 slots with Small4 as 32-bit int.
    assert!(
        udt_sigs.iter().any(|s| {
            s.result
                == Slot {
                    kind: SlotKind::Int,
                    bits: 32,
                }
                && s.slots.len() == 3
                && s.slots[0]
                    == Slot {
                        kind: SlotKind::Int,
                        bits: 32,
                    }
                && s.slots[2]
                    == Slot {
                        kind: SlotKind::Int,
                        bits: 64,
                    }
        }),
        "expected UdtParamFn signature in {udt_sigs:?}"
    );

    // 2. End-to-end emulation_check::check against buggy.obj!
    let options = emulation_check::Options {
        runs: 300,
        min_runs: 200,
        min_coverage: 1.0,
        seconds: 30.0,
        strict_float: false,
    };
    let run_verdict = |coff: &ObjectFile, addr: u64| {
        emulation_check::check(
            coff,
            &game,
            &emulation_check::Target {
                address: addr,
                size: sizes[&addr],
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
    };

    // Self-check on base.obj: all 4 agree!
    for addr in [0x140001000u64, 0x140001100, 0x140001200, 0x140001300] {
        let rep = run_verdict(&coff_base, addr);
        assert_eq!(rep.verdict, "equivalent", "{addr:#x}: {rep:?}");
    }

    // 0-arg indirect call in buggy.obj still agrees (site_known skips dead rcx)!
    let rep0 = run_verdict(&coff_bug, 0x140001000);
    assert_eq!(rep0.verdict, "equivalent", "0-arg indirect: {rep0:?}");

    // 6-arg indirect call with wrong stack arg 6 -> differs!
    let rep6 = run_verdict(&coff_bug, 0x140001100);
    assert_eq!(rep6.verdict, "differs", "6-arg indirect: {rep6:?}");
    let div6 = rep6.divergence.as_ref().expect("div6");
    assert!(
        div6.first_difference.contains("arg 6") && div6.first_difference.contains("stack+0x30"),
        "{div6:?}"
    );

    // Virtual call with inverted bool arg 4 (r9, after this/float/int) -> differs!
    let repv = run_verdict(&coff_bug, 0x140001200);
    assert_eq!(repv.verdict, "differs", "virtual call: {repv:?}");
    let divv = repv.divergence.as_ref().expect("divv");
    assert!(
        divv.first_difference.contains("arg 4") && divv.first_difference.contains("r9"),
        "{divv:?}"
    );

    // Indirect tail call with wrong arg 2 (rdx) -> differs!
    let rept = run_verdict(&coff_bug, 0x140001300);
    assert_eq!(rept.verdict, "differs", "tail call: {rept:?}");
    let divt = rept.divergence.as_ref().expect("divt");
    assert!(
        divt.first_difference.contains("arg 2") && divt.first_difference.contains("rdx"),
        "{divt:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
