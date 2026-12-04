//! Backend-agnostic stand-in call argument decoding, return synthesis, volatile register
//! poisoning, and pointer/field mutation logic shared by `FastVM` and Unicorn hooks.

use unicorn_engine::RegisterX86;

use super::super::seeded_values::{ARENA, Rng, ValueSource, float_bits};
use super::memory_map::{FIELD_CHANGE_CHANCE, FIELD_CHANGE_STREAM, STACK_LOW, STACK_TOP};
use super::overrides::{CallOverride, IndirectHint};
use super::run_result::{Call, CallReturn, CallSlots, CallValues};
use crate::engines::binary::call_sites::CallSites;
use crate::engines::binary::disasm::{
    VOL_R8, VOL_R9, VOL_R10, VOL_R11, VOL_RCX, VOL_RDX, VOL_XMM1, VOL_XMM2, VOL_XMM3, VOL_XMM4,
    VOL_XMM5,
};
use crate::engines::binary::signature::{Signature, SlotKind};

/// Win64 volatile bitmasks for argument registers `RCX`, `RDX`, `R8`, `R9`.
pub(in crate::engines::emulator) const INT_VOL_BITS: [u16; 4] = [VOL_RCX, VOL_RDX, VOL_R8, VOL_R9];

const INT_POISON_TAGS: [u64; 4] = [
    RegisterX86::RCX as u32 as u64,
    RegisterX86::RDX as u32 as u64,
    RegisterX86::R8 as u32 as u64,
    RegisterX86::R9 as u32 as u64,
];
const R10_POISON_TAG: u64 = RegisterX86::R10 as u32 as u64;
const R11_POISON_TAG: u64 = RegisterX86::R11 as u32 as u64;
const XMM_POISON_TAGS: [(u64, u16); 5] = [
    (RegisterX86::XMM1 as u32 as u64, VOL_XMM1),
    (RegisterX86::XMM2 as u32 as u64, VOL_XMM2),
    (RegisterX86::XMM3 as u32 as u64, VOL_XMM3),
    (RegisterX86::XMM4 as u32 as u64, VOL_XMM4),
    (RegisterX86::XMM5 as u32 as u64, VOL_XMM5),
];

/// Inline-buffered list of `(pointer_va, stack_write_cap)` arguments collected from a stand-in call.
pub(in crate::engines::emulator) struct StandInPointers {
    buf: [(u64, usize); 16],
    len: usize,
    overflow: Vec<(u64, usize)>,
    /// The call's four integer register arguments as they arrived (`rcx`, `rdx`, `r8`, `r9`).
    ints: [u64; 4],
    /// The pointer arguments among the call's first four on the stack (positions 4 to 7), where
    /// the callee's signature names them; zero otherwise.
    stack_ptrs: [u64; 4],
}

impl StandInPointers {
    fn new(ints: [u64; 4]) -> Self {
        Self {
            buf: [(0, 24); 16],
            len: 0,
            overflow: Vec::new(),
            ints,
            stack_ptrs: [0; 4],
        }
    }

    /// Notes the pointer argument at `position` when it is one of the first four on the stack.
    fn place(&mut self, position: usize, pointer: u64) {
        if let Some(slot) = position
            .checked_sub(4)
            .and_then(|at| self.stack_ptrs.get_mut(at))
        {
            *slot = pointer;
        }
    }

    fn push(&mut self, ptr: u64, cap: usize) {
        if self.len < self.buf.len() {
            self.buf[self.len] = (ptr, cap);
            self.len += 1;
        } else {
            self.overflow.push((ptr, cap));
        }
    }

    fn iter(&self) -> impl Iterator<Item = (u64, usize)> + '_ {
        self.buf[..self.len]
            .iter()
            .chain(self.overflow.iter())
            .copied()
    }
}

/// Passive snapshot of call-site metadata passed to [`build_stand_in_call`].
pub(in crate::engines::emulator) struct StandInCallInputs<'a> {
    pub(in crate::engines::emulator) target: u64,
    pub(in crate::engines::emulator) rsp: u64,
    pub(in crate::engines::emulator) returns_to: u64,
    pub(in crate::engines::emulator) ints: [u64; 4],
    pub(in crate::engines::emulator) xmms: [u64; 4],
    pub(in crate::engines::emulator) sig: Option<&'a Signature>,
    pub(in crate::engines::emulator) garbage: Option<[u64; 4]>,
    pub(in crate::engines::emulator) indirect_stack_slots: usize,
    pub(in crate::engines::emulator) call_sites: Option<&'a CallSites>,
    pub(in crate::engines::emulator) last_recomp_block: Option<(u64, u32)>,
    pub(in crate::engines::emulator) indirect_hint: Option<&'a IndirectHint>,
    pub(in crate::engines::emulator) entry_arg0: u64,
}

/// The signature the called address is declared with, when it describes what this call passes.
///
/// At an indirect call the type of the call site says what the caller passes; the address the
/// call reaches comes out of memory. Memory seeded with the address of some function of the
/// game would lend the call that function's parameters, and the stand-in would write through
/// other arguments than a callee of the site's type gets. So a declared signature whose slots
/// differ from the site's is left out: in our code by the site itself, in the game's by the
/// hint our run hands over for the call, which is there only when ours went by its site.
pub(in crate::engines::emulator) fn passed_signature<'a>(
    declared: Option<&'a Signature>,
    site: Option<&Signature>,
    hint: Option<&IndirectHint>,
) -> Option<&'a Signature> {
    declared.filter(|sig| hint.is_none() && site.is_none_or(|site| site.slots == sig.slots))
}

/// Decodes direct or indirect stand-in call arguments into a [`Call`] record and pointer list.
pub(in crate::engines::emulator) fn build_stand_in_call(
    inp: &StandInCallInputs<'_>,
    mut read_stack_u64: impl FnMut(u64) -> u64,
) -> (Call, StandInPointers) {
    let mut arguments = CallSlots::new();
    let mut values = CallValues::new();
    let mut loose = [(0, false); 4];
    let mut site_known = false;
    let mut site_arguments = Vec::new();
    let mut site_stack_write_caps = Vec::new();
    let mut site_values = Vec::new();
    let mut raw_stack = Vec::new();
    let mut pointers = StandInPointers::new(inp.ints);

    if let Some(sig) = inp.sig {
        arguments.reserve(sig.slots.len());
        values.reserve(sig.slots.len());
        for (position, slot) in sig.slots.iter().enumerate() {
            let raw = if position < 4 {
                if slot.kind == SlotKind::Float {
                    inp.xmms[position]
                } else {
                    inp.ints[position]
                }
            } else {
                read_stack_u64(inp.rsp.wrapping_add(8 + 8 * position as u64))
            };
            let mask = if slot.bits >= 64 {
                u64::MAX
            } else {
                (1u64 << slot.bits) - 1
            };
            let masked = raw & mask;
            if slot.kind == SlotKind::Int && slot.bits == 64 {
                let cap = sig.stack_write_caps.get(position).copied().unwrap_or(24) as usize;
                pointers.push(masked, cap);
                pointers.place(position, masked);
            }
            arguments.push(*slot);
            values.push(masked);
        }
    } else {
        for position in 0..4 {
            loose[position] = (
                inp.ints[position],
                inp.garbage
                    .is_none_or(|set| inp.ints[position] != set[position]),
            );
        }
        if inp.indirect_stack_slots > 0 {
            raw_stack.reserve(inp.indirect_stack_slots);
            for slot_idx in 0..inp.indirect_stack_slots {
                let pos = 4 + slot_idx;
                raw_stack.push(read_stack_u64(inp.rsp.wrapping_add(8 + 8 * pos as u64)));
            }
        }
        let own_site_sig = inp
            .call_sites
            .and_then(|sites| sites.lookup(inp.returns_to, inp.last_recomp_block));
        if let Some(site_sig) = own_site_sig {
            site_known = true;
            site_values.reserve(site_sig.slots.len());
            for (position, slot) in site_sig.slots.iter().enumerate() {
                let raw = if position < 4 {
                    if slot.kind == SlotKind::Float {
                        inp.xmms[position]
                    } else {
                        inp.ints[position]
                    }
                } else if let Some(&v) = raw_stack.get(position - 4) {
                    v
                } else {
                    read_stack_u64(inp.rsp.wrapping_add(8 + 8 * position as u64))
                };
                let mask = if slot.bits >= 64 {
                    u64::MAX
                } else {
                    (1u64 << slot.bits) - 1
                };
                let masked = raw & mask;
                if slot.kind == SlotKind::Int && slot.bits == 64 {
                    let cap = site_sig
                        .stack_write_caps
                        .get(position)
                        .copied()
                        .unwrap_or(24) as usize;
                    pointers.push(masked, cap);
                    pointers.place(position, masked);
                }
                site_values.push(masked);
            }
            if site_sig.slots.is_empty() {
                pointers.push(inp.entry_arg0, 24);
            }
            site_arguments = site_sig.slots.clone();
            site_stack_write_caps = site_sig.stack_write_caps.clone();
        } else if let Some(hint) = inp.indirect_hint.filter(|h| h.target == inp.target) {
            for (position, slot) in hint.slots.iter().enumerate() {
                let raw = if position < 4 {
                    if slot.kind == SlotKind::Float {
                        inp.xmms[position]
                    } else {
                        inp.ints[position]
                    }
                } else if let Some(&v) = raw_stack.get(position - 4) {
                    v
                } else {
                    read_stack_u64(inp.rsp.wrapping_add(8 + 8 * position as u64))
                };
                let mask = if slot.bits >= 64 {
                    u64::MAX
                } else {
                    (1u64 << slot.bits) - 1
                };
                let masked = raw & mask;
                if slot.kind == SlotKind::Int && slot.bits == 64 {
                    let cap = hint.stack_write_caps.get(position).copied().unwrap_or(24) as usize;
                    pointers.push(masked, cap);
                    pointers.place(position, masked);
                }
            }
            if hint.slots.is_empty() {
                pointers.push(inp.entry_arg0, 24);
            }
        } else {
            for &val in &inp.ints {
                pointers.push(val, 24);
            }
        }
    }

    let call = Call {
        target: inp.target,
        arguments,
        values,
        loose,
        site_known,
        site_arguments,
        site_stack_write_caps,
        site_values,
        raw_ints: inp.ints,
        raw_xmms: inp.xmms,
        raw_stack,
    };
    (call, pointers)
}

/// One candidate 24-byte pointer-argument stand-in memory fill.
#[derive(Clone, Copy, Default)]
pub(in crate::engines::emulator) struct StandInMemWrite {
    pub(in crate::engines::emulator) addr: u64,
    pub(in crate::engines::emulator) cap: usize,
    pub(in crate::engines::emulator) in_stack: bool,
    pub(in crate::engines::emulator) bytes: [u8; 24],
}

/// Complete register and memory side effects synthesized for one returning stand-in call.
pub(in crate::engines::emulator) struct StandInEffects {
    pub(in crate::engines::emulator) rax: u64,
    pub(in crate::engines::emulator) xmm0: u64,
    pub(in crate::engines::emulator) trace_return: CallReturn,
    pub(in crate::engines::emulator) garbage: [u64; 4],
    pub(in crate::engines::emulator) preserved: u16,
    pub(in crate::engines::emulator) r10_poison: Option<u64>,
    pub(in crate::engines::emulator) r11_poison: Option<u64>,
    pub(in crate::engines::emulator) xmm_poisons: [Option<u64>; 5],
    mem_writes_buf: [StandInMemWrite; 16],
    mem_writes_len: usize,
    mem_writes_overflow: Vec<StandInMemWrite>,
    /// A cell outside the stack the call changes: its address, the bytes, and how many of them.
    pub(in crate::engines::emulator) field_write: Option<(u64, [u8; 8], usize)>,
}

impl StandInEffects {
    pub(in crate::engines::emulator) fn mem_writes(
        &self,
    ) -> impl Iterator<Item = StandInMemWrite> + '_ {
        self.mem_writes_buf[..self.mem_writes_len]
            .iter()
            .chain(self.mem_writes_overflow.iter())
            .copied()
    }
}

/// Computes deterministic return values, volatile register poisons, pointer-argument out-writes,
/// and optional first-arg object field mutation for one returning stand-in call.
#[allow(clippy::too_many_arguments)]
pub(in crate::engines::emulator) fn compute_stand_in_effects(
    values: &ValueSource,
    number: usize,
    sig: Option<&Signature>,
    preserved: u16,
    call_override: Option<CallOverride>,
    pointers: &StandInPointers,
    entry_arg0: u64,
    field_offsets: &[u64],
) -> StandInEffects {
    let seed = values.seed;
    let mut rng = Rng::new((seed << 20) ^ (number as u64).wrapping_mul(2654435761) ^ 0x5bd1);
    let (kind, bits) = sig
        .map(|s| (s.result.kind, s.result.bits))
        .unwrap_or((SlotKind::Int, 64));
    let rax = {
        let width = if kind == SlotKind::Int && bits != 0 {
            bits
        } else {
            64
        };
        let mask = if width >= 64 {
            u64::MAX
        } else {
            (1u64 << width) - 1
        };
        if let Some(ov_rax) = call_override.and_then(|ov| ov.rax) {
            ov_rax & mask
        } else if let Some(signed) = sig
            .is_none()
            .then(|| values.signed_result(&mut rng))
            .flatten()
        {
            signed
        } else {
            values.typed(&mut rng, SlotKind::Int, width)
        }
    };
    let xmm0 = if let Some(ov_xmm) = call_override.and_then(|ov| ov.xmm0) {
        ov_xmm
    } else {
        float_bits(
            ValueSource::any_float(&mut rng),
            if kind == SlotKind::Float { bits } else { 32 },
        )
    };
    let trace_return = CallReturn {
        rax,
        xmm0,
        kind,
        bits,
    };

    let garbage: [u64; 4] = std::array::from_fn(|position| {
        0xbad0_0000_0000_0000 | ((number as u64) << 16) | INT_POISON_TAGS[position]
    });
    let r10_poison = (preserved & VOL_R10 == 0)
        .then_some(0xbad1_0000_0000_0000 | ((number as u64) << 16) | R10_POISON_TAG);
    let r11_poison = (preserved & VOL_R11 == 0)
        .then_some(0xbad1_0000_0000_0000 | ((number as u64) << 16) | R11_POISON_TAG);
    let xmm_poisons: [Option<u64>; 5] = std::array::from_fn(|idx| {
        let (tag, bit) = XMM_POISON_TAGS[idx];
        (preserved & bit == 0).then_some(0x7fc0_bad0_0000_0000 | tag)
    });

    let out_qword = call_override.and_then(|ov| ov.out_first_qword);
    let mut mem_writes_buf = [StandInMemWrite::default(); 16];
    let mut mem_writes_len = 0usize;
    let mut mem_writes_overflow = Vec::new();
    for (addr, cap) in pointers.iter() {
        let in_stack = (STACK_LOW..STACK_TOP - 64).contains(&addr);
        if !((ARENA..ARENA + (1 << 40)).contains(&addr) || in_stack) {
            continue;
        }
        if out_qword.is_none() && !in_stack && rng.chance(0.5) {
            continue;
        }
        let mut bytes = [0u8; 24];
        bytes[0..8].copy_from_slice(&values.slot(&mut rng));
        bytes[8..16].copy_from_slice(&values.slot(&mut rng));
        bytes[16..24].copy_from_slice(&values.slot(&mut rng));
        if let Some(qword) = out_qword {
            bytes[0..8].copy_from_slice(&qword.to_le_bytes());
        }
        let item = StandInMemWrite {
            addr,
            cap,
            in_stack,
            bytes,
        };
        if mem_writes_len < mem_writes_buf.len() {
            mem_writes_buf[mem_writes_len] = item;
            mem_writes_len += 1;
        } else {
            mem_writes_overflow.push(item);
        }
    }

    // A real callee can fill an object on the caller's stack that it gets by pointer, far past
    // the first 24 bytes. The search asks for one field at a time; it comes last so the plain
    // 24-byte fill above cannot replace it.
    if let Some(field) = call_override.and_then(|ov| ov.out_field) {
        let object = match usize::from(field.position) {
            position @ 0..=3 => pointers.ints[position],
            position @ 4..=7 => pointers.stack_ptrs[position - 4],
            _ => 0,
        };
        let addr = object.wrapping_add(u64::from(field.offset));
        let on_stack = |va: u64| (STACK_LOW..STACK_TOP - 64).contains(&va);
        if on_stack(object) && on_stack(addr) {
            let mut bytes = [0u8; 24];
            bytes[0..8].copy_from_slice(&field.value.to_le_bytes());
            let item = StandInMemWrite {
                addr,
                cap: usize::from(field.width.clamp(1, 8)),
                in_stack: true,
                bytes,
            };
            if mem_writes_len < mem_writes_buf.len() {
                mem_writes_buf[mem_writes_len] = item;
                mem_writes_len += 1;
            } else {
                mem_writes_overflow.push(item);
            }
        }
    }

    // A real callee can change the object the function works on: now and then one of the fields
    // the function touches gets a new value, so code that re-reads a field after a call runs.
    // The search can ask for one cell and one value instead.
    let asked = call_override
        .and_then(|ov| ov.cell_write)
        .filter(|cell| !(STACK_LOW..STACK_TOP).contains(&cell.addr));
    let field_write = if let Some(cell) = asked {
        let width = usize::from(cell.width.clamp(1, 8));
        Some((cell.addr, cell.value.to_le_bytes(), width))
    } else if !field_offsets.is_empty() && (ARENA..ARENA + (1 << 40)).contains(&entry_arg0) {
        let mut field_rng =
            Rng::new((seed << 20) ^ (number as u64).wrapping_mul(2654435761) ^ FIELD_CHANGE_STREAM);
        if field_rng.chance(FIELD_CHANGE_CHANCE) {
            let offset = *field_rng.pick(field_offsets);
            let value = values.slot(&mut field_rng);
            Some((entry_arg0.wrapping_add(offset), value, 8))
        } else {
            None
        }
    } else {
        None
    };

    StandInEffects {
        rax,
        xmm0,
        trace_return,
        garbage,
        preserved,
        r10_poison,
        r11_poison,
        xmm_poisons,
        mem_writes_buf,
        mem_writes_len,
        mem_writes_overflow,
        field_write,
    }
}
