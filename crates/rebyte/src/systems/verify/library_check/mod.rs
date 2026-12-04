//! Shared library verification primitives: COFF `.lib` archive parsing, library COFF
//! byte/relocation comparison, vftable symbol matching, cached `library`-row symbol resolution,
//! and pinned `msvc:<lib>#<member>` row verification.

mod archive;
mod compare_function;
mod known_rows;
mod verify_msvc_row;
mod vftable;

pub use archive::{
    MSVC_SOURCE_PREFIX, ParsedArchive, msvc_lib_dir, parse_msvc_source, resolve_msvc_lib,
};
pub(crate) use archive::{cached_archive, msvc_ucrt_lib_dir};
pub use compare_function::{LibraryCompare, compare_library_function};
pub(crate) use compare_function::{literal_bytes, trim_padding, verify_jump_table};
pub(crate) use known_rows::{LibraryRowEntry, load_library_rows_from_disk};
pub use known_rows::{
    invalidate_library_rows_cache, resolve_library_symbols, resolve_library_symbols_from,
};
pub use verify_msvc_row::{verify_msvc_row, verify_msvc_row_with_seconds};
pub use vftable::vftable_symbol_matches_class;
pub(crate) use vftable::{cached_vtables_by_va, is_eh_funclet};
