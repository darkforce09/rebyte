//! Unified checker source digest and per-function verdict cache fingerprinting.

use std::sync::OnceLock;

use sha2::{Digest, Sha256};

#[cfg(test)]
pub(crate) use super::digest_sources::DIGEST_SOURCES;
use crate::engines::binary::signature::{Signature, Slot, SlotKind};
/// The checker's own digest: any change to it invalidates the verdict cache.
pub(crate) fn checker_digest() -> &'static [u8; 32] {
    static DIGEST: OnceLock<[u8; 32]> = OnceLock::new();
    DIGEST.get_or_init(|| {
        let mut digest = Sha256::new();
        for (_, source) in super::digest_sources::DIGEST_SOURCES {
            digest.update(source);
        }
        digest.finalize().into()
    })
}

/// Hex-encoded [`checker_digest`] (matching `cache.verdicts.checker_digest` and
/// `telemetry.calls.checker_digest`).
pub(crate) fn checker_digest_hex() -> &'static str {
    static HEX: OnceLock<String> = OnceLock::new();
    HEX.get_or_init(|| rebyte_core::workspace::hex_bytes(checker_digest()))
}

fn digest_slot(digest: &mut Sha256, slot: Slot) {
    let kind_tag: u8 = match slot.kind {
        SlotKind::None => 0,
        SlotKind::Int => 1,
        SlotKind::Float => 2,
        SlotKind::Aggregate => 3,
    };
    digest.update([kind_tag]);
    digest.update(slot.bits.to_le_bytes());
}

pub(super) fn digest_signature(digest: &mut Sha256, sig: &Signature) {
    digest_slot(digest, sig.result);
    digest.update((sig.slots.len() as u64).to_le_bytes());
    for &slot in &sig.slots {
        digest_slot(digest, slot);
    }
    digest.update((sig.stack_write_caps.len() as u64).to_le_bytes());
    digest.update(&sig.stack_write_caps);
}
