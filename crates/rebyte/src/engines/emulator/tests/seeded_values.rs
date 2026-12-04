use super::super::seeded_values::*;
use crate::engines::binary::signature::SlotKind;

#[test]
fn the_generator_is_deterministic() {
    let (mut a, mut b) = (Rng::new(12345), Rng::new(12345));
    assert_eq!(
        (0..100).map(|_| a.next_u64()).collect::<Vec<_>>(),
        (0..100).map(|_| b.next_u64()).collect::<Vec<_>>()
    );
    assert_ne!(Rng::new(1).next_u64(), Rng::new(2).next_u64());
}

#[test]
fn below_stays_in_range() {
    let mut rng = Rng::new(7);
    for _ in 0..1000 {
        assert!(rng.below(1 << 14) < 1 << 14);
        assert!(rng.below(1) == 0);
    }
}

fn filled_page(values: &ValueSource, address: u64) -> Vec<u8> {
    let mut page = vec![0u8; 4096];
    values.fill_slice(address, &mut page);
    page
}

#[test]
fn pages_are_deterministic_per_seed_and_address() {
    let values = ValueSource::new(9);
    assert_eq!(filled_page(&values, 0x2000).len(), 4096);
    assert_eq!(
        filled_page(&values, 0x2000),
        filled_page(&ValueSource::new(9), 0x2000)
    );
    assert_ne!(
        filled_page(&values, 0x2000),
        filled_page(&ValueSource::new(9), 0x3000)
    );
    assert_ne!(
        filled_page(&values, 0x2000),
        filled_page(&ValueSource::new(10), 0x2000)
    );
}

#[test]
fn pointers_point_into_the_arena() {
    let values = ValueSource::new(3);
    let mut rng = Rng::new(3);
    for _ in 0..100 {
        let pointer = values.pointer(&mut rng);
        assert!((ARENA..ARENA + (1 << 30)).contains(&pointer));
        assert!([0, 0x10, 0x40].contains(&(pointer & 0xffff)));
    }
}

#[test]
fn compared_addresses_are_handed_out_as_64_bit_values_only() {
    let plain = ValueSource::new(5);
    let mut values = ValueSource::new(5);
    values.extra_pointers = vec![0x1_4200_0010, 0x1_4200_0020];
    let mut rng = Rng::new(5);
    let draws: Vec<u64> = (0..4000)
        .map(|_| values.typed(&mut rng, SlotKind::Int, 64))
        .collect();
    let named = draws
        .iter()
        .filter(|value| values.extra_pointers.contains(value))
        .count();
    assert!((450..750).contains(&named), "{named} of 4000");
    for address in &values.extra_pointers {
        assert!(draws.contains(address));
    }
    // Memory and narrower values are seeded as without them.
    assert_eq!(filled_page(&values, 0x2000), filled_page(&plain, 0x2000));
    let (mut with, mut without) = (Rng::new(8), Rng::new(8));
    for _ in 0..100 {
        assert_eq!(
            values.typed(&mut with, SlotKind::Int, 32),
            plain.typed(&mut without, SlotKind::Int, 32)
        );
    }
}

#[test]
fn a_function_that_compares_no_address_keeps_its_stream() {
    // The arena pointers and small values of before, in the same order: no extra draw.
    let values = ValueSource::new(11);
    let (mut a, mut b) = (Rng::new(4), Rng::new(4));
    for _ in 0..200 {
        let value = values.typed(&mut a, SlotKind::Int, 64);
        let expected = if b.chance(0.85) {
            values.pointer(&mut b)
        } else {
            *b.pick(&[0, 1, 8])
        };
        assert_eq!(value, expected);
    }
}

#[test]
fn signed_results_are_drawn_only_where_a_sign_is_tested() {
    let plain = ValueSource::new(6);
    let (mut drawn, mut untouched) = (Rng::new(9), Rng::new(9));
    for _ in 0..100 {
        assert_eq!(plain.signed_result(&mut drawn), None);
    }
    assert_eq!(drawn.next_u64(), untouched.next_u64());

    let mut values = ValueSource::new(6);
    values.signed_results = true;
    let mut rng = Rng::new(9);
    let draws: Vec<Option<u64>> = (0..3000).map(|_| values.signed_result(&mut rng)).collect();
    for value in [u64::MAX, 0, 1] {
        let count = draws.iter().filter(|draw| **draw == Some(value)).count();
        assert!((200..400).contains(&count), "{value:#x}: {count} of 3000");
    }
    let kept = draws.iter().filter(|draw| draw.is_none()).count();
    assert!((1950..2250).contains(&kept), "{kept} of 3000");
}

#[test]
fn typed_values_fit_their_shape() {
    let values = ValueSource::new(5);
    let mut rng = Rng::new(5);
    for _ in 0..200 {
        assert!(values.typed(&mut rng, SlotKind::Int, 8) < 1 << 8);
        assert!(values.typed(&mut rng, SlotKind::Int, 32) < 1 << 32);
        let narrow = values.typed(&mut rng, SlotKind::Float, 32);
        assert!(narrow < 1 << 32);
    }
    let mut wide = 0;
    for _ in 0..200 {
        wide |= values.typed(&mut rng, SlotKind::Int, 64);
    }
    assert!(wide >= 1 << 32);
}

#[test]
fn float_bits_and_nan_match_the_emulator() {
    assert_eq!(float_bits(1.0, 32), 0x3f80_0000);
    assert_eq!(float_bits(1.0, 64), 0x3ff0_0000_0000_0000);
    assert!(is_nan(0x7fc0_0000, 32));
    assert!(is_nan(f64::NAN.to_bits(), 64));
    assert!(!is_nan(0x3f80_0000, 32));
    assert!(!is_nan(f64::INFINITY.to_bits(), 64));
}

#[test]
fn fill_slice_matches_page_prefix_and_reset_seed_keeps_extras() {
    let mut values = ValueSource::new(11);
    values.extra_ints = vec![42, 43];
    values.extra_floats = vec![1.5, 2.5];
    let full = filled_page(&values, 0x4000);
    let mut prefix = [0u8; 0x400];
    values.fill_slice(0x4000, &mut prefix);
    assert_eq!(&prefix[..], &full[..0x400]);

    values.reset_seed(22);
    assert_eq!(values.extra_ints, vec![42, 43]);
    assert_eq!(values.extra_floats, vec![1.5, 2.5]);
    let mut expected = ValueSource::new(22);
    expected.extra_ints = vec![42, 43];
    expected.extra_floats = vec![1.5, 2.5];
    assert_eq!(filled_page(&values, 0x4000), filled_page(&expected, 0x4000));
}

#[test]
fn counts_are_seeded_only_where_references_are_counted() {
    use crate::engines::emulator::seeded_values::ARENA;
    let plain = ValueSource::new(6);
    let mut counted = ValueSource::new(6);
    counted.counted_objects = true;
    let (mut words, mut counts, mut changed_elsewhere) = (0u32, 0u32, 0u32);
    for block in 0..4000u64 {
        let base = ARENA + (block << 16);
        for offset in [0x00u64, 0x10, 0x40] {
            let before = plain.slot_at(base + offset);
            let after = counted.slot_at(base + offset);
            words += 1;
            if after != before {
                // Only the low half changes, to a count, and never where a pointer or zeros stood.
                assert_eq!(after[4..], before[4..]);
                let low = u32::from_le_bytes(after[..4].try_into().unwrap());
                assert!((1..=3).contains(&low), "{low}");
                let old = u64::from_le_bytes(before);
                assert!(
                    old != 0 && !(ARENA..ARENA + (1 << 31)).contains(&old),
                    "{old:#x}"
                );
                counts += 1;
            }
        }
        for offset in [0x08u64, 0x18, 0x20, 0x28, 0x30, 0x48, 0x100, 0x1238] {
            let same = plain.slot_at(base + offset) == counted.slot_at(base + offset);
            changed_elsewhere += u32::from(!same);
        }
    }
    assert_eq!(changed_elsewhere, 0);
    assert!(
        counts * 10 > words,
        "{counts} of {words} object words hold a count"
    );
}
