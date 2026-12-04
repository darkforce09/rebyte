//! Matches open functions against pinned MSVC archives or compiled vendor sources and marks proven hits `library`.

mod candidates;
mod emulate_unmatched;
mod match_passes;
mod options;
mod run;

#[cfg(test)]
mod tests;

pub use crate::systems::verify::library_check::{
    LibraryCompare, MSVC_SOURCE_PREFIX, ParsedArchive, compare_library_function,
    invalidate_library_rows_cache, msvc_lib_dir, parse_msvc_source, resolve_library_symbols,
    resolve_library_symbols_from, resolve_msvc_lib, verify_msvc_row, verify_msvc_row_with_seconds,
    vftable_symbol_matches_class,
};
pub use options::{DEFAULT_MIN_BYTES, MatchOptions, MatchSummary};
pub use run::run_match;
