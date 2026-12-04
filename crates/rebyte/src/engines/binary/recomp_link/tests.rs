use super::*;
use crate::engines::binary::object_file::{Reloc, Section, Symbol};
use rebyte_core::project::DEFAULT_X64_IMAGE_BASE as IMAGE_BASE;

fn image_with(code: &[u8]) -> OrigImage {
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
    OrigImage::from_bytes(data).expect("parse the fixture")
}

fn object_with(code: &[u8], target: &str) -> ObjectFile {
    let mut data = vec![0u8; 0x200];
    data[0..2].copy_from_slice(&0x8664u16.to_le_bytes());
    data[2..4].copy_from_slice(&1u16.to_le_bytes());
    data[8..12].copy_from_slice(&0x120u32.to_le_bytes());
    data[12..16].copy_from_slice(&2u32.to_le_bytes());
    data[20..28].copy_from_slice(b".text\0\0\0");
    data[36..40].copy_from_slice(&(code.len() as u32).to_le_bytes());
    data[40..44].copy_from_slice(&0x100u32.to_le_bytes());
    data[44..48].copy_from_slice(&0x80u32.to_le_bytes());
    data[52..54].copy_from_slice(&1u16.to_le_bytes());
    data[56..60].copy_from_slice(&0x6000_0020u32.to_le_bytes());
    data[0x80..0x84].copy_from_slice(&1u32.to_le_bytes());
    data[0x84..0x88].copy_from_slice(&1u32.to_le_bytes());
    data[0x88..0x8a].copy_from_slice(&4u16.to_le_bytes());
    data[0x100..0x100 + code.len()].copy_from_slice(code);
    data[0x120..0x128].copy_from_slice(b"?fun1\0\0\0");
    data[0x12c..0x12e].copy_from_slice(&1i16.to_le_bytes());
    data[0x12e..0x130].copy_from_slice(&0x20u16.to_le_bytes());
    data[0x130] = 2;
    data[0x132..0x136].copy_from_slice(&0u32.to_le_bytes());
    data[0x136..0x13a].copy_from_slice(&4u32.to_le_bytes());
    let name = format!("{target}\0");
    data[0x144..0x148].copy_from_slice(&(4 + name.len() as u32).to_le_bytes());
    data[0x148..0x148 + name.len()].copy_from_slice(name.as_bytes());
    ObjectFile::from_bytes(&data).expect("parse the fixture")
}

#[test]
fn sections_land_at_scratch_relocated() {
    let game = image_with(&[0xc3]);
    let coff = object_with(&[0xe8, 0, 0, 0, 0, 0xc3], "DAT_140001000");
    let linked = link(
        &coff,
        &game,
        (0, 0),
        &HashMap::new(),
        &[],
        &NoVftables,
        &HashMap::new(),
    )
    .expect("link");
    assert_eq!(linked.entry, SCRATCH);
    assert_eq!(linked.blobs.len(), 1);
    assert_eq!(linked.blobs[0].0, SCRATCH);
    let placed = &linked.blobs[0].1;
    let value = 0x140001000i64 - (SCRATCH + 5) as i64;
    assert_eq!(&placed[1..5], &(value as i32).to_le_bytes());
    assert_eq!(placed[0], 0xe8);
    assert_eq!(linked.code, vec![(SCRATCH, SCRATCH + 6)]);
    assert!(linked.notes.is_empty());
}

#[test]
fn image_base_resolves_to_game_image_base() {
    let game = image_with(&[0xc3]);
    let coff = object_with(&[0x48, 0x8d, 0x0d, 0, 0, 0, 0, 0xc3], "__ImageBase");
    // Patch the single reloc offset from 1 to 3 for `lea rcx, [rip + disp32]`.
    let mut coff = coff;
    coff.sections[0].relocs[0].offset = 3;
    let linked = link(
        &coff,
        &game,
        (0, 0),
        &HashMap::new(),
        &[],
        &NoVftables,
        &HashMap::new(),
    )
    .expect("link");
    let placed = &linked.blobs[0].1;
    let value = IMAGE_BASE as i64 - (SCRATCH + 7) as i64;
    assert_eq!(&placed[3..7], &(value as i32).to_le_bytes());
    assert!(linked.notes.is_empty());
}

#[test]
fn names_without_addresses_get_stand_ins() {
    let game = image_with(&[0xc3]);
    let coff = object_with(&[0xe8, 0, 0, 0, 0, 0xc3], "SomeHelper");
    let linked = link(
        &coff,
        &game,
        (0, 0),
        &HashMap::new(),
        &[],
        &NoVftables,
        &HashMap::new(),
    )
    .expect("link");
    let value = FAKE as i64 - (SCRATCH + 5) as i64;
    assert_eq!(&linked.blobs[0].1[1..5], &(value as i32).to_le_bytes());
    assert_eq!(linked.notes.len(), 1);
    assert!(linked.notes[0].contains("SomeHelper"));
}

#[test]
fn overrides_win_over_names() {
    let game = image_with(&[0xc3]);
    let coff = object_with(&[0xe8, 0, 0, 0, 0, 0xc3], "DAT_140001000");
    let symbols = HashMap::from([("DAT_140001000".to_string(), 0x1400_00500u64)]);
    let linked = link(
        &coff,
        &game,
        (0, 0),
        &symbols,
        &[],
        &NoVftables,
        &HashMap::new(),
    )
    .expect("link");
    let value = 0x140000500i64 - (SCRATCH + 5) as i64;
    assert_eq!(&linked.blobs[0].1[1..5], &(value as i32).to_le_bytes());
}

#[test]
fn unreachable_relocations_are_an_error() {
    let game = image_with(&[0xc3]);
    // A rel32 to the far arena cannot reach.
    let coff = object_with(&[0xe8, 0, 0, 0, 0, 0xc3], "DAT_140001000");
    let symbols = HashMap::from([("DAT_140001000".to_string(), 0x2000_0000_0000u64)]);
    let error = link(
        &coff,
        &game,
        (0, 0),
        &symbols,
        &[],
        &NoVftables,
        &HashMap::new(),
    )
    .unwrap_err();
    assert!(error.to_string().contains("out of reach"), "{error}");
}

#[test]
fn multi_wave_placement_is_deterministic_bfs_order() {
    let game = image_with(&[0xc3]);
    // Wave 0: sec 0 calls sec 1 then sec 2.
    // Wave 1: sec 1 calls sec 3; sec 2 calls sec 4.
    // Wave 2: sec 3 and sec 4 are leaves of distinct lengths so any reorder changes addresses.
    let call_two = vec![0xe8, 0, 0, 0, 0, 0xe8, 0, 0, 0, 0, 0xc3];
    let call_one = vec![0xe8, 0, 0, 0, 0, 0xc3];
    let coff = ObjectFile::new(
        vec![
            Section {
                name: ".text$0".to_string(),
                data: call_two,
                flags: CODE,
                relocs: vec![
                    Reloc {
                        offset: 1,
                        symbol: 1,
                        kind: 4,
                    },
                    Reloc {
                        offset: 6,
                        symbol: 2,
                        kind: 4,
                    },
                ],
            },
            Section {
                name: ".text$1".to_string(),
                data: call_one,
                flags: CODE,
                relocs: vec![Reloc {
                    offset: 1,
                    symbol: 3,
                    kind: 4,
                }],
            },
            Section {
                name: ".text$2".to_string(),
                data: vec![0x90, 0xe8, 0, 0, 0, 0, 0xc3],
                flags: CODE,
                relocs: vec![Reloc {
                    offset: 2,
                    symbol: 4,
                    kind: 4,
                }],
            },
            Section {
                name: ".text$3".to_string(),
                data: vec![0x90; 0x20],
                flags: CODE,
                relocs: Vec::new(),
            },
            Section {
                name: ".text$4".to_string(),
                data: vec![0xc3; 0x30],
                flags: CODE,
                relocs: Vec::new(),
            },
        ],
        (0..5)
            .map(|idx| {
                Some(Symbol {
                    name: format!("helper_{idx}"),
                    value: 0,
                    section: (idx + 1) as i16,
                    kind: 0x20,
                    storage: 2,
                })
            })
            .collect(),
    );

    let first = link(
        &coff,
        &game,
        (0, 0),
        &HashMap::new(),
        &[],
        &NoVftables,
        &HashMap::new(),
    )
    .expect("first link");
    // Expected aligned sizes: (len + 31) & !15 -> 0x20, 0x20, 0x20, 0x30, 0x40.
    let expected_bases = [
        SCRATCH,
        SCRATCH + 0x20,
        SCRATCH + 0x40,
        SCRATCH + 0x60,
        SCRATCH + 0x90,
    ];
    for (idx, &expected) in expected_bases.iter().enumerate() {
        assert_eq!(first.section_bases[&idx], expected, "section {idx}");
        assert_eq!(first.blobs[idx].0, expected, "blob {idx}");
        assert_eq!(first.code[idx].0, expected, "code {idx}");
    }
    for _ in 0..8 {
        let again = link(
            &coff,
            &game,
            (0, 0),
            &HashMap::new(),
            &[],
            &NoVftables,
            &HashMap::new(),
        )
        .expect("repeat link");
        assert_eq!(again.blobs, first.blobs);
        assert_eq!(again.code, first.code);
        assert_eq!(again.section_bases, first.section_bases);
    }
}

#[test]
fn scratch_window_overflow_is_a_placement_error() {
    let game = image_with(&[0xc3]);
    let half_plus = (SCRATCH_SIZE as usize / 2) + 0x1000;
    let mut entry_code = vec![0x90u8; half_plus];
    entry_code[0] = 0xe8;
    entry_code[1..5].copy_from_slice(&[0; 4]);
    let coff = ObjectFile::new(
        vec![
            Section {
                name: ".text$0".to_string(),
                data: entry_code,
                flags: CODE,
                relocs: vec![Reloc {
                    offset: 1,
                    symbol: 1,
                    kind: 4,
                }],
            },
            Section {
                name: ".text$1".to_string(),
                data: vec![0xc3u8; half_plus],
                flags: CODE,
                relocs: Vec::new(),
            },
        ],
        vec![
            Some(Symbol {
                name: "entry".to_string(),
                value: 0,
                section: 1,
                kind: 0x20,
                storage: 2,
            }),
            Some(Symbol {
                name: "big_callee".to_string(),
                value: 0,
                section: 2,
                kind: 0x20,
                storage: 2,
            }),
        ],
    );
    let err = link(
        &coff,
        &game,
        (0, 0),
        &HashMap::new(),
        &[],
        &NoVftables,
        &HashMap::new(),
    )
    .unwrap_err();
    assert!(err.to_string().contains("SCRATCH window"), "{err}");
}
