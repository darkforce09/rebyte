//! Palette colours and column coordinates shared by all four status SVGs.

/// Fill colour for accepted (`identical`, `equivalent`, `generated`) functions.
pub(crate) const ACCEPTED_COLOUR: &str = "#3fb950";
/// Fill colour for reconstructed library functions.
pub(super) const LIBRARY_COLOUR: &str = "#388bfd";
/// Fill colour for functions waiting in `review`.
pub(super) const REVIEW_COLOUR: &str = "#d29922";
/// Fill colour for `parked` functions.
pub(super) const PARKED_COLOUR: &str = "#f85149";
/// Fill colour for `open` functions and bar tracks.
pub(crate) const OPEN_COLOUR: &str = "#3a414b";
/// Bar order: accepted, library, review, parked, open (open stays the track colour).
pub(super) const BUCKET_COLOURS: [&str; 5] = [
    ACCEPTED_COLOUR,
    LIBRARY_COLOUR,
    REVIEW_COLOUR,
    PARKED_COLOUR,
    OPEN_COLOUR,
];
/// Dark canvas background hex colour.
pub(super) const BACKGROUND: &str = "#0d1117";
/// Primary foreground text colour.
pub(super) const TEXT_COLOUR: &str = "#e6edf3";
/// Muted secondary caption text colour.
pub(super) const MUTED_COLOUR: &str = "#8b949e";
/// Legend and sub-header text colour.
pub(super) const SOFT_TEXT: &str = "#c9d1d9";
/// Horizontal separator rule colour.
pub(super) const RULE: &str = "#30363d";
/// Outline colour for unchecked boxes.
pub(super) const BOX_EDGE: &str = "#6e7681";
/// Border colour for the `"next"` pill badge.
pub(super) const NEXT_EDGE: &str = "#a371f7";
/// Fill colour for the `"next"` pill badge.
pub(super) const NEXT_FILL: &str = "#28223f";
/// Text colour inside the `"next"` pill badge.
pub(super) const NEXT_TEXT: &str = "#d2a8ff";
/// Shared width of all status SVG canvases in pixels.
pub(super) const PICTURE_WIDTH: f64 = 900.0;
/// Outer padding around badge elements.
pub(super) const MARGIN: f64 = 16.0;
/// Left content margin inside full-width SVGs.
pub(super) const LEFT_EDGE: f64 = 20.0;
/// Right content margin inside full-width SVGs.
pub(super) const RIGHT_EDGE: f64 = PICTURE_WIDTH - 20.0;
/// Area of one function's cell in the treemap, in square pixels.
pub(super) const CELL_AREA: f64 = 14.0;

// The checklist's columns.
/// Left X coordinate of the checklist tick box.
pub(super) const BOX_X: f64 = LEFT_EDGE;
/// Width and height of the checklist tick box.
pub(super) const BOX_SIZE: f64 = 14.0;
/// X coordinate of the checklist area name.
pub(super) const NAME_X: f64 = 44.0;
/// X coordinate of the checklist `"next"` pill badge.
pub(super) const NEXT_X: f64 = 150.0;
/// Width of the `"next"` pill badge.
pub(super) const NEXT_W: f64 = 38.0;
/// X coordinate of the stacked progress bar.
pub(super) const BAR_X: f64 = 198.0;
/// Width of the stacked progress bar.
pub(super) const BAR_W: f64 = 268.0;
/// Height of the stacked progress bar.
pub(super) const BAR_H: f64 = 10.0;
/// Right-aligned X coordinate for function count strings.
pub(super) const COUNT_END: f64 = 592.0;
/// Right-aligned X coordinate for completion percentages.
pub(super) const PERCENT_END: f64 = 652.0;
/// Left X coordinate for the byte summary column (unused alignment anchor).
pub(super) const BYTES_X: f64 = 674.0;
/// Right-aligned X coordinate for byte totals.
pub(super) const BYTES_END: f64 = 740.0;
/// Left X coordinate for the claim owner column.
pub(super) const CLAIM_X: f64 = 800.0;
/// Vertical row spacing in checklist and library SVGs.
pub(super) const ROW_H: f64 = 22.0;

// The library picture's columns.
/// X coordinate of the arrow glyph in the libraries SVG.
pub(super) const ARROW_X: f64 = 398.0;
/// X coordinate of the library replacement source column.
pub(super) const USES_X: f64 = 416.0;
/// X coordinate of the library in-place function count column.
pub(super) const STATE_X: f64 = 596.0;
/// X coordinate of the library claim owner column.
pub(super) const LIBRARY_CLAIM_X: f64 = 806.0;
