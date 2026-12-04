use super::*;

fn fixture() -> Vec<u8> {
    // One code section with two functions and one relocation, two symbols (one long-named).
    let mut data = vec![0u8; 0x200];
    data[0..2].copy_from_slice(&0x8664u16.to_le_bytes());
    data[2..4].copy_from_slice(&1u16.to_le_bytes());
    data[8..12].copy_from_slice(&0x120u32.to_le_bytes());
    data[12..16].copy_from_slice(&3u32.to_le_bytes());
    data[20..28].copy_from_slice(b".text\0\0\0");
    data[28..32].copy_from_slice(&8u32.to_le_bytes());
    data[32..36].copy_from_slice(&8u32.to_le_bytes());
    data[36..40].copy_from_slice(&8u32.to_le_bytes());
    data[40..44].copy_from_slice(&0x100u32.to_le_bytes());
    data[44..48].copy_from_slice(&0x80u32.to_le_bytes());
    data[52..54].copy_from_slice(&1u16.to_le_bytes());
    data[56..60].copy_from_slice(&0x6000_0020u32.to_le_bytes());
    data[0x80] = 4;
    data[0x84] = 1;
    data[0x88] = 4;
    data[0x100..0x104].copy_from_slice(&[0x90, 0x90, 0xcc, 0xcc]);
    data[0x104..0x108].copy_from_slice(&[0xc3, 0xcc, 0xcc, 0xcc]);
    // Symbol 0: short-named function at 0.
    data[0x120..0x128].copy_from_slice(b"?fun1\0\0\0");
    data[0x128..0x12c].copy_from_slice(&0u32.to_le_bytes());
    data[0x12c..0x12e].copy_from_slice(&1i16.to_le_bytes());
    data[0x12e..0x130].copy_from_slice(&0x20u16.to_le_bytes());
    data[0x130] = 2;
    // Symbol 1: long-named function at 4, holding FUN_140001234.
    data[0x132..0x136].copy_from_slice(&0u32.to_le_bytes());
    data[0x136..0x13a].copy_from_slice(&4u32.to_le_bytes());
    data[0x13a..0x13e].copy_from_slice(&4u32.to_le_bytes());
    data[0x13e..0x140].copy_from_slice(&1i16.to_le_bytes());
    data[0x140..0x142].copy_from_slice(&0x20u16.to_le_bytes());
    data[0x142] = 2;
    // Symbol 2: a datum, not a function.
    data[0x144..0x14c].copy_from_slice(b"?dat1\0\0\0");
    data[0x14e..0x150].copy_from_slice(&1i16.to_le_bytes());
    data[0x152] = 2;
    // String table: size, then the long name.
    let long = b"?method_FUN_140001234@@YAXXZ\0";
    data[0x156..0x15a].copy_from_slice(&(4 + long.len() as u32).to_le_bytes());
    data[0x15a..0x15a + long.len()].copy_from_slice(long);
    data
}

#[test]
fn sections_symbols_and_relocs_parse() {
    let obj = ObjectFile::from_bytes(&fixture()).expect("parse the fixture");
    assert_eq!(obj.sections.len(), 1);
    assert_eq!(obj.sections[0].name, ".text");
    assert_eq!(
        obj.sections[0].relocs,
        vec![Reloc {
            offset: 4,
            symbol: 1,
            kind: 4,
        }]
    );
    assert_eq!(obj.symbols.len(), 3);
    assert_eq!(obj.symbols[0].as_ref().unwrap().name, "?fun1");
    assert_eq!(
        obj.symbols[1].as_ref().unwrap().name,
        "?method_FUN_140001234@@YAXXZ"
    );
}

#[test]
fn functions_are_found_by_decorated_name_or_address() {
    let obj = ObjectFile::from_bytes(&fixture()).expect("parse the fixture");
    assert_eq!(obj.functions(), vec![(0, 0), (1, 0)]);
    assert_eq!(obj.function(0x1400_9999, ""), None);
    assert_eq!(obj.function(0x1400_01234, ""), Some((1, 0)));
    assert_eq!(obj.function(0, "?fun1"), Some((0, 0)));
}

#[test]
fn code_stops_at_the_next_function_without_padding() {
    let obj = ObjectFile::from_bytes(&fixture()).expect("parse the fixture");
    assert_eq!(obj.code_of(0, 0), vec![0x90, 0x90]);
    assert_eq!(obj.code_of(1, 0), vec![0xc3]);
}

#[test]
fn names_give_up_their_game_addresses() {
    assert_eq!(
        address_of_name("?method_FUN_140001234@@YAXXZ"),
        Some(0x1400_01234)
    );
    assert_eq!(address_of_name("DAT_141aabbcc"), Some(0x141a_abbcc));
    assert_eq!(address_of_name("PTR_1420c20c8"), Some(0x1420_c20c8));
    assert_eq!(address_of_name("?plain@@YAXXZ"), None);
    assert_eq!(address_of_name("FUN_150001234"), None);
}

#[test]
fn truncated_objects_are_an_error() {
    assert!(ObjectFile::from_bytes(&[0u8; 10]).is_err());
}

#[test]
fn index_handles_static_functions_and_inline_jump_tables() {
    // One code section:
    //   0..4: static function `helper` (followed by 0x90, 0x90 padding)
    //   4..12: inline switch jump table `$LN9` with two ADDR32NB relocs (offsets 4 and 8)
    let reloc0 = Reloc {
        offset: 4,
        symbol: 2,
        kind: 3,
    };
    let reloc1 = Reloc {
        offset: 8,
        symbol: 2,
        kind: 3,
    };
    // Verify `Reloc: Copy`.
    let reloc0_copy = reloc0;
    let obj = ObjectFile::new(
        vec![Section {
            name: ".text".to_string(),
            data: vec![0xc3, 0x90, 0x90, 0x90, 0, 0, 0, 0, 1, 0, 0, 0],
            flags: CODE,
            relocs: vec![reloc0_copy, reloc1],
        }],
        vec![
            Some(Symbol {
                name: "helper".to_string(),
                value: 0,
                section: 1,
                kind: 0x20,
                storage: 3,
            }),
            Some(Symbol {
                name: "$LN9".to_string(),
                value: 4,
                section: 1,
                kind: 0,
                storage: 3,
            }),
            Some(Symbol {
                name: "$LN2".to_string(),
                value: 0,
                section: 1,
                kind: 0,
                storage: 3,
            }),
        ],
    );
    assert_eq!(obj.function_by_symbol("helper"), Some((0, 0)));
    assert_eq!(obj.function_by_symbol(""), None);
    assert_eq!(obj.function_by_symbol("$LN9"), None);
    let jtabs = obj.section_jump_tables(0);
    assert_eq!(jtabs.get(&1), Some(&(4, vec![0, 1])));
    assert_eq!(obj.code_of_any(0, 0), vec![0xc3]);
}

#[test]
fn coff_writer_round_trips_orig_function_with_external_relocs() {
    use crate::engines::binary::orig_image::OrigImage;
    use rebyte_core::project::DEFAULT_X64_IMAGE_BASE as IMAGE_BASE;

    let mut pe = vec![0u8; 0x600];
    pe[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    pe[0x86..0x88].copy_from_slice(&2u16.to_le_bytes());
    pe[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    let sec = |data: &mut Vec<u8>, at: usize, rva: u32, raw: u32, flags: u32| {
        data[at + 8..at + 12].copy_from_slice(&0x100u32.to_le_bytes());
        data[at + 12..at + 16].copy_from_slice(&rva.to_le_bytes());
        data[at + 16..at + 20].copy_from_slice(&0x100u32.to_le_bytes());
        data[at + 20..at + 24].copy_from_slice(&raw.to_le_bytes());
        data[at + 36..at + 40].copy_from_slice(&flags.to_le_bytes());
    };
    sec(&mut pe, 0x80 + 24 + 0xf0, 0x1000, 0x400, 0x6000_0020);
    sec(&mut pe, 0x80 + 24 + 0xf0 + 40, 0x2000, 0x500, 0x4000_0040);

    // At 0x1000: call +0x7b (-> 0x1080); lea rax, [rip + disp -> 0x2010]; ret.
    let mut fn_code = vec![0xe8, 0x7b, 0x00, 0x00, 0x00];
    let lea_disp = ((IMAGE_BASE + 0x2010) as i64 - (IMAGE_BASE + 0x1000 + 12) as i64) as i32;
    fn_code.extend_from_slice(&[0x48, 0x8d, 0x05]);
    fn_code.extend_from_slice(&lea_disp.to_le_bytes());
    fn_code.push(0xc3);
    pe[0x400..0x400 + fn_code.len()].copy_from_slice(&fn_code);

    let orig = OrigImage::from_bytes(pe).expect("parse synthetic pe");
    let sym_name = "?FUN_140001000@Example@@QEAAXXZ";
    let coff_bytes = build_orig_function_coff(&orig, IMAGE_BASE + 0x1000, fn_code.len(), sym_name);
    let parsed = ObjectFile::from_bytes(&coff_bytes).expect("round-trip parse coff");
    assert_eq!(parsed.sections.len(), 1);
    assert_eq!(parsed.sections[0].name, ".text");
    assert_eq!(parsed.sections[0].data.len(), fn_code.len());
    // External call target and RIP-relative displacement bytes must be zeroed for relocation.
    assert_eq!(&parsed.sections[0].data[1..5], &[0, 0, 0, 0]);
    assert_eq!(&parsed.sections[0].data[8..12], &[0, 0, 0, 0]);
    assert_eq!(parsed.function(IMAGE_BASE + 0x1000, sym_name), Some((0, 0)));
    assert_eq!(parsed.sections[0].relocs.len(), 2);

    let reloc_syms: Vec<&str> = parsed.sections[0]
        .relocs
        .iter()
        .map(|r| {
            parsed.symbols[r.symbol as usize]
                .as_ref()
                .unwrap()
                .name
                .as_str()
        })
        .collect();
    assert_eq!(reloc_syms, vec!["FUN_140001080", "DAT_140002010"]);
}

fn object_with(defined: &[&str], referenced: &[&str]) -> ObjectFile {
    let mut symbols = Vec::new();
    for name in referenced {
        symbols.push(Some(Symbol {
            name: name.to_string(),
            value: 0,
            section: 0,
            kind: 0x20,
            storage: 2,
        }));
    }
    for name in defined {
        symbols.push(Some(Symbol {
            name: name.to_string(),
            value: 0,
            section: 1,
            kind: 0x20,
            storage: 2,
        }));
    }
    ObjectFile::new(
        vec![Section {
            name: ".text$mn".to_string(),
            data: vec![0xc3],
            flags: CODE,
            relocs: Vec::new(),
        }],
        symbols,
    )
}

#[test]
fn an_override_of_a_base_class_virtual_is_not_an_overload_clash() {
    let derived = "?FUN_140e6ea90@ShipEPE@@UEAAHXZ";
    let base_a = "?FUN_140e6ea90@ShipBase@@UEAAHXZ";
    let base_b = "?FUN_140e6ea90@EntityBase@@UEAAHXZ";
    let object = object_with(&[derived], &[base_a, base_b]);
    assert!(object.conflicting_fun_overloads().is_empty());
}

#[test]
fn a_free_definition_beside_a_member_declaration_still_clashes() {
    let free = "?FUN_140d87540@@YAPEADPEAX@Z";
    let member = "?FUN_140d87540@TankOrCar@@UEAAPEAXXZ";
    let other_signature = "?FUN_140d87540@TankOrCar@@UEAAPEAXH@Z";
    for (defined, referenced) in [(free, member), (member, free), (member, other_signature)] {
        let object = object_with(&[defined], &[referenced]);
        assert_eq!(
            object.conflicting_fun_overloads().len(),
            1,
            "{defined} beside {referenced}"
        );
    }
}

#[test]
fn class_scope_reads_the_class_of_a_decorated_name() {
    assert_eq!(class_scope("?FUN_140e6ea90@ShipEPE@@UEAAHXZ"), "ShipEPE");
    assert_eq!(
        class_scope("?FUN_140e6ea90@Inner@Outer@@UEAAHXZ"),
        "Inner@Outer"
    );
    assert_eq!(class_scope("?FUN_14029bf40@@YAXPEAX@Z"), "");
    assert_eq!(class_scope("FUN_14029bf40"), "");
}

#[test]
fn a_method_and_its_adjustor_thunk_are_not_an_overload_clash() {
    let method = "?FUN_140e6ea90@ShipEPE@@UEAAHXZ";
    let thunk = "?FUN_140e6ea90@ShipEPE@@WDA@EAAHXZ";
    assert!(is_adjustor_thunk(thunk));
    assert!(!is_adjustor_thunk(method));
    assert!(!is_adjustor_thunk("?FUN_14029bf40@@YAXPEAX@Z"));
    let object = object_with(&[method, thunk], &[]);
    assert!(object.conflicting_fun_overloads().is_empty());
}
