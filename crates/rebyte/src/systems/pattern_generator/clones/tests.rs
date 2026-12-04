//! Unit tests for clone skeleton normalization, symbol substitution, and constant-varying rewrites.

use std::collections::HashMap;

use super::super::tests::image_with_sections;
use super::index::{CloneExemplar, CloneIndex, compute_open_cluster_sizes};
use super::instantiate::{
    instantiate_clone, instantiate_t2_clone, instantiate_t3_clone, instantiate_t23_clone,
};
use super::rewrite::replace_words_simultaneously;
use super::skeleton::compute_skeleton;
use rebyte_core::project::DEFAULT_X64_IMAGE_BASE as IMAGE_BASE;
use rebyte_core::units as recipe;

#[test]
fn clone_skeleton_matches_identical_cfgs_rejects_different_rdata_floats_and_swaps_safely() {
    let base = IMAGE_BASE + 0x1000;
    // Two structurally identical 20-byte functions at base and base+0x40:
    // lea rax, [vft_i]; mov [rcx], rax; mov eax, [rdx+8]; mov [rcx+8], eax; mov rax, rcx; ret
    let mut text = vec![0x90u8; 0x100];
    // fn1 @ +0x00 -> vft at 0x140002000 (rip after insn = 0x140001007, disp = 0xff9)
    let fn1: [u8; 20] = [
        0x48, 0x8d, 0x05, 0xf9, 0x0f, 0x00, 0x00, 0x48, 0x89, 0x01, 0x8b, 0x42, 0x08, 0x89, 0x41,
        0x08, 0x48, 0x89, 0xc8, 0xc3,
    ];
    // fn2 @ +0x40 -> vft at 0x140002020 (rip after insn = 0x140001047, disp = 0xfd9)
    let fn2: [u8; 20] = [
        0x48, 0x8d, 0x05, 0xd9, 0x0f, 0x00, 0x00, 0x48, 0x89, 0x01, 0x8b, 0x42, 0x08, 0x89, 0x41,
        0x08, 0x48, 0x89, 0xc8, 0xc3,
    ];
    // fn3 @ +0x80 -> movss xmm0, [0x140002040] (1.5f); addss xmm0, xmm1; mulss xmm0, xmm1; ret (17B)
    let fn3: [u8; 17] = [
        0xf3, 0x0f, 0x10, 0x05, 0xb8, 0x0f, 0x00, 0x00, // @0x1080, next=0x1088 -> 0x2040
        0xf3, 0x0f, 0x58, 0xc1, // addss xmm0, xmm1
        0xf3, 0x0f, 0x59, 0xc1, // mulss xmm0, xmm1
        0xc3,
    ];
    // fn4 @ +0xa0 -> movss xmm0, [0x140002044] (2.0f); addss xmm0, xmm1; mulss xmm0, xmm1; ret
    let fn4: [u8; 17] = [
        0xf3, 0x0f, 0x10, 0x05, 0x9c, 0x0f, 0x00, 0x00, // @0x10a0, next=0x10a8 -> 0x2044
        0xf3, 0x0f, 0x58, 0xc1, 0xf3, 0x0f, 0x59, 0xc1, 0xc3,
    ];
    text[..fn1.len()].copy_from_slice(&fn1);
    text[0x40..0x40 + fn2.len()].copy_from_slice(&fn2);
    text[0x80..0x80 + fn3.len()].copy_from_slice(&fn3);
    text[0xa0..0xa0 + fn4.len()].copy_from_slice(&fn4);

    let mut rdata = vec![0u8; 0x80];
    rdata[0x40..0x44].copy_from_slice(&1.5f32.to_bits().to_le_bytes());
    rdata[0x44..0x48].copy_from_slice(&2.0f32.to_bits().to_le_bytes());
    let img = image_with_sections(&text, &rdata);

    let sk1 = compute_skeleton(&img, base, fn1.len()).expect("sk1");
    let sk2 = compute_skeleton(&img, base + 0x40, fn2.len()).expect("sk2");
    assert_eq!(sk1.key_hash, sk2.key_hash);
    assert_eq!(sk1.dat_slots, vec![IMAGE_BASE + 0x2000]);
    assert_eq!(sk2.dat_slots, vec![IMAGE_BASE + 0x2020]);

    // Different .rdata scalar float constants (1.5f vs 2.0f) MUST NOT match!
    let sk3 = compute_skeleton(&img, base + 0x80, fn3.len()).expect("sk3");
    let sk4 = compute_skeleton(&img, base + 0xa0, fn4.len()).expect("sk4");
    assert_ne!(sk3.key_hash, sk4.key_hash);

    // Simultaneous whole-word swap (`A <-> B`) must not collide.
    let mut reps = HashMap::new();
    reps.insert("DAT_140002000".to_string(), "DAT_140002020".to_string());
    reps.insert("DAT_140002020".to_string(), "DAT_140002000".to_string());
    assert_eq!(
        replace_words_simultaneously("a = DAT_140002000; b = DAT_140002020;", &reps),
        "a = DAT_140002020; b = DAT_140002000;"
    );

    // Instantiating a member exemplar `NMRA_10::FUN_140001000` onto `NMRA_110` rewrites class,
    // function address, and vftable global while extracting leading `extern` for `render_block`.
    let exemplar = CloneExemplar {
        address: base,
        area: "network".to_string(),
        unit_name: "NMRA_10".to_string(),
        class_ident: Some("NMRA_10".to_string()),
        cpp_code: "extern void* DAT_140002000;\nvoid* NMRA_10::FUN_140001000(void* src) {\n  *(void**)this = &DAT_140002000;\n  return this;\n}".to_string(),
        skeleton: sk1,
    };
    let target_unit = recipe::UnitFile {
        area: "network".to_string(),
        stem: "NMRA_110".to_string(),
        name: "NMRA_110".to_string(),
        rows: Vec::new(),
    };
    let generated =
        instantiate_clone(&target_unit, base + 0x40, &sk2, &exemplar).expect("clone instantiation");
    assert_eq!(generated.pattern, "clone-t1");
    assert_eq!(generated.decls.len(), 1);
    assert_eq!(generated.decls[0].symbol, "DAT_140002020");
    assert!(
        generated.body.contains("NMRA_110::FUN_140001040"),
        "{}",
        generated.body
    );
    assert!(
        generated.body.contains("&DAT_140002020"),
        "{}",
        generated.body
    );

    // Local helper structs and `static` helper functions defined inside the exemplar are
    // suffixed with `_c<target_hex>` so same-TU clones never collide with C2011/C2084.
    let helper_ex = CloneExemplar {
        address: base,
        area: "network".to_string(),
        unit_name: "NMRA_10".to_string(),
        class_ident: Some("NMRA_10".to_string()),
        cpp_code: "struct LocalOut { int x; };\nstatic void HelperFn(LocalOut* o) { o->x = 1; }\nvoid* NMRA_10::FUN_140001000(void* src) {\n  LocalOut o;\n  HelperFn(&o);\n  *(void**)this = &DAT_140002000;\n  return this;\n}".to_string(),
        skeleton: exemplar.skeleton.clone(),
    };
    let helper_gen =
        instantiate_clone(&target_unit, base + 0x40, &sk2, &helper_ex).expect("helper clone");
    assert!(
        helper_gen.body.contains("struct LocalOut_c140001040"),
        "{}",
        helper_gen.body
    );
    assert!(
        helper_gen
            .body
            .contains("static void HelperFn_c140001040(LocalOut_c140001040* o)"),
        "{}",
        helper_gen.body
    );
}

#[test]
fn clone_remaps_rip_relative_fun_pointers_and_t2_constants() {
    let base = IMAGE_BASE + 0x1000;
    let mut text = vec![0x90u8; 0x140];
    // Static initializer pair (like NetworkMessageFormat):
    // sub rsp, 0x28; lea rcx, [rip + DAT_i]; call FUN_ctor; lea rcx, [rip + FUN_dtor_i]; add rsp, 0x28; jmp FUN_atexit
    // fn1 @ 0x1000: DAT = 0x2000 (rip=0x100b -> disp=0xff5), ctor = 0x1100 (rip=0x1010 -> rel=0xf0),
    //               FUN_dtor = 0x1110 (rip=0x1017 -> disp=0xf9), atexit = 0x1120 (rip=0x1020 -> rel=0x100)
    let fn1: [u8; 32] = [
        0x48, 0x83, 0xec, 0x28, // sub rsp, 0x28
        0x48, 0x8d, 0x0d, 0xf5, 0x0f, 0x00, 0x00, // lea rcx, [0x140002000]
        0xe8, 0xf0, 0x00, 0x00, 0x00, // call 0x140001100
        0x48, 0x8d, 0x0d, 0xf9, 0x00, 0x00, 0x00, // lea rcx, [0x140001110]
        0x48, 0x83, 0xc4, 0x28, // add rsp, 0x28
        0xe9, 0x00, 0x01, 0x00, 0x00, // jmp 0x140001120
    ];
    // fn2 @ 0x1040: DAT = 0x2020 (rip=0x104b -> disp=0xfd5), ctor = 0x1100 (rip=0x1050 -> rel=0xb0),
    //               FUN_dtor = 0x1130 (rip=0x1057 -> disp=0xd9), atexit = 0x1120 (rip=0x1060 -> rel=0xc0)
    let fn2: [u8; 32] = [
        0x48, 0x83, 0xec, 0x28, 0x48, 0x8d, 0x0d, 0xd5, 0x0f, 0x00, 0x00, 0xe8, 0xb0, 0x00, 0x00,
        0x00, 0x48, 0x8d, 0x0d, 0xd9, 0x00, 0x00, 0x00, 0x48, 0x83, 0xc4, 0x28, 0xe9, 0xc0, 0x00,
        0x00, 0x00,
    ];
    // Constant-varying immediate + float pair:
    // fn3 @ 0x1080: mov edx, 0x48; movss xmm0, [0x2040] (1.5f); addss xmm0, xmm1; ret (22B)
    let fn3: [u8; 22] = [
        0xba, 0x48, 0x00, 0x00, 0x00, // mov edx, 0x48
        0xf3, 0x0f, 0x10, 0x05, 0xb3, 0x0f, 0x00, 0x00, // @0x1085, next=0x108d -> 0x2040
        0xf3, 0x0f, 0x58, 0xc1, // addss xmm0, xmm1
        0x89, 0x51, 0x08, // mov [rcx+8], edx
        0x90, 0xc3,
    ];
    // fn4 @ 0x10a0: mov edx, 0x90; movss xmm0, [0x2044] (2.5f); addss xmm0, xmm1; ret (22B)
    let fn4: [u8; 22] = [
        0xba, 0x90, 0x00, 0x00, 0x00, // mov edx, 0x90
        0xf3, 0x0f, 0x10, 0x05, 0x97, 0x0f, 0x00, 0x00, // @0x10a5, next=0x10ad -> 0x2044
        0xf3, 0x0f, 0x58, 0xc1, 0x89, 0x51, 0x08, 0x90, 0xc3,
    ];
    text[..fn1.len()].copy_from_slice(&fn1);
    text[0x40..0x40 + fn2.len()].copy_from_slice(&fn2);
    text[0x80..0x80 + fn3.len()].copy_from_slice(&fn3);
    text[0xa0..0xa0 + fn4.len()].copy_from_slice(&fn4);
    text[0x100] = 0xc3;
    text[0x110] = 0xc3;
    text[0x120] = 0xc3;
    text[0x130] = 0xc3;

    let mut rdata = vec![0u8; 0x80];
    rdata[0x40..0x44].copy_from_slice(&1.5f32.to_bits().to_le_bytes());
    rdata[0x44..0x48].copy_from_slice(&2.5f32.to_bits().to_le_bytes());
    let img = image_with_sections(&text, &rdata);

    // 1. Exact clone remaps RIP-relative `FUN_140001110 -> FUN_140001130` loaded via `lea`!
    let sk1 = compute_skeleton(&img, base, fn1.len()).expect("sk1");
    let sk2 = compute_skeleton(&img, base + 0x40, fn2.len()).expect("sk2");
    assert_eq!(sk1.key_hash, sk2.key_hash);
    let ex1 = CloneExemplar {
        address: base,
        area: "network".to_string(),
        unit_name: "NetworkMessageFormat".to_string(),
        class_ident: Some("NetworkMessageFormat".to_string()),
        cpp_code: "void FUN_140001110();\nvoid FUN_140001100(void*);\nint FUN_140001120(void(*)());\nextern char DAT_140002000[];\nvoid NetworkMessageFormat::FUN_140001000() {\n  FUN_140001100(DAT_140002000);\n  FUN_140001120(FUN_140001110);\n}".to_string(),
        skeleton: sk1,
    };
    let unit = recipe::UnitFile {
        area: "network".to_string(),
        stem: "NetworkMessageFormat".to_string(),
        name: "NetworkMessageFormat".to_string(),
        rows: Vec::new(),
    };
    let gen1 = instantiate_clone(&unit, base + 0x40, &sk2, &ex1).expect("rip FUN clone");
    assert_eq!(gen1.pattern, "clone-t1");
    assert!(gen1.body.contains("FUN_140001130"), "{}", gen1.body);
    assert!(gen1.body.contains("DAT_140002020"), "{}", gen1.body);

    // 2. Constant-varying clone remaps distinctive integer immediate (`0x48 -> 0x90`) + `.rdata` float (`1.5f -> 2.5f`).
    let sk3 = compute_skeleton(&img, base + 0x80, fn3.len()).expect("sk3");
    let sk4 = compute_skeleton(&img, base + 0xa0, fn4.len()).expect("sk4");
    assert_ne!(sk3.key_hash, sk4.key_hash);
    assert_eq!(sk3.t2_key_hash, sk4.t2_key_hash);
    let ex3 = CloneExemplar {
        address: base + 0x80,
        area: "entity".to_string(),
        unit_name: "free_140001080".to_string(),
        class_ident: None,
        cpp_code: "// comment 0x48 1.5f stays untouched\nfloat FUN_140001080(int* p, float x) {\n  p[2] = 0x48;\n  return 1.5f + x;\n}".to_string(),
        skeleton: sk3,
    };
    let free_unit = recipe::UnitFile {
        area: "entity".to_string(),
        stem: "free_1400010a0".to_string(),
        name: "free_1400010a0".to_string(),
        rows: Vec::new(),
    };
    let gen4 =
        instantiate_t2_clone(&free_unit, base + 0xa0, &sk4, &ex3).expect("t2 clone instantiation");
    assert_eq!(gen4.pattern, "clone-t2");
    assert!(gen4.body.contains("p[2] = 0x90;"), "{}", gen4.body);
    assert!(gen4.body.contains("return 2.5f + x;"), "{}", gen4.body);
    assert!(gen4.body.contains("// comment 0x48 1.5f"), "{}", gen4.body);
}

#[test]
fn clone_index_single_insns_distinguishes_t1_exact_and_t2_varying_lookups() {
    let base = IMAGE_BASE + 0x1000;
    let mut text = vec![0x90u8; 0x100];
    // fn_a @ 0x1000: mov edx, 0x48; movss xmm0, [0x2040] (1.5f); addss xmm0, xmm1; mov [rcx+8], edx; nop; ret
    let fn_a: [u8; 22] = [
        0xba, 0x48, 0x00, 0x00, 0x00, 0xf3, 0x0f, 0x10, 0x05, 0x33, 0x10, 0x00, 0x00, 0xf3, 0x0f,
        0x58, 0xc1, 0x89, 0x51, 0x08, 0x90, 0xc3,
    ];
    // fn_exact @ 0x1020: identical imm (0x48) & float (1.5f at 0x2040) -> T1 match only
    let fn_exact: [u8; 22] = [
        0xba, 0x48, 0x00, 0x00, 0x00, 0xf3, 0x0f, 0x10, 0x05, 0x13, 0x10, 0x00, 0x00, 0xf3, 0x0f,
        0x58, 0xc1, 0x89, 0x51, 0x08, 0x90, 0xc3,
    ];
    // fn_diff_imm @ 0x1040: differing imm (0x90), same float (1.5f at 0x2040) -> T2 match only
    let fn_diff_imm: [u8; 22] = [
        0xba, 0x90, 0x00, 0x00, 0x00, 0xf3, 0x0f, 0x10, 0x05, 0xf3, 0x0f, 0x00, 0x00, 0xf3, 0x0f,
        0x58, 0xc1, 0x89, 0x51, 0x08, 0x90, 0xc3,
    ];
    // fn_diff_flt @ 0x1060: same imm (0x48), differing float (2.5f at 0x2044) -> T2 match only
    let fn_diff_flt: [u8; 22] = [
        0xba, 0x48, 0x00, 0x00, 0x00, 0xf3, 0x0f, 0x10, 0x05, 0xd7, 0x0f, 0x00, 0x00, 0xf3, 0x0f,
        0x58, 0xc1, 0x89, 0x51, 0x08, 0x90, 0xc3,
    ];
    text[..fn_a.len()].copy_from_slice(&fn_a);
    text[0x20..0x20 + fn_exact.len()].copy_from_slice(&fn_exact);
    text[0x40..0x40 + fn_diff_imm.len()].copy_from_slice(&fn_diff_imm);
    text[0x60..0x60 + fn_diff_flt.len()].copy_from_slice(&fn_diff_flt);

    let mut rdata = vec![0u8; 0x80];
    rdata[0x40..0x44].copy_from_slice(&1.5f32.to_bits().to_le_bytes());
    rdata[0x44..0x48].copy_from_slice(&2.5f32.to_bits().to_le_bytes());
    let img = image_with_sections(&text, &rdata);

    let sk_a = compute_skeleton(&img, base, fn_a.len()).expect("sk_a");
    let sk_exact = compute_skeleton(&img, base + 0x20, fn_exact.len()).expect("sk_exact");
    let sk_diff_imm = compute_skeleton(&img, base + 0x40, fn_diff_imm.len()).expect("sk_diff_imm");
    let sk_diff_flt = compute_skeleton(&img, base + 0x60, fn_diff_flt.len()).expect("sk_diff_flt");

    let mut index = CloneIndex::default();
    index.insert(CloneExemplar {
        address: base,
        area: "entity".to_string(),
        unit_name: "free_140001000".to_string(),
        class_ident: None,
        cpp_code: "float FUN_140001000(int* p, float x) { p[2] = 0x48; return 1.5f + x; }"
            .to_string(),
        skeleton: sk_a,
    });

    // Exact clone matches T1 `lookup` and MUST NOT match `lookup_t2`.
    assert_eq!(index.lookup(&sk_exact).len(), 1);
    assert!(index.lookup_t2(&sk_exact).is_empty());

    // Differing imm or float matches `lookup_t2` and MUST NOT match exact `lookup`.
    assert!(index.lookup(&sk_diff_imm).is_empty());
    assert_eq!(index.lookup_t2(&sk_diff_imm).len(), 1);
    assert!(index.lookup(&sk_diff_flt).is_empty());
    assert_eq!(index.lookup_t2(&sk_diff_flt).len(), 1);
}

#[test]
fn clone_t3_matches_offset_shifted_free_helpers_and_cluster_sizes() {
    let base = IMAGE_BASE + 0x1000;
    let mut text = vec![0x90u8; 0x80];
    // fn1 @ 0x1000: mov eax, [rcx+0x10]; add eax, [rcx+0x14]; mov [rcx+0x18], eax; add eax, edx; nop; ret (16B)
    let fn1: [u8; 16] = [
        0x8b, 0x41, 0x10, // mov eax, [rcx+0x10]
        0x03, 0x41, 0x14, // add eax, [rcx+0x14]
        0x89, 0x41, 0x18, // mov [rcx+0x18], eax
        0x03, 0xc2, // add eax, edx
        0x90, 0x90, 0x90, 0x90, 0xc3,
    ];
    // fn2 @ 0x1020: same ops with +0x20 struct offset shift (+0x30, +0x34, +0x38)
    let fn2: [u8; 16] = [
        0x8b, 0x41, 0x30, 0x03, 0x41, 0x34, 0x89, 0x41, 0x38, 0x03, 0xc2, 0x90, 0x90, 0x90, 0x90,
        0xc3,
    ];
    text[..fn1.len()].copy_from_slice(&fn1);
    text[0x20..0x20 + fn2.len()].copy_from_slice(&fn2);
    let img = image_with_sections(&text, &[0u8; 0x40]);

    let sk1 = compute_skeleton(&img, base, fn1.len()).expect("sk1");
    let sk2 = compute_skeleton(&img, base + 0x20, fn2.len()).expect("sk2");
    assert_ne!(sk1.key_hash, sk2.key_hash);
    assert_eq!(sk1.t3_key_hash, sk2.t3_key_hash);

    let mut idx = CloneIndex::default();
    let ex1 = CloneExemplar {
        address: base,
        area: "core".to_string(),
        unit_name: "free_140001000".to_string(),
        class_ident: None,
        cpp_code: "int FUN_140001000(char* p, int d) { int v = *(int*)(p + 0x10) + *(int*)(p + 0x14); *(int*)(p + 0x18) = v; return v + d; }".to_string(),
        skeleton: sk1,
    };
    idx.insert(ex1);
    let t3_hits = idx.lookup_t3(&sk2);
    assert_eq!(t3_hits.len(), 1);
    let free_unit = recipe::UnitFile {
        area: "core".to_string(),
        stem: "free_140001020".to_string(),
        name: "free_140001020".to_string(),
        rows: vec![
            recipe::UnitFunction {
                address: base,
                bytes: fn1.len() as u64,
                state: recipe::FunctionState::Open,
                ..recipe::UnitFunction::default()
            },
            recipe::UnitFunction {
                address: base + 0x20,
                bytes: fn2.len() as u64,
                state: recipe::FunctionState::Open,
                ..recipe::UnitFunction::default()
            },
        ],
    };
    let generated =
        instantiate_t3_clone(&free_unit, base + 0x20, &sk2, t3_hits[0]).expect("t3 clone");
    assert_eq!(generated.pattern, "clone-t3");
    assert!(generated.body.contains("0x30"), "{}", generated.body);
    assert!(generated.body.contains("0x34"), "{}", generated.body);
    assert!(generated.body.contains("0x38"), "{}", generated.body);

    let sizes = compute_open_cluster_sizes(&[free_unit], &img);
    assert!(sizes.is_empty()); // T3 differs in disp, whereas T2 cluster requires identical disp
}

#[test]
fn clone_t3_and_t23_support_class_units_with_law6_gate() {
    let base = IMAGE_BASE + 0x1000;
    let mut text = vec![0x90u8; 0xc0];
    // fn1 @ 0x1000: mov eax, [rdx+0x10]; add eax, 0x48; mov [rdx+0x14], eax; ret (16B)
    let fn1: [u8; 16] = [
        0x8b, 0x42, 0x10, // mov eax, [rdx+0x10]
        0x05, 0x48, 0x00, 0x00, 0x00, // add eax, 0x48
        0x89, 0x42, 0x14, // mov [rdx+0x14], eax
        0x90, 0x90, 0x90, 0x90, 0xc3,
    ];
    // fn2 @ 0x1020 (T3 only): same imm 0x48, shifted disp (+0x30, +0x34)
    let fn2: [u8; 16] = [
        0x8b, 0x42, 0x30, 0x05, 0x48, 0x00, 0x00, 0x00, 0x89, 0x42, 0x34, 0x90, 0x90, 0x90, 0x90,
        0xc3,
    ];
    // fn3 @ 0x1040 (T2+T3): differing imm (0x90) AND shifted disp (+0x30, +0x34)
    let fn3: [u8; 16] = [
        0x8b, 0x42, 0x30, 0x05, 0x90, 0x00, 0x00, 0x00, 0x89, 0x42, 0x34, 0x90, 0x90, 0x90, 0x90,
        0xc3,
    ];
    text[..fn1.len()].copy_from_slice(&fn1);
    text[0x20..0x20 + fn2.len()].copy_from_slice(&fn2);
    text[0x40..0x40 + fn3.len()].copy_from_slice(&fn3);
    let img = image_with_sections(&text, &[0u8; 0x40]);

    let sk1 = compute_skeleton(&img, base, fn1.len()).expect("sk1");
    let sk2 = compute_skeleton(&img, base + 0x20, fn2.len()).expect("sk2");
    let sk3 = compute_skeleton(&img, base + 0x40, fn3.len()).expect("sk3");
    assert_eq!(sk1.t3_key_hash, sk2.t3_key_hash);
    assert_ne!(sk1.t3_key_hash, sk3.t3_key_hash);
    assert_eq!(sk1.t23_key_hash, sk3.t23_key_hash);

    let mut idx = CloneIndex::default();
    let ex_clean = CloneExemplar {
        address: base,
        area: "scripting".to_string(),
        unit_name: "GameValue".to_string(),
        class_ident: Some("GameValue".to_string()),
        cpp_code: "int GameValue::FUN_140001000(char* p) { int v = *(int*)(p + 0x10) + 0x48; *(int*)(p + 0x14) = v; return v; }".to_string(),
        skeleton: sk1.clone(),
    };
    idx.insert(ex_clean.clone());

    let class_unit = recipe::UnitFile {
        area: "scripting".to_string(),
        stem: "GameValue".to_string(),
        name: "GameValue".to_string(),
        rows: Vec::new(),
    };

    // Class-unit T3 succeeds when offsets target a non-`this` pointer (`p`).
    let t3_hits = idx.lookup_t3(&sk2);
    assert_eq!(t3_hits.len(), 1);
    let gen_t3 =
        instantiate_t3_clone(&class_unit, base + 0x20, &sk2, t3_hits[0]).expect("class t3");
    assert_eq!(gen_t3.pattern, "clone-t3");
    assert!(
        gen_t3.body.contains("0x30")
            && gen_t3.body.contains("0x34")
            && gen_t3.body.contains("0x48")
    );

    // Class-unit T2+T3 succeeds when BOTH imm (`0x48 -> 0x90`) AND disp (`0x10/0x14 -> 0x30/0x34`) change.
    let t23_hits = idx.lookup_t23(&sk3);
    assert_eq!(t23_hits.len(), 1);
    let gen_t23 =
        instantiate_t23_clone(&class_unit, base + 0x40, &sk3, t23_hits[0]).expect("class t23");
    assert_eq!(gen_t23.pattern, "clone-t23");
    assert!(
        gen_t23.body.contains("0x30")
            && gen_t23.body.contains("0x34")
            && gen_t23.body.contains("0x90")
    );

    // Law 6 gate MUST reject any class-unit clone containing raw `this + offset` arithmetic.
    let ex_law6_bad = CloneExemplar {
        address: base,
        area: "scripting".to_string(),
        unit_name: "GameValue".to_string(),
        class_ident: Some("GameValue".to_string()),
        cpp_code: "int GameValue::FUN_140001000() { int v = *(int*)((char*)this + 0x10) + 0x48; *(int*)((char*)this + 0x14) = v; return v; }".to_string(),
        skeleton: sk1,
    };
    assert!(instantiate_t3_clone(&class_unit, base + 0x20, &sk2, &ex_law6_bad).is_none());
    assert!(instantiate_t23_clone(&class_unit, base + 0x40, &sk3, &ex_law6_bad).is_none());
}
