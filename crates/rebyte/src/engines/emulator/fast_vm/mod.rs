//! Pure-Rust pre-decoded x86-64 virtual machine (`FastVM`) with one-time `iced-x86` decoding,
//! bounded process-wide decoded-program cache, and `REBYTE_EMU_BACKEND` mode resolution.

mod decode;
mod exec;
mod runtime;

use std::collections::HashMap;
use std::sync::{Arc, OnceLock, RwLock};

use crate::engines::binary::orig_image::OrigImage;
use decode::ir::CompiledProgram;

pub(in crate::engines::emulator) use runtime::dataflow;
pub(in crate::engines::emulator) use runtime::run::{FastOutcome, FastVm};

/// Selected emulation backend mode from `REBYTE_EMU_BACKEND` (`auto` by default).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::engines::emulator) enum BackendMode {
    /// Run `FastVM` when all instructions are natively supported; transparently fall back to Unicorn.
    Auto,
    /// Prefer `FastVM` (still falls back to Unicorn if an unsupported opcode/SMC is hit).
    Fast,
    /// Always run Unicorn (bypasses `FastVM`).
    Unicorn,
    /// Differential oracle: run BOTH `FastVM` and `Unicorn` on every supported seed and assert parity.
    Verify,
}

impl BackendMode {
    #[inline]
    pub(in crate::engines::emulator) fn active() -> Self {
        static MODE: OnceLock<BackendMode> = OnceLock::new();
        *MODE.get_or_init(|| {
            match rebyte_core::config::env()
                .emu_backend
                .as_deref()
                .map(str::trim)
            {
                Some(s) if s.eq_ignore_ascii_case("unicorn") => Self::Unicorn,
                Some(s) if s.eq_ignore_ascii_case("fast") => Self::Fast,
                Some(s) if s.eq_ignore_ascii_case("verify") => Self::Verify,
                _ => Self::Auto,
            }
        })
    }
}

const PROG_CACHE_CAP: usize = 4096;

/// Returns a cached pre-decoded [`CompiledProgram`] for an `OrigImage` function slice `[low, high)`.
pub(in crate::engines::emulator::fast_vm) fn compile_orig_cached(
    orig: &OrigImage,
    low: u64,
    high: u64,
) -> Arc<CompiledProgram> {
    type ProgCache = HashMap<(u64, u64, u64), Arc<CompiledProgram>>;
    static CACHE: OnceLock<RwLock<ProgCache>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    let key = (orig.id(), low, high);
    if let Some(hit) = cache
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .get(&key)
        .cloned()
    {
        return hit;
    }
    let len = high.saturating_sub(low) as usize;
    let bytes = orig.read(low, len);
    let compiled = Arc::new(decode::decoder::compile_ranges(&[(low, bytes.as_slice())]));
    let mut guard = cache.write().unwrap_or_else(|e| e.into_inner());
    if guard.len() >= PROG_CACHE_CAP {
        guard.clear();
    }
    guard.entry(key).or_insert(compiled).clone()
}
