use std::collections::HashMap;

use sha2::{Digest, Sha256};

use super::codeview::*;
use super::type_table::*;
use super::*;
use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::signature::{Signature, Slot, SlotKind};

fn push_cv_record(buf: &mut Vec<u8>, leaf: u16, body: &[u8]) {
    let len = (2 + body.len()) as u16;
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(&leaf.to_le_bytes());
    buf.extend_from_slice(body);
}

#[test]
fn type_table_decodes_procedures_mfunctions_udts_enums_and_variadics() {
    let mut t = Vec::new();
    t.extend_from_slice(&CV_SIGNATURE_C13.to_le_bytes());

    // 0x1000: LF_STRUCTURE forward ref "Small4" (prop=0x280, sz=0)
    let mut b = Vec::new();
    b.extend_from_slice(&0u16.to_le_bytes());
    b.extend_from_slice(&0x0280u16.to_le_bytes());
    b.extend_from_slice(&[0u8; 12]);
    b.extend_from_slice(&0u16.to_le_bytes());
    b.extend_from_slice(b"Small4\0");
    push_cv_record(&mut t, LF_STRUCTURE, &b);

    // 0x1001: LF_STRUCTURE complete "Small4" (prop=0x200, sz=4)
    let mut b = Vec::new();
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&0x0200u16.to_le_bytes());
    b.extend_from_slice(&[0u8; 12]);
    b.extend_from_slice(&4u16.to_le_bytes());
    b.extend_from_slice(b"Small4\0");
    push_cv_record(&mut t, LF_STRUCTURE, &b);

    // 0x1002: LF_STRUCTURE complete "Big16" (prop=0x200, sz=16)
    let mut b = Vec::new();
    b.extend_from_slice(&4u16.to_le_bytes());
    b.extend_from_slice(&0x0200u16.to_le_bytes());
    b.extend_from_slice(&[0u8; 12]);
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"Big16\0");
    push_cv_record(&mut t, LF_STRUCTURE, &b);

    // 0x1003: LF_ENUM underlying u8 (0x20)
    let mut b = Vec::new();
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&0u16.to_le_bytes());
    b.extend_from_slice(&0x20u32.to_le_bytes());
    b.extend_from_slice(b"E8\0");
    push_cv_record(&mut t, LF_ENUM, &b);

    // 0x1004: LF_ARGLIST [int(0x74), float(0x40), Small4(0x1000 fwd), Big16(0x1002), E8(0x1003), double(0x41)]
    let mut b = Vec::new();
    b.extend_from_slice(&6u32.to_le_bytes());
    for tid in [0x74u32, 0x40, 0x1000, 0x1002, 0x1003, 0x41] {
        b.extend_from_slice(&tid.to_le_bytes());
    }
    push_cv_record(&mut t, LF_ARGLIST, &b);

    // 0x1005: LF_PROCEDURE returning Big16 (hidden ret*!) with arglist 0x1004
    let mut b = Vec::new();
    b.extend_from_slice(&0x1002u32.to_le_bytes());
    b.push(0); // cc
    b.push(0); // func_attr (size 16 still needs hidden ret*)
    b.extend_from_slice(&6u16.to_le_bytes());
    b.extend_from_slice(&0x1004u32.to_le_bytes());
    push_cv_record(&mut t, LF_PROCEDURE, &b);

    // 0x1006: LF_POINTER -> 0x1005 (function pointer call site)
    let mut b = Vec::new();
    b.extend_from_slice(&0x1005u32.to_le_bytes());
    b.extend_from_slice(&0x1000cu32.to_le_bytes());
    push_cv_record(&mut t, LF_POINTER, &b);

    // 0x1007: LF_MFUNCTION returning Small4 (member func -> hidden ret* after this!), args=[0x1004]
    let mut b = Vec::new();
    b.extend_from_slice(&0x1000u32.to_le_bytes()); // ret Small4
    b.extend_from_slice(&0x1002u32.to_le_bytes()); // class
    b.extend_from_slice(&0x0603u32.to_le_bytes()); // this void*
    b.push(0);
    b.push(1); // cxxreturnudt
    b.extend_from_slice(&6u16.to_le_bytes());
    b.extend_from_slice(&0x1004u32.to_le_bytes());
    b.extend_from_slice(&0i32.to_le_bytes());
    push_cv_record(&mut t, LF_MFUNCTION, &b);

    // 0x1008: LF_ARGLIST [char*(0x670), T_NOTYPE(0x0)] (variadic)
    let mut b = Vec::new();
    b.extend_from_slice(&2u32.to_le_bytes());
    b.extend_from_slice(&0x0670u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    push_cv_record(&mut t, LF_ARGLIST, &b);

    // 0x1009: LF_PROCEDURE returning int (0x74), variadic
    let mut b = Vec::new();
    b.extend_from_slice(&0x74u32.to_le_bytes());
    b.push(0);
    b.push(0);
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&0x1008u32.to_le_bytes());
    push_cv_record(&mut t, LF_PROCEDURE, &b);

    let table = TypeTable::parse(&t).expect("parse type table");

    // Function pointer returning Big16: hidden ret* + 6 args = 7 slots.
    let sig_fp = table.resolve_callable(0x1006).expect("resolve fp");
    assert_eq!(
        sig_fp.result,
        Slot {
            kind: SlotKind::Int,
            bits: 64
        }
    );
    assert_eq!(
        sig_fp.slots,
        vec![
            Slot {
                kind: SlotKind::Int,
                bits: 64
            }, // hidden ret*
            Slot {
                kind: SlotKind::Int,
                bits: 32
            }, // int
            Slot {
                kind: SlotKind::Float,
                bits: 32
            }, // float
            Slot {
                kind: SlotKind::Int,
                bits: 32
            }, // Small4 by value (resolved fwdref!)
            Slot {
                kind: SlotKind::Int,
                bits: 64
            }, // Big16 hidden ptr
            Slot {
                kind: SlotKind::Int,
                bits: 8
            }, // E8 enum
            Slot {
                kind: SlotKind::Float,
                bits: 64
            }, // double
        ]
    );

    // Member function returning Small4: this + hidden ret* + 6 args = 8 slots.
    let sig_mfn = table.resolve_callable(0x1007).expect("resolve mfn");
    assert_eq!(sig_mfn.slots.len(), 8);
    assert_eq!(
        sig_mfn.slots[0],
        Slot {
            kind: SlotKind::Int,
            bits: 64
        }
    ); // this
    assert_eq!(
        sig_mfn.slots[1],
        Slot {
            kind: SlotKind::Int,
            bits: 64
        }
    ); // hidden ret*
    assert_eq!(
        sig_mfn.slots[2],
        Slot {
            kind: SlotKind::Int,
            bits: 32
        }
    ); // int

    // Variadic: stops at T_NOTYPE(0), keeps fixed char* slot.
    let sig_var = table.resolve_callable(0x1009).expect("resolve variadic");
    assert_eq!(
        sig_var.result,
        Slot {
            kind: SlotKind::Int,
            bits: 32
        }
    );
    assert_eq!(
        sig_var.slots,
        vec![Slot {
            kind: SlotKind::Int,
            bits: 64
        }]
    );
}

fn build_debug_s(
    entries: &[(u32, u32, u32)],
) -> (Vec<u8>, Vec<crate::engines::binary::object_file::Reloc>) {
    // Each entry is (reloc_sym_idx, off_within_sym, type_index).
    let mut sym_sub = Vec::new();
    let mut relocs = Vec::new();
    for &(sym_idx, off, tid) in entries {
        let rec_off_in_sec = 4 + 8 + sym_sub.len();
        let mut body = Vec::new();
        body.extend_from_slice(&off.to_le_bytes()); // off (SECREL reloc here)
        body.extend_from_slice(&0u16.to_le_bytes()); // sect
        body.extend_from_slice(&0u16.to_le_bytes()); // pad0
        body.extend_from_slice(&tid.to_le_bytes()); // typind
        push_cv_record(&mut sym_sub, S_CALLSITEINFO, &body);
        relocs.push(crate::engines::binary::object_file::Reloc {
            offset: (rec_off_in_sec + 4) as u32,
            symbol: sym_idx,
            kind: IMAGE_REL_AMD64_SECREL,
        });
    }
    let mut sec = Vec::new();
    sec.extend_from_slice(&CV_SIGNATURE_C13.to_le_bytes());
    sec.extend_from_slice(&DEBUG_S_SYMBOLS.to_le_bytes());
    sec.extend_from_slice(&(sym_sub.len() as u32).to_le_bytes());
    sec.extend_from_slice(&sym_sub);
    while !sec.len().is_multiple_of(4) {
        sec.push(0);
    }
    (sec, relocs)
}

#[test]
fn extract_call_sites_maps_indirect_call_tail_jmp_and_digest() {
    use crate::engines::binary::object_file::{CODE, Section, Symbol};

    // Code section with 4-byte prefix padding before our function at sym.value = 4:
    //   +0..+4:   nops (unrelated)
    //   +4..+6:   call rax              (ff d0, len 2 -> returns_to = base + 6)
    //   +6..+8:   call qword ptr [rcx]  (ff 11, len 2 -> returns_to = base + 8)
    //   +8..+11:  jmp qword ptr [rax+8] (ff 60 08, len 3 -> tail jmp_addr = base + 8)
    let code = vec![
        0x90, 0x90, 0x90, 0x90, // prefix
        0xff, 0xd0, // call rax (off=0 relative to sym)
        0xff, 0x11, // call [rcx] (off=2 relative to sym)
        0xff, 0x60, 0x08, // jmp [rax+8] (off=4 relative to sym)
    ];

    let mut t = Vec::new();
    t.extend_from_slice(&CV_SIGNATURE_C13.to_le_bytes());
    // 0x1000: LF_ARGLIST [] (0 args)
    push_cv_record(&mut t, LF_ARGLIST, &0u32.to_le_bytes());
    // 0x1001: LF_PROCEDURE void()
    let mut p0 = Vec::new();
    p0.extend_from_slice(&0x03u32.to_le_bytes());
    p0.extend_from_slice(&[0, 0, 0, 0]);
    p0.extend_from_slice(&0x1000u32.to_le_bytes());
    push_cv_record(&mut t, LF_PROCEDURE, &p0);
    // 0x1002: LF_ARGLIST [void*(0x0603), float(0x40), int(0x74), bool(0x30), double(0x41)]
    let mut a5 = Vec::new();
    a5.extend_from_slice(&5u32.to_le_bytes());
    for tid in [0x0603u32, 0x40, 0x74, 0x30, 0x41] {
        a5.extend_from_slice(&tid.to_le_bytes());
    }
    push_cv_record(&mut t, LF_ARGLIST, &a5);
    // 0x1003: LF_PROCEDURE int(void*, float, int, bool, double)
    let mut p5 = Vec::new();
    p5.extend_from_slice(&0x74u32.to_le_bytes());
    p5.push(0);
    p5.push(0);
    p5.extend_from_slice(&5u16.to_le_bytes());
    p5.extend_from_slice(&0x1002u32.to_le_bytes());
    push_cv_record(&mut t, LF_PROCEDURE, &p5);
    // 0x1004: LF_MFUNCTION void Foo::m() (this only -> 1 slot)
    let mut m0 = Vec::new();
    m0.extend_from_slice(&0x03u32.to_le_bytes());
    m0.extend_from_slice(&0x03u32.to_le_bytes());
    m0.extend_from_slice(&0x0603u32.to_le_bytes());
    m0.extend_from_slice(&[0, 0, 0, 0]);
    m0.extend_from_slice(&0x1000u32.to_le_bytes());
    m0.extend_from_slice(&0i32.to_le_bytes());
    push_cv_record(&mut t, LF_MFUNCTION, &m0);

    let (debug_s, relocs) = build_debug_s(&[
        (0, 0, 0x1001), // call rax -> 0 args
        (0, 2, 0x1003), // call [rcx] -> 5 args
        (0, 4, 0x1004), // jmp [rax+8] -> 1 arg (this)
    ]);

    let coff = ObjectFile::new(
        vec![
            Section {
                name: ".text".to_string(),
                data: code,
                flags: CODE,
                relocs: Vec::new(),
            },
            Section {
                name: ".debug$T".to_string(),
                data: t,
                flags: 0,
                relocs: Vec::new(),
            },
            Section {
                name: ".debug$S".to_string(),
                data: debug_s,
                flags: 0,
                relocs,
            },
        ],
        vec![Some(Symbol {
            name: "?f_FUN_140001000".to_string(),
            value: 4,
            section: 1,
            kind: 0x20,
            storage: 2,
        })],
    );

    let base = 0x1_5000_0000u64;
    let bases = HashMap::from([(0usize, base)]);
    let sites = extract_call_sites(&coff, &bases);
    assert!(!sites.is_empty());
    assert_eq!(sites.max_arity, 5);

    let sig0 = sites.lookup(base + 6, None).expect("0-arg indirect call");
    assert!(sig0.slots.is_empty());

    let sig5 = sites.lookup(base + 8, None).expect("5-arg indirect call");
    assert_eq!(
        sig5.slots,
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
        ]
    );

    let sig_tail = sites
        .lookup(0x7ffe_0000_0000, Some((base + 8, 3)))
        .expect("tail jmp");
    assert_eq!(
        sig_tail.slots,
        vec![Slot {
            kind: SlotKind::Int,
            bits: 64
        }]
    );
    assert!(
        sites
            .lookup(0x7ffe_0000_0000, Some((base + 4, 4)))
            .is_none()
    );

    // Digest changes when any call-site signature changes.
    let mut h1 = Sha256::new();
    sites.digest_into(&mut h1);
    let d1: [u8; 32] = h1.finalize().into();

    let mut modified = sites.clone();
    modified
        .by_return_addr
        .get_mut(&(base + 6))
        .unwrap()
        .slots
        .push(Slot {
            kind: SlotKind::Int,
            bits: 32,
        });
    let mut h2 = Sha256::new();
    modified.digest_into(&mut h2);
    let d2: [u8; 32] = h2.finalize().into();
    assert_ne!(d1, d2);

    // Digest also changes when only stack_write_caps changes.
    let mut cap_modified = sites.clone();
    cap_modified
        .by_return_addr
        .get_mut(&(base + 8))
        .unwrap()
        .stack_write_caps[0] = 8;
    let mut h3 = Sha256::new();
    cap_modified.digest_into(&mut h3);
    let d3: [u8; 32] = h3.finalize().into();
    assert_ne!(d1, d3);

    // Remapping cached CodeView to a different section base succeeds without reparsing.
    let remapped_base = 0x1_5001_0000u64;
    let remapped = extract_call_sites(&coff, &HashMap::from([(0usize, remapped_base)]));
    assert!(remapped.lookup(remapped_base + 6, None).is_some());
    assert!(remapped.lookup(remapped_base + 8, None).is_some());
    assert!(
        remapped
            .lookup(0x7ffe_0000_0000, Some((remapped_base + 8, 3)))
            .is_some()
    );

    // The sites of the code section that read their target from a table, by where they read
    // it: `call rax` reads none.
    let through: Vec<(i64, usize)> = calls_through(&coff, 0)
        .into_iter()
        .map(|(displacement, signature)| (displacement, signature.slots.len()))
        .collect();
    assert_eq!(through, vec![(0, 5), (8, 1)]);
    assert!(calls_through(&coff, 1).is_empty());
}

/// An `LF_STRUCTURE` named `name`: complete with `size` bytes, or a forward reference without
/// one. `shape` is the type of its virtual table's shape (zero: no virtual functions).
fn push_struct(buf: &mut Vec<u8>, name: &str, shape: u32, size: Option<u16>) {
    let mut b = Vec::new();
    b.extend_from_slice(&1u16.to_le_bytes());
    let property: u16 = if size.is_some() { 0x0200 } else { 0x0280 };
    b.extend_from_slice(&property.to_le_bytes());
    b.extend_from_slice(&[0u8; 8]);
    b.extend_from_slice(&shape.to_le_bytes());
    b.extend_from_slice(&size.unwrap_or(0).to_le_bytes());
    b.extend_from_slice(name.as_bytes());
    b.push(0);
    push_cv_record(buf, LF_STRUCTURE, &b);
}

fn push_pointer(buf: &mut Vec<u8>, underlying: u32) {
    let mut b = Vec::new();
    b.extend_from_slice(&underlying.to_le_bytes());
    b.extend_from_slice(&0x1000cu32.to_le_bytes());
    push_cv_record(buf, LF_POINTER, &b);
}

/// An `LF_MFUNCTION` of a class whose `this` has type `this`.
fn push_member(buf: &mut Vec<u8>, returned: u32, this: u32, returns_object: bool, args: u32) {
    let mut b = Vec::new();
    b.extend_from_slice(&returned.to_le_bytes());
    b.extend_from_slice(&0x1000u32.to_le_bytes());
    b.extend_from_slice(&this.to_le_bytes());
    b.push(0);
    b.push(u8::from(returns_object));
    b.extend_from_slice(&0u16.to_le_bytes());
    b.extend_from_slice(&args.to_le_bytes());
    b.extend_from_slice(&0i32.to_le_bytes());
    push_cv_record(buf, LF_MFUNCTION, &b);
}

#[test]
fn a_write_through_a_slot_is_bounded_by_the_object_its_type_names() {
    let mut t = Vec::new();
    t.extend_from_slice(&CV_SIGNATURE_C13.to_le_bytes());
    push_struct(&mut t, "Vec12", 0, Some(12)); // 0x1000
    push_struct(&mut t, "Virt16", 0x1234, Some(16)); // 0x1001
    push_struct(&mut t, "Empty", 0, Some(1)); // 0x1002
    push_struct(&mut t, "Twice", 0, Some(8)); // 0x1003
    push_struct(&mut t, "Twice", 0, Some(16)); // 0x1004
    push_struct(&mut t, "Vec12", 0, None); // 0x1005
    push_struct(&mut t, "Twice", 0, None); // 0x1006
    // 0x1007: LF_MODIFIER const Vec12, through the forward reference
    let mut b = Vec::new();
    b.extend_from_slice(&0x1005u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&[0u8; 2]);
    push_cv_record(&mut t, LF_MODIFIER, &b);
    push_pointer(&mut t, 0x1000); // 0x1008: Vec12*
    push_pointer(&mut t, 0x1001); // 0x1009: Virt16*
    push_pointer(&mut t, 0x1002); // 0x100a: Empty*
    push_pointer(&mut t, 0x1006); // 0x100b: Twice*, through the forward reference
    push_pointer(&mut t, 0x1007); // 0x100c: const Vec12*
    push_pointer(&mut t, 0x1008); // 0x100d: Vec12**
    // 0x100e: LF_ARGLIST
    let args = [
        0x1008u32, 0x1009, 0x100a, 0x100b, 0x100c, 0x100d, 0x1000, 0x1001, 0x1006, 0x1004, 0x0640,
    ];
    let mut b = Vec::new();
    b.extend_from_slice(&(args.len() as u32).to_le_bytes());
    for tid in args {
        b.extend_from_slice(&tid.to_le_bytes());
    }
    push_cv_record(&mut t, LF_ARGLIST, &b);
    // 0x100f: LF_ARGLIST without arguments
    push_cv_record(&mut t, LF_ARGLIST, &0u32.to_le_bytes());
    push_member(&mut t, 0x1000, 0x100c, true, 0x100e); // 0x1010: Vec12 Vec12::m(args) const
    push_member(&mut t, 0x03, 0x1009, false, 0x100f); // 0x1011: void Virt16::m()
    push_member(&mut t, 0x03, 0x100a, false, 0x100f); // 0x1012: void Empty::m()

    let table = TypeTable::parse(&t).expect("parse type table");
    let member = table.resolve_callable(0x1010).expect("resolve member");
    assert_eq!(
        member.stack_write_caps,
        vec![
            12, // this: a small class without virtual functions
            12, // the hidden result
            12, // Vec12*
            24, // Virt16*: a larger derived object may stand behind it
            24, // Empty*: one byte bounds nothing
            24, // Twice*: two types of that name differ
            12, // const Vec12*
            8,  // Vec12**
            12, // Vec12 by value
            16, // Virt16 by value
            24, // Twice by value, through the forward reference
            16, // the larger Twice by value, named itself
            24, // float*
        ]
    );
    // One object for certain is only what the callee gets or returns by value: the result,
    // `Vec12`, `Virt16` and the `Twice` named itself. Behind a pointer an array may stand.
    let by_value: Vec<usize> = (0..member.by_value.len())
        .filter(|&slot| member.by_value[slot])
        .collect();
    assert_eq!(by_value, vec![1, 8, 9, 11]);
    for this_only in [0x1011, 0x1012] {
        let signature = table.resolve_callable(this_only).expect("resolve member");
        assert_eq!(signature.stack_write_caps, vec![24]);
        assert_eq!(signature.by_value, vec![false]);
    }

    // The same bounds reach a declaration given as text.
    let sizes = table.object_sizes();
    let text = Signature::parse_sized(
        "void __cdecl f(struct Vec12 * __ptr64,struct Virt16 * __ptr64,struct Twice * __ptr64)",
        &sizes,
    )
    .expect("parse");
    assert_eq!(text.stack_write_caps, vec![12, 24, 24]);
}
