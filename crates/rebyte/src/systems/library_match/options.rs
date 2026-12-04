//! Options, default archive lists, and summary types for library matching.

use std::path::PathBuf;

/// Default minimum number of non-relocation code bytes required for an exact-seed match.
pub const DEFAULT_MIN_BYTES: usize = 16;

/// Default release x64 MSVC runtime archives searched when matching against `msvc_archive`.
pub(super) const DEFAULT_MSVC_LIBS: &[&str] = &[
    "libcmt.lib",
    "libcpmt.lib",
    "libcpmt1.lib",
    "libvcruntime.lib",
    "libconcrt.lib",
    "libconcrt1.lib",
    "legacy_stdio_definitions.lib",
    "comsupp.lib",
    "delayimp.lib",
    "aligned_new.lib",
    "msvcrt.lib",
    "msvcprt.lib",
    "vcruntime.lib",
    "concrt.lib",
];

/// Options for library matching across MSVC archives and compiled vendor sources.
#[derive(Debug, Clone)]
pub struct MatchOptions {
    /// Scan the pinned MSVC x64 `.lib` archives under `.rebyte/tools/msvc/`.
    pub msvc_archive: bool,
    /// Additional `.lib` archives to scan (such as Windows SDK `libucrt.lib` or a prebuilt library).
    pub libs: Vec<PathBuf>,
    /// Compile every `.c`/`.cpp` under this vendor source directory with `cl.exe` and match its objects.
    pub vendor_source: Option<PathBuf>,
    /// Extra `#include` search directories when compiling `vendor_source`.
    pub includes: Vec<PathBuf>,
    /// Compiler flags when compiling `vendor_source` (defaults to `toolset::FLAGS`).
    pub flags: Option<String>,
    /// Minimum non-relocation code bytes for distinctive exact-seed matches (default 16).
    pub min_bytes: usize,
    /// Verify non-byte-identical vendor functions via the 5,000-seed emulator proof pass.
    pub emulate: bool,
    /// Per-candidate time budget in seconds for emulator proof matching (default 15).
    pub emulate_seconds: f64,
    /// Maximum target function size in bytes considered by emulator proof matching (default 4096).
    pub emulate_max_bytes: u64,
    /// Report matches without modifying unit files.
    pub dry_run: bool,
    /// Parallel worker threads for archive parsing and compilation.
    pub jobs: usize,
}

impl Default for MatchOptions {
    fn default() -> Self {
        Self {
            msvc_archive: false,
            libs: Vec::new(),
            vendor_source: None,
            includes: Vec::new(),
            flags: None,
            min_bytes: DEFAULT_MIN_BYTES,
            emulate: false,
            emulate_seconds: 15.0,
            emulate_max_bytes: 4096,
            dry_run: false,
            jobs: 8,
        }
    }
}

/// Summary returned by [`super::run_match`].
#[derive(Debug, Clone, Default)]
pub struct MatchSummary {
    pub matched_functions: usize,
    pub matched_bytes: u64,
    /// Functions matched in the exact-seed pass.
    pub exact_seed_matches: usize,
    /// Functions matched in the call-graph propagation pass.
    pub call_propagation_matches: usize,
    /// Functions matched in the COMDAT/ICF folded tie-break pass.
    pub folded_tiebreak_matches: usize,
    /// Functions matched in the emulator proof pass.
    pub emulator_proof_matches: usize,
    pub units_updated: usize,
    pub scanned_candidates: usize,
}
