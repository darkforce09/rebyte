//! Composable [`Verifier`] service trait with [`LocalVerifier`] and [`CachedPeerVerifier`].

mod cache_io;
mod local;
mod peer_cached;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::engines::binary::object_file::ObjectFile;
use crate::engines::msvc;
use crate::systems::verify::emulation_check;
use crate::systems::verify::unit_check::{FunctionCheck, RUNS, RetainedObj, SiblingCheckResult};
use rebyte_core::units as recipe;

pub use local::LocalVerifier;
pub use peer_cached::{
    CachedPeerVerifier, DEFAULT_PEER_FETCH_TIMEOUT, PeerBlobFetcher, PeerCacheConfig,
    PeerFetchedBlob, active_peer_blob_fetcher, install_peer_blob_fetcher,
};

/// Source that satisfied a [`Verifier::compile_and_check`] request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerifyCacheHit {
    /// Compiled locally via MSVC and verified locally.
    LocalCompile,
    /// Satisfied from local portable `.obj` / verdict cache (`.rebyte/cache/peer_objs/`).
    LocalPeerCache,
    /// Fetched over `b"rebyte/cache-blobs/1"` from a connected peer and verified locally.
    RemotePeerCache,
}

/// Request inputs for [`Verifier::compile_and_check`].
#[derive(Debug, Clone)]
pub struct VerifyRequest<'a> {
    /// Unit recipe owning the checked function(s).
    pub unit: &'a recipe::UnitFile,
    /// Source `.cpp` file to compile.
    pub source: &'a Path,
    /// Extra `#include` search directories prepended before `engine/include`.
    pub includes: &'a [PathBuf],
    /// Compiler flags passed to MSVC (`cl.exe`).
    pub flags: &'a str,
    /// Optional human-readable compilation stem label.
    pub name: Option<&'a str>,
    /// Target addresses to verify (`None` verifies every row in the unit's default `.cpp`).
    pub addresses: Option<&'a [u64]>,
    /// Target number of seeded emulator runs.
    pub runs: u64,
    /// Optional wall-clock time budget override in seconds.
    pub seconds: Option<u64>,
}

impl<'a> VerifyRequest<'a> {
    /// Builds a standard request for `source` with default MSVC flags and `RUNS` emulator seeds.
    pub fn new(
        unit: &'a recipe::UnitFile,
        source: &'a Path,
        includes: &'a [PathBuf],
        addresses: Option<&'a [u64]>,
    ) -> Self {
        Self {
            unit,
            source,
            includes,
            flags: msvc::toolset::FLAGS,
            name: None,
            addresses,
            runs: RUNS,
            seconds: None,
        }
    }
}

/// Output of [`Verifier::compile_and_check`].
pub struct VerifyResponse {
    /// Compiled COFF object and retained `.obj` path when compilation succeeded.
    pub retained: Option<RetainedObj>,
    /// Formatted compiler diagnostics when compilation failed (`no-build`).
    pub build_error: Option<String>,
    /// Per-address verification verdicts.
    pub checks: HashMap<u64, FunctionCheck>,
    /// Cache tier that satisfied this verification request.
    pub cache_hit: VerifyCacheHit,
    /// Computed cross-OS portable `.obj` cache key, when deterministically keyable.
    pub portable_key: Option<String>,
}

impl VerifyResponse {
    /// Borrows the loaded COFF object when the build succeeded.
    pub fn coff(&self) -> Option<&ObjectFile> {
        self.retained.as_ref().map(|r| &r.coff)
    }

    /// Borrows the retained `.obj` path on disk when the build succeeded.
    pub fn obj_path(&self) -> Option<&Path> {
        self.retained.as_ref().map(|r| r.path.as_path())
    }
}

/// Service interface abstracting compilation, COFF equivalence checking, settled-sibling checks,
/// and single-seed diagnosis behind a thread-safe trait.
pub trait Verifier: Send + Sync {
    /// Compiles `req.source` and verifies `req.addresses`, returning the compiled object (when
    /// built) and per-address verdicts.
    fn compile_and_check(&self, req: &VerifyRequest<'_>) -> Result<VerifyResponse, crate::Error>;

    /// Compiles `source` for `unit` with `flags` and returns a retained COFF object or formatted
    /// compiler error text.
    fn compile_only(
        &self,
        unit: &recipe::UnitFile,
        source: &Path,
        includes: &[PathBuf],
        flags: &str,
        name: Option<&str>,
    ) -> Result<Result<RetainedObj, String>, crate::Error>;

    /// Verifies `addresses` (or the unit's default `.cpp` rows) in an already-compiled COFF object.
    fn check_object(
        &self,
        coff: &ObjectFile,
        unit: &recipe::UnitFile,
        addresses: Option<&[u64]>,
        runs: u64,
        seconds: Option<u64>,
    ) -> Result<HashMap<u64, FunctionCheck>, crate::Error>;

    /// Verifies previously settled siblings in `coff`, optionally forcing re-verification of
    /// siblings referencing `target = Some((target_address, source_text))`.
    fn check_siblings(
        &self,
        coff: &ObjectFile,
        unit: &recipe::UnitFile,
        source_path: &Path,
        settled: &[u64],
        baseline_identities: &mut HashMap<u64, String>,
        target: Option<(u64, &str)>,
    ) -> Result<SiblingCheckResult, crate::Error>;

    /// Replays a single `seed` on an already-compiled COFF object for interactive diagnosis.
    fn diagnose_seed(
        &self,
        coff: &ObjectFile,
        unit: &recipe::UnitFile,
        address: u64,
        seed: u64,
    ) -> Result<(bool, emulation_check::Divergence), crate::Error>;
}

/// Returns the default workspace verifier (`CachedPeerVerifier<LocalVerifier>` when a workspace
/// root is available, or a plain [`LocalVerifier`] otherwise).
pub fn default_verifier() -> Box<dyn Verifier> {
    match CachedPeerVerifier::for_workspace(LocalVerifier) {
        Ok(cached) => Box::new(cached),
        Err(_) => Box::new(LocalVerifier),
    }
}
