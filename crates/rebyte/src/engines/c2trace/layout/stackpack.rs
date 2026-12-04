//! `StackPack`, the 14.43 stack-frame slot packer, and the frame calculator (RVAs and rules).
//!
//! Frame size is `allotemp_final + outgoing args + callee-save area`. Colors after the parameter
//! colors are sorted by integer density `(uses * 1000) / size`, descending, and `allotemp` rounds
//! both the offset and the size of every color up to its alignment.

/// `StackPacking`: pass driver.
pub const STACK_PACKING: u32 = 0x001a_a268;
/// `StackPack::ColorStackElements`.
pub const COLOR_STACK_ELEMENTS: u32 = 0x001c_61b8;
/// The `allotemp` call made before packing inside [`COLOR_STACK_ELEMENTS`].
pub const COLOR_STACK_ELEMENTS_ALLOTEMP_PRE: u32 = 0x001c_63f4;
/// Member-offset assignment inside [`COLOR_STACK_ELEMENTS`].
pub const COLOR_STACK_ELEMENTS_MEMBER_ASSIGN: u32 = 0x001c_648a;
/// `StackPack::colorElemental`: places one element in a new or existing color.
pub const COLOR_ELEMENTAL: u32 = 0x001c_6788;
/// The new-color branch of [`COLOR_ELEMENTAL`].
pub const COLOR_ELEMENTAL_NEW: u32 = 0x001c_6864;
/// The join-color branch of [`COLOR_ELEMENTAL`].
pub const COLOR_ELEMENTAL_JOIN: u32 = 0x001c_699d;
/// Alignment-code mapping: `min(1 << (alignCode - 1), maxAlign)`.
pub const COLOR_ELEMENTAL_ALIGN: u32 = 0x001c_6c9c;
/// `StackPack::LivenessInterference`.
pub const LIVENESS_INTERFERENCE: u32 = 0x001c_6cfc;
/// `SortColors`.
pub const SORT_COLORS: u32 = 0x002f_bb08;
/// The comparator of [`SORT_COLORS`].
pub const SORT_COLORS_COMPARE: u32 = 0x002f_c054;
/// The density computation `(uses * 1000) / size` inside the comparator.
pub const SORT_COLORS_DENSITY: u32 = 0x002f_c094;
/// `StackPack::CollectStackElements`.
pub const COLLECT_STACK_ELEMENTS: u32 = 0x0028_49bc;
/// `StackPack::AddStackElement`.
pub const ADD_STACK_ELEMENT: u32 = 0x0028_4ee4;
/// `MdmCalculateFrameInfo`: final frame layout.
pub const CALCULATE_FRAME_INFO: u32 = 0x0009_f898;
/// `allotemp(size, align)`: reserves a frame range, rounding offset and size up to `align`.
pub const ALLOTEMP: u32 = 0x0009_5a88;

/// Size of one `StkColor` record.
pub const STKCOLOR_STRIDE: u32 = 0x28;

/// Color density used for the sort, as `SortColors` computes it.
pub fn density(uses: u32, size: u32) -> u32 {
    uses.saturating_mul(1000).checked_div(size).unwrap_or(0)
}

/// Byte alignment for a symbol alignment code, capped at `max_align`.
pub fn alignment_for_code(code: u32, max_align: u32) -> u32 {
    if code == 0 {
        return 1;
    }
    (1u32 << (code - 1).min(31)).min(max_align.max(1))
}

/// Rounds `value` up to a multiple of `align` (`align` a power of two, 0 treated as 1).
pub fn round_up(value: u32, align: u32) -> u32 {
    let a = align.max(1);
    value.div_ceil(a) * a
}
