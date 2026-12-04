//! Content digest over the deterministic pattern recognisers and clone-propagation engine.
//!
//! Any edit to pattern recognisers or clone instantiation bumps [`generator_digest`], letting
//! `cache.work_queue` flag previously `parked` / `open` functions eligible for zero-token retry
//! without mutating `state.db` outside Law 2.

use std::sync::OnceLock;

use sha2::{Digest, Sha256};

const GENERATOR_SOURCES: &[(&str, &[u8])] = &[
    ("pattern_generator/mod.rs", include_bytes!("../mod.rs")),
    (
        "pattern_generator/clones/index.rs",
        include_bytes!("../clones/index.rs"),
    ),
    (
        "pattern_generator/clones/instantiate.rs",
        include_bytes!("../clones/instantiate.rs"),
    ),
    (
        "pattern_generator/clones/literal_rewrite.rs",
        include_bytes!("../clones/literal_rewrite.rs"),
    ),
    (
        "pattern_generator/clones/ranking.rs",
        include_bytes!("../clones/ranking.rs"),
    ),
    (
        "pattern_generator/clones/rewrite.rs",
        include_bytes!("../clones/rewrite.rs"),
    ),
    (
        "pattern_generator/clones/skeleton.rs",
        include_bytes!("../clones/skeleton.rs"),
    ),
    (
        "pattern_generator/patterns/composite_ctor/emit.rs",
        include_bytes!("../patterns/composite_ctor/emit.rs"),
    ),
    (
        "pattern_generator/patterns/composite_ctor/field_layout.rs",
        include_bytes!("../patterns/composite_ctor/field_layout.rs"),
    ),
    (
        "pattern_generator/patterns/composite_ctor/scan_mov.rs",
        include_bytes!("../patterns/composite_ctor/scan_mov.rs"),
    ),
    (
        "pattern_generator/patterns/composite_ctor/scan_simd_stores.rs",
        include_bytes!("../patterns/composite_ctor/scan_simd_stores.rs"),
    ),
    (
        "pattern_generator/patterns/composite_ctor/scan_simple.rs",
        include_bytes!("../patterns/composite_ctor/scan_simple.rs"),
    ),
    (
        "pattern_generator/patterns/composite_ctor/state.rs",
        include_bytes!("../patterns/composite_ctor/state.rs"),
    ),
    (
        "pattern_generator/patterns/composite_dtor/cleanup_actions.rs",
        include_bytes!("../patterns/composite_dtor/cleanup_actions.rs"),
    ),
    (
        "pattern_generator/patterns/composite_dtor/emit.rs",
        include_bytes!("../patterns/composite_dtor/emit.rs"),
    ),
    (
        "pattern_generator/patterns/composite_dtor/field_layout.rs",
        include_bytes!("../patterns/composite_dtor/field_layout.rs"),
    ),
    (
        "pattern_generator/patterns/composite_dtor/scan_mov.rs",
        include_bytes!("../patterns/composite_dtor/scan_mov.rs"),
    ),
    (
        "pattern_generator/patterns/composite_dtor/scan_simple.rs",
        include_bytes!("../patterns/composite_dtor/scan_simple.rs"),
    ),
    (
        "pattern_generator/patterns/composite_dtor/scan_test.rs",
        include_bytes!("../patterns/composite_dtor/scan_test.rs"),
    ),
    (
        "pattern_generator/patterns/scalar_deleting_dtor/delete_kind.rs",
        include_bytes!("../patterns/scalar_deleting_dtor/delete_kind.rs"),
    ),
    (
        "pattern_generator/patterns/scalar_deleting_dtor/emit.rs",
        include_bytes!("../patterns/scalar_deleting_dtor/emit.rs"),
    ),
    (
        "pattern_generator/patterns/scalar_deleting_dtor/scan.rs",
        include_bytes!("../patterns/scalar_deleting_dtor/scan.rs"),
    ),
    (
        "pattern_generator/patterns/simple/alloc_vtable_ctor.rs",
        include_bytes!("../patterns/simple/alloc_vtable_ctor.rs"),
    ),
    (
        "pattern_generator/patterns/simple/copy_ctor.rs",
        include_bytes!("../patterns/simple/copy_ctor.rs"),
    ),
    (
        "pattern_generator/patterns/simple/init_thread_singleton.rs",
        include_bytes!("../patterns/simple/init_thread_singleton.rs"),
    ),
    (
        "pattern_generator/patterns/simple/plain_ctor.rs",
        include_bytes!("../patterns/simple/plain_ctor.rs"),
    ),
    (
        "pattern_generator/patterns/simple/pointer_dispatch.rs",
        include_bytes!("../patterns/simple/pointer_dispatch.rs"),
    ),
    (
        "pattern_generator/patterns/simple/ref_counted_ctor.rs",
        include_bytes!("../patterns/simple/ref_counted_ctor.rs"),
    ),
    (
        "pattern_generator/patterns/simple/ref_release.rs",
        include_bytes!("../patterns/simple/ref_release.rs"),
    ),
    (
        "pattern_generator/patterns/simple/rtti_type_chain.rs",
        include_bytes!("../patterns/simple/rtti_type_chain.rs"),
    ),
    (
        "pattern_generator/patterns/simple/thunks.rs",
        include_bytes!("../patterns/simple/thunks.rs"),
    ),
    (
        "pattern_generator/patterns/simple/tiny_functions.rs",
        include_bytes!("../patterns/simple/tiny_functions.rs"),
    ),
    (
        "pattern_generator/runner/dependents.rs",
        include_bytes!("dependents.rs"),
    ),
    (
        "pattern_generator/runner/render_block.rs",
        include_bytes!("render_block.rs"),
    ),
];

/// Key in `cache.cache_meta` recording the `generator_digest` at the last pattern-generation pass.
pub const CACHE_META_LAST_GENERATOR_DIGEST: &str = "last_generator_digest";

/// Hex-encoded SHA-256 digest of the deterministic pattern and clone generator sources.
pub fn generator_digest() -> &'static str {
    static DIGEST: OnceLock<String> = OnceLock::new();
    DIGEST.get_or_init(|| {
        let mut hasher = Sha256::new();
        for (name, bytes) in GENERATOR_SOURCES {
            hasher.update(name.as_bytes());
            hasher.update(b"\0");
            hasher.update(bytes);
        }
        rebyte_core::workspace::hex_bytes(&hasher.finalize())
    })
}
