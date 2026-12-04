use super::*;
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

fn object_with(code: &[u8], target: &str, kind: u16) -> ObjectFile {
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
    data[0x88..0x8a].copy_from_slice(&kind.to_le_bytes());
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

const ADDRESS: u64 = IMAGE_BASE + 0x1000;

#[test]
fn identical_ignores_relocation_fields() {
    // call rel32; ret — the call resolves to ADDRESS + 5 on both sides.
    let game = image_with(&[0xe8, 0, 0, 0, 0, 0xc3]);
    let target = format!("DAT_{:x}", ADDRESS + 5);
    let coff = object_with(&[0xe8, 0, 0, 0, 0, 0xc3], &target, 4);
    let compared = compare(&game, &coff, 0, 0, ADDRESS, 6);
    assert!(compared.identical, "{compared:?}");
    assert_eq!((compared.same, compared.bytes), (6, 6));
}

#[test]
fn a_wrong_byte_is_not_identical() {
    let game = image_with(&[0xe8, 0, 0, 0, 0, 0xc3]);
    let target = format!("DAT_{:x}", ADDRESS + 5);
    let coff = object_with(&[0xe8, 0, 0, 0, 0, 0x90], &target, 4);
    let compared = compare(&game, &coff, 0, 0, ADDRESS, 6);
    assert!(!compared.identical);
    assert_eq!((compared.same, compared.bytes), (5, 6));
}

#[test]
fn a_reference_to_the_wrong_address_counts() {
    let game = image_with(&[0xe8, 0, 0, 0, 0, 0xc3]);
    let coff = object_with(&[0xe8, 0, 0, 0, 0, 0xc3], "DAT_140009999", 4);
    let compared = compare(&game, &coff, 0, 0, ADDRESS, 6);
    assert!(!compared.identical);
    assert_eq!(compared.wrong_references, 1);
    assert_eq!(compared.notes.len(), 1);
}

#[test]
fn truncated_relocation_after_cc_strip_does_not_panic() {
    let game = image_with(&[0xe8, 0, 0, 0, 0xcc]);
    // Reloc at offset 1 has width 4, but code_of strips the trailing 0xcc leaving len 4 (at+4 = 5 > 4).
    let coff = object_with(&[0xe8, 0, 0, 0, 0xcc], "DAT_140001005", 4);
    let compared = compare(&game, &coff, 0, 0, ADDRESS, 5);
    assert!(!compared.identical);
    assert_eq!(compared.wrong_references, 1);
}
