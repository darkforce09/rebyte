use super::*;

fn symbol(rva: u32, kind: SymbolKind, mangled: &str) -> Symbol {
    Symbol {
        rva,
        size: 0x10,
        kind,
        module: "ncolor.obj".to_string(),
        mangled: mangled.to_string(),
    }
}

fn index() -> SymbolIndex {
    SymbolIndex::new(vec![
        symbol(0x2aa18, SymbolKind::Function, "?NColor@@YAXPEAUtagFUNC@@@Z"),
        symbol(
            0x1c61b8,
            SymbolKind::Function,
            "?ColorStackElements@StackPack@@QEAAXXZ",
        ),
        symbol(
            0x1c6788,
            SymbolKind::Function,
            "?colorElemental@StackPack@@AEAAXXZ",
        ),
        symbol(0x831d40, SymbolKind::Data, "?RegName@@3PAPEBDA"),
    ])
}

#[test]
fn qualified_names_come_from_plain_decorations_only() {
    assert_eq!(
        qualified_name("?NColor@@YAXPEAUtagFUNC@@@Z").as_deref(),
        Some("NColor")
    );
    assert_eq!(
        qualified_name("?ColorStackElements@StackPack@@QEAAXXZ").as_deref(),
        Some("StackPack::ColorStackElements")
    );
    assert_eq!(qualified_name("??0RLightReflector@@QEAA@XZ"), None);
    assert_eq!(qualified_name("memcpy"), None);
}

#[test]
fn resolves_rvas_names_and_substrings() {
    let index = index();
    let base = 0x1_8000_0000;
    assert_eq!(index.resolve("2aa18", base).unwrap().0, 0x2aa18);
    assert_eq!(index.resolve("0x18002aa18", base).unwrap().0, 0x2aa18);
    assert_eq!(index.resolve("NColor", base).unwrap().0, 0x2aa18);
    assert_eq!(
        index
            .resolve("StackPack::ColorStackElements", base)
            .unwrap()
            .0,
        0x1c61b8
    );
    assert_eq!(index.resolve("colorElemental", base).unwrap().0, 0x1c6788);
    assert!(
        index.resolve("StackPack", base).is_err(),
        "ambiguous substring"
    );
    assert!(index.resolve("NoSuchThing", base).is_err());
}

#[test]
fn containing_finds_the_nearest_lower_symbol() {
    let index = index();
    assert_eq!(index.containing(0x2aa20).unwrap().rva, 0x2aa18);
    assert!(index.containing(0x100).is_none());
}

fn minimal_pe_with_rsds() -> Vec<u8> {
    let mut data = vec![0u8; 0x400];
    data[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    data[0x80..0x84].copy_from_slice(b"PE\0\0");
    data[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
    data[0x94..0x96].copy_from_slice(&240u16.to_le_bytes());
    let optional = 0x98;
    data[optional..optional + 2].copy_from_slice(&0x20bu16.to_le_bytes());
    data[optional + 24..optional + 32].copy_from_slice(&0x1_8000_0000u64.to_le_bytes());
    // Debug directory (index 6) at RVA 0x1000, one 28-byte entry.
    let dd = optional + 112 + 8 * 6;
    data[dd..dd + 4].copy_from_slice(&0x1000u32.to_le_bytes());
    data[dd + 4..dd + 8].copy_from_slice(&28u32.to_le_bytes());
    // One section: RVA 0x1000, raw 0x200, size 0x200.
    let section = optional + 240;
    data[section..section + 5].copy_from_slice(b".rdat");
    data[section + 8..section + 12].copy_from_slice(&0x200u32.to_le_bytes());
    data[section + 12..section + 16].copy_from_slice(&0x1000u32.to_le_bytes());
    data[section + 16..section + 20].copy_from_slice(&0x200u32.to_le_bytes());
    data[section + 20..section + 24].copy_from_slice(&0x200u32.to_le_bytes());
    // Debug entry: type 2 (CodeView), raw pointer 0x240.
    let entry = 0x200;
    data[entry + 12..entry + 16].copy_from_slice(&2u32.to_le_bytes());
    data[entry + 24..entry + 28].copy_from_slice(&0x240u32.to_le_bytes());
    let rsds = 0x240;
    data[rsds..rsds + 4].copy_from_slice(b"RSDS");
    data[rsds + 4..rsds + 8].copy_from_slice(&0x1B2D_C36Du32.to_le_bytes());
    data[rsds + 8..rsds + 10].copy_from_slice(&0x0839u16.to_le_bytes());
    data[rsds + 10..rsds + 12].copy_from_slice(&0x957Cu16.to_le_bytes());
    data[rsds + 12..rsds + 20].copy_from_slice(&[0xEF, 0x56, 0x86, 0xBA, 0x3F, 0xB7, 0x02, 0x37]);
    data[rsds + 20..rsds + 24].copy_from_slice(&1u32.to_le_bytes());
    data[rsds + 24..rsds + 30].copy_from_slice(b"c2.pdb");
    data
}

#[test]
fn reads_the_codeview_identity() {
    let identity = pe::debug_identity(&minimal_pe_with_rsds()).unwrap();
    assert_eq!(identity.guid, crate::engines::c2trace::layout::PDB_GUID);
    assert_eq!(identity.age, 1);
    assert_eq!(identity.pdb_path, "c2.pdb");
    assert_eq!(identity.key(), "1B2DC36D0839957CEF5686BA3FB702371");
    assert_eq!(
        fetch::symbol_url(&identity, "c2.pdb"),
        "https://msdl.microsoft.com/download/symbols/c2.pdb/1B2DC36D0839957CEF5686BA3FB702371/c2.pdb"
    );
}
