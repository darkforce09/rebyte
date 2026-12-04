use super::*;
use rebyte_core::project::DEFAULT_X64_IMAGE_BASE as IMAGE_BASE;

fn fixture() -> OrigImage {
    OrigImage::from_bytes(fixture_bytes()).expect("parse the fixture")
}

fn fixture_bytes() -> Vec<u8> {
    // A minimal 64-bit image: one read-only executable section at .text, one writable at .data.
    let mut data = vec![0u8; 0x600];
    data[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    data[0x86..0x88].copy_from_slice(&2u16.to_le_bytes());
    data[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    let mut section = |at: usize, rva: u32, raw: u32, flags: u32| {
        data[at + 8..at + 12].copy_from_slice(&0x100u32.to_le_bytes());
        data[at + 12..at + 16].copy_from_slice(&rva.to_le_bytes());
        data[at + 16..at + 20].copy_from_slice(&0x100u32.to_le_bytes());
        data[at + 20..at + 24].copy_from_slice(&raw.to_le_bytes());
        data[at + 36..at + 40].copy_from_slice(&flags.to_le_bytes());
    };
    section(0x80 + 24 + 0xf0, 0x1000, 0x400, 0x6000_0020);
    section(0x80 + 24 + 0xf0 + 40, 0x2000, 0x500, 0xc000_0040);
    data[0x400..0x404].copy_from_slice(b"RO..");
    data[0x4fc..0x500].copy_from_slice(b"TAIL");
    data[0x500..0x504].copy_from_slice(b"RW..");
    data
}

#[test]
fn a_constant_is_what_neither_the_program_nor_the_loader_writes() {
    let mut data = fixture_bytes();
    let put = |data: &mut Vec<u8>, at: usize, value: u32| {
        data[at..at + 4].copy_from_slice(&value.to_le_bytes());
    };
    // A PE32+ optional header (at 0x98) with sixteen data directories.
    data[0x98..0x9a].copy_from_slice(&0x20bu16.to_le_bytes());
    put(&mut data, 0x98 + 108, 16);
    // Directory 5, the relocation table: one block for the page at 0x1000 that names the
    // cell at 0x1010 and pads itself.
    put(&mut data, 0x98 + 112 + 8 * 5, 0x1040);
    put(&mut data, 0x98 + 112 + 8 * 5 + 4, 12);
    put(&mut data, 0x440, 0x1000);
    put(&mut data, 0x444, 12);
    data[0x448..0x44a].copy_from_slice(&0xa010u16.to_le_bytes());
    // Directory 12, the imported addresses: sixteen bytes at 0x1080.
    put(&mut data, 0x98 + 112 + 8 * 12, 0x1080);
    put(&mut data, 0x98 + 112 + 8 * 12 + 4, 0x10);
    let image = OrigImage::from_bytes_with_base(data, IMAGE_BASE).expect("parse the fixture");
    let at = |rva: u64| image.constant_u32(IMAGE_BASE + rva);

    assert_eq!(at(0x1000), Some(u32::from_le_bytes(*b"RO..")));
    // The writable section, and where the file holds nothing.
    assert_eq!(at(0x2000), None);
    assert_eq!(at(0x9000), None);
    assert_eq!(at(0x10fe), None);
    // The relocated cell is eight bytes; four bytes that touch it are no constant.
    assert_eq!(at(0x100c), Some(0));
    assert_eq!(at(0x100d), None);
    assert_eq!(at(0x1010), None);
    assert_eq!(at(0x1017), None);
    assert_eq!(at(0x1018), Some(0));
    // The same for the imported addresses.
    assert_eq!(at(0x107c), Some(0));
    assert_eq!(at(0x107d), None);
    assert_eq!(at(0x108f), None);
    assert_eq!(at(0x1090), Some(0));
    // An image without those tables has nothing the loader writes.
    assert_eq!(fixture().constant_u32(IMAGE_BASE + 0x1010), Some(0));
}

#[test]
fn sections_come_out_of_the_headers() {
    let image = fixture();
    assert_eq!(image.sections.len(), 2);
    assert_eq!(
        image.sections[0],
        Section {
            start: IMAGE_BASE + 0x1000,
            size: 0x100,
            raw: 0x400,
            raw_size: 0x100,
            writable: false,
            executable: true,
        }
    );
    assert!(image.sections[1].writable);
    assert!(!image.sections[1].executable);
    assert_eq!(
        image.section_of(IMAGE_BASE + 0x1040).unwrap().start,
        IMAGE_BASE + 0x1000
    );
    assert!(image.section_of(IMAGE_BASE + 0x3000).is_none());
}

#[test]
fn id_is_monotonic_and_preserved_across_clone() {
    let a = fixture();
    let b = fixture();
    assert!(b.id() > a.id());
    assert_eq!(a.clone().id(), a.id());
}

#[test]
fn read_zeroes_what_the_file_does_not_hold() {
    let image = fixture();
    assert_eq!(image.read(IMAGE_BASE + 0x1000, 4), b"RO..");
    assert_eq!(image.read(IMAGE_BASE + 0x10e0, 16), vec![0u8; 16]);
    assert_eq!(image.read(IMAGE_BASE + 0x9000, 6), vec![0u8; 6]);
}

#[test]
fn slice_at_and_bytes_eq_match_read_including_zero_tails() {
    let image = fixture();
    assert_eq!(image.slice_at(IMAGE_BASE + 0x1000, 4), Some(&b"RO.."[..]));
    assert_eq!(image.slice_at(IMAGE_BASE + 0x10fc, 4), Some(&b"TAIL"[..]));
    assert_eq!(image.slice_at(IMAGE_BASE + 0x10fc, 8), None);
    assert_eq!(image.slice_at(IMAGE_BASE + 0x9000, 4), None);

    assert!(image.bytes_eq(IMAGE_BASE + 0x1000, b"RO.."));
    assert!(!image.bytes_eq(IMAGE_BASE + 0x1000, b"RO.!"));
    // Tail crossing raw section end is zero-padded just like `read`.
    assert!(image.bytes_eq(IMAGE_BASE + 0x10fc, b"TAIL\0\0\0\0"));
    assert!(!image.bytes_eq(IMAGE_BASE + 0x10fc, b"TAIL\0\0\0x"));
    // Unmapped addresses read as all zeros.
    assert!(image.bytes_eq(IMAGE_BASE + 0x9000, &[0; 8]));
    assert!(!image.bytes_eq(IMAGE_BASE + 0x9000, &[0, 0, 1]));
}

#[test]
fn find_readonly_skips_writable_sections_and_caches() {
    let image = fixture();
    assert_eq!(image.find_readonly(b"RO.."), Some(IMAGE_BASE + 0x1000));
    assert_eq!(image.find_readonly(b"RO.."), Some(IMAGE_BASE + 0x1000));
    assert_eq!(image.find_readonly(b"TAIL"), Some(IMAGE_BASE + 0x10fc));
    assert_eq!(image.find_readonly(b"RW.."), None);
    assert_eq!(image.find_readonly(b"missing"), None);
    assert_eq!(image.find_readonly(b"missing"), None);
    assert_eq!(image.find_readonly(b""), None);
}

#[test]
fn truncated_headers_are_an_error() {
    assert!(OrigImage::from_bytes(vec![0u8; 4]).is_err());
}
