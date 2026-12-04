//! Unit tests for machine-code pattern recognisers.

use crate::systems::pattern_generator::recognize;
use crate::systems::pattern_generator::tests::image_with_sections;
use rebyte_core::project::DEFAULT_X64_IMAGE_BASE as IMAGE_BASE;

#[test]
fn recognizes_core_patterns() {
    let base = IMAGE_BASE + 0x1000;

    // 1. empty-void (`ret`)
    let img = image_with_sections(&[0xc3], &[]);
    let g = recognize(&img, base, 1).expect("empty-void");
    assert_eq!(g.pattern, "empty-void");
    assert!(g.body.contains("void FUN_140001000()"));

    // 2. const-return (`mov eax, 42; ret`)
    let img = image_with_sections(&[0xb8, 42, 0, 0, 0, 0xc3], &[]);
    let g = recognize(&img, base, 6).expect("const-return");
    assert_eq!(g.pattern, "const-return");
    assert!(g.body.contains("0x2au"));

    // 3. adjustor-thunk (`sub rcx, 0x18; jmp +0x20`)
    let img = image_with_sections(&[0x48, 0x83, 0xe9, 0x18, 0xe9, 0x20, 0, 0, 0], &[]);
    let g = recognize(&img, base, 9).expect("adjustor-thunk");
    assert_eq!(g.pattern, "adjustor-thunk");
    assert!(g.body.contains("self - 0x18"), "{}", g.body);
    assert!(g.body.contains("FUN_140001029"), "{}", g.body);

    // 4. field-getter (`movss xmm0, [rcx + 0x24]; ret`)
    let img = image_with_sections(&[0xf3, 0x0f, 0x10, 0x41, 0x24, 0xc3], &[]);
    let g = recognize(&img, base, 6).expect("field-getter");
    assert_eq!(g.pattern, "field-getter");
    assert!(g.types.contains("pad_0[0x24]") && g.types.contains("float field"));

    // 5. field-setter (`mov [rcx + 0x10], edx; ret`)
    let img = image_with_sections(&[0x89, 0x51, 0x10, 0xc3], &[]);
    let g = recognize(&img, base, 4).expect("field-setter");
    assert_eq!(g.pattern, "field-setter");
    assert!(g.body.contains("self->field = value;"));

    // 6. global-addr (`lea rax, [rip + 0xff9]; ret` -> 0x140002000)
    let img = image_with_sections(&[0x48, 0x8d, 0x05, 0xf9, 0x0f, 0x00, 0x00, 0xc3], &[0; 8]);
    let g = recognize(&img, base, 8).expect("global-addr");
    assert_eq!(g.pattern, "global-addr");
    assert!(g.body.contains("DAT_140002000"));
}

#[test]
fn recognizes_scalar_deleting_dtor_and_rtti_chain() {
    let base = IMAGE_BASE + 0x1000;
    // Scalar deleting dtor (vtable + delete) matching Arma 3's 43-byte pattern:
    // push rbx; sub rsp, 0x20; lea rax, [rip+0xff1]; mov rbx, rcx; mov [rcx], rax;
    // test dl, 1; je +10; mov edx, 8; call +0x80; mov rax, rbx; add rsp, 0x20; pop rbx; ret
    let dtor_vft: Vec<u8> = vec![
        0x40, 0x53, // push rbx
        0x48, 0x83, 0xec, 0x20, // sub rsp, 0x20
        0x48, 0x8d, 0x05, 0xf3, 0x0f, 0x00, 0x00, // lea rax, [rip+0xff3] -> 0x140002000
        0x48, 0x8b, 0xd9, // mov rbx, rcx
        0x48, 0x89, 0x01, // mov [rcx], rax
        0xf6, 0xc2, 0x01, // test dl, 1
        0x74, 0x0a, // je done (+10 -> offset 34)
        0xba, 0x08, 0x00, 0x00, 0x00, // mov edx, 8
        0xe8, 0x50, 0x00, 0x00, 0x00, // call +0x50
        0x48, 0x8b, 0xc3, // mov rax, rbx (offset 34)
        0x48, 0x83, 0xc4, 0x20, // add rsp, 0x20
        0x5b, // pop rbx
        0xc3, // ret
    ];
    let img = image_with_sections(&dtor_vft, &[0; 16]);
    let g = recognize(&img, base, dtor_vft.len()).expect("scalar-deleting-dtor-vtable");
    assert_eq!(g.pattern, "scalar-deleting-dtor-vtable");
    assert!(
        g.body.contains("DAT_140002000") && g.body.contains("0x8ull"),
        "{}",
        g.body
    );

    // RTTI chain (`lea rax, [DAT_1]; cmp rax, rdx; je ok; lea rax, [DAT_2]; cmp rax, rdx; sete al; ret; ok: mov al, 1; ret`)
    let rtti: Vec<u8> = vec![
        0x48, 0x8d, 0x05, 0xf9, 0x0f, 0x00, 0x00, // lea rax, [0x140002000]
        0x48, 0x3b, 0xc2, // cmp rax, rdx
        0x74, 0x0e, // je ok (offset 26)
        0x48, 0x8d, 0x05, 0xf5, 0x0f, 0x00, 0x00, // lea rax, [0x140002008]
        0x48, 0x3b, 0xc2, // cmp rax, rdx
        0x0f, 0x94, 0xc0, // sete al
        0xc3, // ret
        0xb0, 0x01, // ok: mov al, 1
        0xc3, // ret
    ];
    let img = image_with_sections(&rtti, &[0; 16]);
    let g = recognize(&img, base, rtti.len()).expect("rtti-type-chain");
    assert_eq!(g.pattern, "rtti-type-chain");
    assert!(
        g.body.contains("DAT_140002000") && g.body.contains("DAT_140002008"),
        "{}",
        g.body
    );

    // Generalized scalar-deleting-dtor-seq: member dtor at +0x28 + base vftable write + delete
    // push rbx; sub rsp, 0x20; mov rbx, rcx; mov edi, edx; lea rcx, [rcx+0x28]; call +0x80;
    // lea rax, [0x140002000]; mov [rbx], rax; test dil, 1; je done; mov edx, 0x40; mov rcx, rbx;
    // call +0x60; done: mov rax, rbx; add rsp, 0x20; pop rbx; ret
    let dtor_seq: Vec<u8> = vec![
        0x40, 0x53, // 0x1000: push rbx
        0x48, 0x83, 0xec, 0x20, // 0x1002: sub rsp, 0x20
        0x48, 0x8b, 0xd9, // 0x1006: mov rbx, rcx
        0x8b, 0xfa, // 0x1009: mov edi, edx
        0x48, 0x8d, 0x49, 0x28, // 0x100b: lea rcx, [rcx + 0x28]
        0xe8, 0x80, 0x00, 0x00, 0x00, // 0x100f: call +0x80
        0x48, 0x8d, 0x05, 0xe5, 0x0f, 0x00, 0x00, // 0x1014: lea rax, [0x140002000]
        0x48, 0x89, 0x03, // 0x101b: mov [rbx], rax
        0x40, 0xf6, 0xc7, 0x01, // 0x101e: test dil, 1
        0x74, 0x0d, // 0x1022: je done (0x1031)
        0xba, 0x40, 0x00, 0x00, 0x00, // 0x1024: mov edx, 0x40
        0x48, 0x8b, 0xcb, // 0x1029: mov rcx, rbx
        0xe8, 0x60, 0x00, 0x00, 0x00, // 0x102c: call +0x60
        0x48, 0x8b, 0xc3, // 0x1031: mov rax, rbx
        0x48, 0x83, 0xc4, 0x20, // 0x1034: add rsp, 0x20
        0x5b, // 0x1038: pop rbx
        0xc3, // 0x1039: ret
    ];
    let img = image_with_sections(&dtor_seq, &[0; 16]);
    let g = recognize(&img, base, dtor_seq.len()).expect("scalar-deleting-dtor-seq");
    assert_eq!(g.pattern, "scalar-deleting-dtor-seq");
    assert!(
        g.body.contains("&self->m_28")
            && g.body.contains("DAT_140002000")
            && g.body.contains("0x40ull"),
        "{}",
        g.body
    );

    // Composite destructor with RefCountBase release + null-check free + vftable + tail jmp
    let comp_dtor: Vec<u8> = vec![
        0x40, 0x53, // 0x1000: push rbx
        0x48, 0x83, 0xec, 0x20, // 0x1002: sub rsp, 0x20
        0x48, 0x8b, 0xd9, // 0x1006: mov rbx, rcx
        0x48, 0x8b, 0x49, 0x18, // 0x1009: mov rcx, [rcx + 0x18]
        0x48, 0x85, 0xc9, // 0x100d: test rcx, rcx
        0x74, 0x1b, // 0x1010: je 0x102d
        0xb8, 0xff, 0xff, 0xff, 0xff, // 0x1012: mov eax, -1
        0xf0, 0x0f, 0xc1, 0x41, 0x08, // 0x1017: lock xadd [rcx + 8], eax
        0x83, 0xf8, 0x01, // 0x101c: cmp eax, 1
        0x75, 0x06, // 0x101f: jne 0x1027
        0x48, 0x8b, 0x01, // 0x1021: mov rax, [rcx]
        0xff, 0x50, 0x08, // 0x1024: call [rax + 8]
        0x48, 0xc7, 0x43, 0x18, 0x00, 0x00, 0x00, 0x00, // 0x1027: mov qword ptr [rbx+0x18], 0
        0x48, 0x8d, 0x05, 0xc9, 0x0f, 0x00, 0x00, // lea rax, [rip + ...]
        0x48, 0x8b, 0xcb, // mov rcx, rbx
        0x48, 0x89, 0x03, // mov [rbx], rax
        0x48, 0x83, 0xc4, 0x20, // add rsp, 0x20
        0x5b, // pop rbx
        0xe9, 0x40, 0x00, 0x00, 0x00, // jmp +0x40
    ];
    let mut comp_dtor_fixed = comp_dtor;
    // Fix je target (0x1027 + 8 = 0x102f -> disp from 0x1012 is 0x1d) and lea disp (from 0x1036 to 0x2000 is 0xfca)
    comp_dtor_fixed[17] = 0x1d;
    comp_dtor_fixed[50..54].copy_from_slice(&0x0fcau32.to_le_bytes());
    let img = image_with_sections(&comp_dtor_fixed, &[0; 16]);
    let g = recognize(&img, base, comp_dtor_fixed.len()).expect("composite-dtor");
    assert_eq!(g.pattern, "composite-dtor");
    assert!(
        g.body.contains("Destroy()")
            && g.body.contains("DAT_140002000")
            && g.body.contains("self->m_18 = nullptr"),
        "{}",
        g.body
    );

    // Composite constructor with base call + arg store + member call + vftable + return this
    let comp_ctor: Vec<u8> = vec![
        0x40, 0x53, // push rbx
        0x48, 0x83, 0xec, 0x20, // sub rsp, 0x20
        0x48, 0x8b, 0xd9, // mov rbx, rcx
        0x8b, 0xfa, // mov edi, edx
        0xe8, 0x80, 0x00, 0x00, 0x00, // call +0x80 (base ctor on rcx = this)
        0x48, 0x8d, 0x05, 0xe9, 0x0f, 0x00, 0x00, // lea rax, [0x140002000]
        0x48, 0x89, 0x03, // mov [rbx], rax
        0x89, 0x7b, 0x18, // mov [rbx + 0x18], edi
        0x48, 0x8b, 0xc3, // mov rax, rbx
        0x48, 0x83, 0xc4, 0x20, // add rsp, 0x20
        0x5b, // pop rbx
        0xc3, // ret
    ];
    let img = image_with_sections(&comp_ctor, &[0; 16]);
    let g = recognize(&img, base, comp_ctor.len()).expect("composite-ctor");
    assert_eq!(g.pattern, "composite-ctor");
    assert!(
        g.body.contains("DAT_140002000")
            && g.body.contains("self->m_18 = (unsigned int)a2")
            && g.body.contains("return self"),
        "{}",
        g.body
    );
}

#[test]
fn recognizes_engine_patterns_nmma_copy_and_member_release() {
    let base = IMAGE_BASE + 0x1000;

    // 1. nmma-ptr-match:
    // lea rax, [0x140002000]; cmp rdx, rax; je hit; lea rax, [0x140002010]; cmp rdx, rax; je hit;
    // lea rax, [0x140002000]; ret; hit: lea rax, [0x140002001]; ret
    let nmma: Vec<u8> = vec![
        0x48, 0x8d, 0x05, 0xf9, 0x0f, 0x00, 0x00, // 0x1000: lea rax, [0x140002000]
        0x48, 0x39, 0xc2, // 0x1007: cmp rdx, rax
        0x74, 0x14, // 0x100a: je 0x1020 (+0x14)
        0x48, 0x8d, 0x05, 0xfd, 0x0f, 0x00, 0x00, // 0x100c: lea rax, [0x140002010]
        0x48, 0x39, 0xc2, // 0x1013: cmp rdx, rax
        0x74, 0x08, // 0x1016: je 0x1020 (+0x08)
        0x48, 0x8d, 0x05, 0xe1, 0x0f, 0x00, 0x00, // 0x1018: lea rax, [0x140002000]
        0xc3, // 0x101f: ret
        0x48, 0x8d, 0x05, 0xda, 0x0f, 0x00, 0x00, // 0x1020: lea rax, [0x140002001]
        0xc3, // 0x1027: ret
    ];
    let img = image_with_sections(&nmma, &[0; 32]);
    let g = recognize(&img, base, nmma.len()).expect("nmma-ptr-match");
    assert_eq!(g.pattern, "nmma-ptr-match");
    assert!(g.body.contains("DAT_140002000 + 1"), "{}", g.body);
    assert!(g.body.contains("DAT_140002010"), "{}", g.body);

    // 2. plain-copy-ctor:
    // lea rax, [0x140002000]; mov [rcx], rax; mov eax, [rdx+8]; mov [rcx+8], eax; mov rax, rcx; ret
    let copy_ctor: Vec<u8> = vec![
        0x48, 0x8d, 0x05, 0xf9, 0x0f, 0x00, 0x00, // lea rax, [0x140002000]
        0x48, 0x89, 0x01, // mov [rcx], rax
        0x8b, 0x42, 0x08, // mov eax, [rdx + 8]
        0x89, 0x41, 0x08, // mov [rcx + 8], eax
        0x48, 0x89, 0xc8, // mov rax, rcx
        0xc3, // ret
    ];
    let img = image_with_sections(&copy_ctor, &[0; 16]);
    let g = recognize(&img, base, copy_ctor.len()).expect("plain-copy-ctor");
    assert_eq!(g.pattern, "plain-copy-ctor");
    assert!(g.body.contains("dst->m_8 = src->s_8;"), "{}", g.body);
    assert!(g.body.contains("DAT_140002000"), "{}", g.body);
}
