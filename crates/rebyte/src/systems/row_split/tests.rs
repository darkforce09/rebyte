//! Unit tests for row block splitting.

use super::*;
use rebyte_core::project::DEFAULT_X64_IMAGE_BASE as IMAGE_BASE;

const BASE: u64 = IMAGE_BASE + 0x1000;
const NEIGHBOUR: u64 = BASE + 0x10;
const BLOCK: u64 = BASE + 0x40;

/// `mov rcx, [rcx+0x58]; test rcx, rcx; jne <target>; ret`: 14 bytes at `BASE`.
fn own_run(target: u64) -> Vec<u8> {
    let mut code = vec![0x48, 0x8b, 0x49, 0x58, 0x48, 0x85, 0xc9, 0x0f, 0x85];
    code.extend_from_slice(&((target as i64 - (BASE as i64 + 13)) as i32).to_le_bytes());
    code.push(0xc3);
    code
}

/// `mov rcx, [rcx+0x440]; test rcx, rcx; je +2; xor eax, eax; ret`: 15 bytes.
const BLOCK_CODE: [u8; 15] = [
    0x48, 0x8b, 0x89, 0x40, 0x04, 0x00, 0x00, 0x48, 0x85, 0xc9, 0x74, 0x02, 0x31, 0xc0, 0xc3,
];

/// A code section of padding with the given runs of code placed in it.
fn image_with(placed: &[(u64, &[u8])]) -> OrigImage {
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
    data[0x400..0x500].fill(PADDING);
    for (address, code) in placed {
        let from = 0x400 + (address - BASE) as usize;
        data[from..from + code.len()].copy_from_slice(code);
    }
    OrigImage::from_bytes(data).expect("parse the fixture")
}

/// The function at `BASE` with the block's bytes counted in, and its neighbour.
fn rows() -> RowExtents {
    RowExtents(BTreeMap::from([(BASE, 14 + 15), (NEIGHBOUR, 6)]))
}

/// `mov eax, 1; ret`.
const NEIGHBOUR_CODE: [u8; 6] = [0xb8, 0x01, 0x00, 0x00, 0x00, 0xc3];

fn refusal(image: &OrigImage, rows: &RowExtents) -> String {
    match plan(image, rows, BASE, 14 + 15).expect("a plan") {
        Outcome::Refused(why) => why,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn a_block_only_a_jump_leads_to_gets_its_own_run() {
    let image = image_with(&[
        (BASE, &own_run(BLOCK)),
        (NEIGHBOUR, &NEIGHBOUR_CODE),
        (BLOCK, &BLOCK_CODE),
    ]);
    assert_eq!(
        plan(&image, &rows(), BASE, 14 + 15).expect("a plan"),
        Outcome::Split(BlockSplit {
            own: 14,
            block: BLOCK,
            block_bytes: 15,
        })
    );
}

#[test]
fn a_row_that_ends_before_the_next_one_is_whole() {
    let image = image_with(&[(BASE, &own_run(BLOCK)), (NEIGHBOUR, &NEIGHBOUR_CODE)]);
    let rows = RowExtents(BTreeMap::from([(BASE, 14), (NEIGHBOUR, 6)]));
    assert_eq!(
        plan(&image, &rows, BASE, 14).expect("a plan"),
        Outcome::Whole
    );
    assert_eq!(
        plan(&image, &rows, NEIGHBOUR, 6).expect("a plan"),
        Outcome::Whole
    );
}

#[test]
fn a_jump_to_a_function_with_a_row_is_no_block() {
    let image = image_with(&[
        (BASE, &own_run(BLOCK)),
        (NEIGHBOUR, &NEIGHBOUR_CODE),
        (BLOCK, &BLOCK_CODE),
    ]);
    let mut rows = rows();
    rows.0.insert(BLOCK, 15);
    assert_eq!(
        refusal(&image, &rows),
        "no jump of it leads to code without a row"
    );
}

#[test]
fn a_block_that_jumps_back_is_part_of_the_function() {
    // `test rcx, rcx; je <BASE + 4>; xor eax, eax; nop; nop; nop; ret`: 15 bytes.
    let mut block = vec![0x48, 0x85, 0xc9, 0x0f, 0x84];
    block.extend_from_slice(&(((BASE + 4) as i64 - (BLOCK as i64 + 9)) as i32).to_le_bytes());
    block.extend_from_slice(&[0x31, 0xc0, 0x90, 0x90, 0x90, 0xc3]);
    assert_eq!(block.len(), 15);
    let image = image_with(&[
        (BASE, &own_run(BLOCK)),
        (NEIGHBOUR, &NEIGHBOUR_CODE),
        (BLOCK, &block),
    ]);
    assert!(refusal(&image, &rows()).ends_with("jumps back into the function"));
}

#[test]
fn bytes_that_do_not_end_the_block_are_refused() {
    // The block is one byte longer than the bytes left over: they stop before its `ret`.
    let mut longer = BLOCK_CODE.to_vec();
    longer.insert(12, 0x90);
    let image = image_with(&[
        (BASE, &own_run(BLOCK)),
        (NEIGHBOUR, &NEIGHBOUR_CODE),
        (BLOCK, &longer),
    ]);
    assert!(refusal(&image, &rows()).ends_with("do not end with a return or a jump"));
}

#[test]
fn a_block_off_the_boundary_or_with_code_behind_it_is_refused() {
    let off = image_with(&[
        (BASE, &own_run(BLOCK + 3)),
        (NEIGHBOUR, &NEIGHBOUR_CODE),
        (BLOCK + 3, &BLOCK_CODE),
    ]);
    assert!(refusal(&off, &rows()).ends_with("does not start on a 16-byte boundary"));

    let mut followed = BLOCK_CODE.to_vec();
    followed.extend_from_slice(&[0x31, 0xc0, 0xc3]);
    let image = image_with(&[
        (BASE, &own_run(BLOCK)),
        (NEIGHBOUR, &NEIGHBOUR_CODE),
        (BLOCK, &followed),
    ]);
    assert!(
        refusal(&image, &rows()).starts_with("code goes on behind"),
        "{}",
        refusal(&image, &rows())
    );
}

#[test]
fn a_block_that_would_reach_into_a_row_is_refused() {
    let image = image_with(&[
        (BASE, &own_run(BLOCK)),
        (NEIGHBOUR, &NEIGHBOUR_CODE),
        (BLOCK, &BLOCK_CODE),
    ]);
    let mut rows = rows();
    rows.0.insert(BLOCK + 8, 4);
    assert!(refusal(&image, &rows).contains("would run into the row at"));
}

#[test]
fn the_row_keeps_its_state_and_the_block_is_an_open_row() {
    let mut unit = recipe::UnitFile {
        area: "area".to_string(),
        stem: "free_x".to_string(),
        name: "free_x".to_string(),
        rows: vec![recipe::UnitFunction {
            address: BASE,
            bytes: 14 + 15,
            state: recipe::FunctionState::Review,
            source: "src/area/free_x.cpp".to_string(),
            ..recipe::UnitFunction::default()
        }],
    };
    let mut rows = rows();
    let split = BlockSplit {
        own: 14,
        block: BLOCK,
        block_bytes: 15,
    };
    apply(&mut unit, &mut rows, BASE, &split);
    let row = unit.row(BASE).expect("the row");
    assert_eq!(
        (row.bytes, row.state.as_str(), row.source.as_str()),
        (14, "review", "src/area/free_x.cpp")
    );
    let block = unit.row(BLOCK).expect("the block's row");
    assert_eq!(
        (block.bytes, block.state.as_str(), block.source.as_str()),
        (15, "open", "")
    );
    // The recipe now holds the block: a second look finds nothing to split.
    let image = image_with(&[
        (BASE, &own_run(BLOCK)),
        (NEIGHBOUR, &NEIGHBOUR_CODE),
        (BLOCK, &BLOCK_CODE),
    ]);
    assert_eq!(
        plan(&image, &rows, BASE, 14).expect("a plan"),
        Outcome::Whole
    );
}
