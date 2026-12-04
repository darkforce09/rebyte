//! Indirect call-site signature map and deterministic cache-key hashing.

use std::collections::HashMap;

use sha2::{Digest, Sha256};

use crate::engines::binary::signature::{Signature, SlotKind};

/// Indirect call-site signatures mapped to placed addresses inside linked `SCRATCH` code.
#[derive(Debug, Clone, Default)]
pub struct CallSites {
    /// Keyed by pushed return address (`call_addr + insn_len`) for indirect `call` instructions.
    pub by_return_addr: HashMap<u64, Signature>,
    /// Keyed by instruction address (`jmp_addr`) for indirect tail-call `jmp` instructions.
    pub by_tail_addr: HashMap<u64, Signature>,
    /// Maximum parameter slot count across all call sites in this map (drives stack arg capture).
    pub max_arity: usize,
}

impl CallSites {
    /// Returns `true` when no indirect `call` or tail-call `jmp` signatures are recorded.
    pub fn is_empty(&self) -> bool {
        self.by_return_addr.is_empty() && self.by_tail_addr.is_empty()
    }

    /// Looks up an indirect call site either by its pushed return address (`call`) or by
    /// finding a tail-call `jmp` inside the last executed basic block `[blk_start, blk_end)`.
    pub fn lookup(&self, returns_to: u64, last_block: Option<(u64, u32)>) -> Option<&Signature> {
        if let Some(sig) = self.by_return_addr.get(&returns_to) {
            return Some(sig);
        }
        if !self.by_tail_addr.is_empty()
            && let Some((blk_start, blk_len)) = last_block
        {
            let blk_end = blk_start.saturating_add(u64::from(blk_len));
            for (&jmp_addr, sig) in &self.by_tail_addr {
                if jmp_addr >= blk_start && jmp_addr < blk_end {
                    return Some(sig);
                }
            }
        }
        None
    }

    /// Returns `(call_ret_addr, has_tail_jmp)` when the basic block `[blk_start, blk_start + blk_len)`
    /// ends at a recorded indirect `call` (`by_return_addr`) or contains an indirect tail-call `jmp`
    /// (`by_tail_addr`). Used by `on_block` to stand in indirect calls that accidentally target `SCRATCH`.
    pub fn indirect_site_in_block(&self, blk_start: u64, blk_len: u32) -> (Option<u64>, bool) {
        let blk_end = blk_start.saturating_add(u64::from(blk_len));
        let call_ret = self
            .by_return_addr
            .contains_key(&blk_end)
            .then_some(blk_end);
        let tail = !self.by_tail_addr.is_empty()
            && self
                .by_tail_addr
                .keys()
                .any(|&jmp_addr| jmp_addr >= blk_start && jmp_addr < blk_end);
        (call_ret, tail)
    }

    /// Feeds a deterministic digest of every call-site signature into `hasher` (for cache keys).
    pub fn digest_into(&self, hasher: &mut Sha256) {
        if self.is_empty() {
            return;
        }
        hasher.update(b"callsites-v1\0");
        let mut ret_entries: Vec<(u64, &Signature)> =
            self.by_return_addr.iter().map(|(&k, v)| (k, v)).collect();
        ret_entries.sort_by_key(|(k, _)| *k);
        for (addr, sig) in ret_entries {
            hasher.update(b"R");
            hasher.update(addr.to_le_bytes());
            hash_sig(hasher, sig);
        }
        let mut tail_entries: Vec<(u64, &Signature)> =
            self.by_tail_addr.iter().map(|(&k, v)| (k, v)).collect();
        tail_entries.sort_by_key(|(k, _)| *k);
        for (addr, sig) in tail_entries {
            hasher.update(b"T");
            hasher.update(addr.to_le_bytes());
            hash_sig(hasher, sig);
        }
    }
}

fn hash_sig(hasher: &mut Sha256, sig: &Signature) {
    hasher.update([slot_tag(sig.result.kind)]);
    hasher.update(sig.result.bits.to_le_bytes());
    hasher.update((sig.slots.len() as u32).to_le_bytes());
    for slot in &sig.slots {
        hasher.update([slot_tag(slot.kind)]);
        hasher.update(slot.bits.to_le_bytes());
    }
    hasher.update((sig.stack_write_caps.len() as u32).to_le_bytes());
    hasher.update(&sig.stack_write_caps);
}

fn slot_tag(kind: SlotKind) -> u8 {
    match kind {
        SlotKind::None => 0,
        SlotKind::Int => 1,
        SlotKind::Float => 2,
        SlotKind::Aggregate => 3,
    }
}
