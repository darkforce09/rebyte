//! Call formatting, argument comparison, and memory-write window extraction for divergence diagnostics.

use std::collections::HashMap;

use super::super::runner::run_diff::{indirect_slot_value, on_stack, slot_location};
use super::value_format::{format_value, label_address};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::signature::{Slot, SlotKind};
use crate::engines::emulator::seeded_values::is_nan;
use crate::engines::emulator::{Call, CallReturn, WriteEvent};

#[allow(clippy::too_many_arguments)]
pub(super) fn format_call_line(
    index: usize,
    call: &Call,
    site_override: Option<&[Slot]>,
    ret: Option<&CallReturn>,
    ptr_bases: &[(u64, String)],
    orig_image: &OrigImage,
    addr_names: &HashMap<u64, String>,
    diverges: bool,
) -> String {
    let target = if let Some(name) = addr_names.get(&call.target) {
        format!("{:#x} ({name})", call.target)
    } else {
        format!("{:#x}", call.target)
    };
    let args = if !call.arguments.is_empty() {
        let mut parts: Vec<String> = call
            .arguments
            .iter()
            .zip(call.values.iter())
            .take(8)
            .map(|(slot, &val)| {
                format_value(
                    slot.kind, slot.bits, val, ptr_bases, orig_image, addr_names, false,
                )
            })
            .collect();
        if call.arguments.len() > 8 {
            parts.push("...".to_string());
        }
        parts.join(", ")
    } else if call.site_known {
        let mut parts: Vec<String> = call
            .site_arguments
            .iter()
            .enumerate()
            .take(8)
            .filter_map(|(pos, &slot)| {
                let val = call
                    .site_values
                    .get(pos)
                    .copied()
                    .or_else(|| indirect_slot_value(call, pos, slot))?;
                Some(format_value(
                    slot.kind, slot.bits, val, ptr_bases, orig_image, addr_names, false,
                ))
            })
            .collect();
        if call.site_arguments.len() > 8 {
            parts.push("...".to_string());
        }
        parts.join(", ")
    } else if let Some(slots) = site_override {
        let mut parts: Vec<String> = slots
            .iter()
            .enumerate()
            .take(8)
            .filter_map(|(pos, &slot)| {
                let val = indirect_slot_value(call, pos, slot)?;
                Some(format_value(
                    slot.kind, slot.bits, val, ptr_bases, orig_image, addr_names, false,
                ))
            })
            .collect();
        if slots.len() > 8 {
            parts.push("...".to_string());
        }
        parts.join(", ")
    } else {
        let rcx = call.loose[0].0;
        let label = format_value(
            SlotKind::Int,
            64,
            rcx,
            ptr_bases,
            orig_image,
            addr_names,
            false,
        );
        format!("rcx={label}")
    };
    let ret_part = match ret {
        Some(r) if r.kind == SlotKind::None => String::new(),
        Some(r) if r.kind == SlotKind::Float => {
            format!(
                " -> {}",
                format_value(
                    SlotKind::Float,
                    r.bits,
                    r.xmm0,
                    ptr_bases,
                    orig_image,
                    addr_names,
                    false
                )
            )
        }
        Some(r) => {
            let bits = if r.bits == 0 { 64 } else { r.bits };
            let mask = if bits >= 64 {
                u64::MAX
            } else {
                (1u64 << bits) - 1
            };
            format!(
                " -> {}",
                format_value(
                    SlotKind::Int,
                    bits,
                    r.rax & mask,
                    ptr_bases,
                    orig_image,
                    addr_names,
                    false
                )
            )
        }
        None => String::new(),
    };
    let marker = if diverges { "  <-- DIVERGENCE" } else { "" };
    format!("#{} {target}({args}){ret_part}{marker}", index + 1)
}

pub(super) fn first_call_divergence(
    orig_calls: &[Call],
    recomp_calls: &[Call],
    ptr_bases: &[(u64, String)],
    orig_image: &OrigImage,
    addr_names: &HashMap<u64, String>,
    strict_float: bool,
) -> Option<(usize, String)> {
    for (idx, (orig, recomp)) in orig_calls.iter().zip(recomp_calls.iter()).enumerate() {
        if orig.target != recomp.target {
            let ours_lbl = label_address(recomp.target, ptr_bases, orig_image, addr_names);
            let game_lbl = label_address(orig.target, ptr_bases, orig_image, addr_names);
            return Some((
                idx,
                format!(
                    "call #{} goes to {ours_lbl}, the game calls {game_lbl}",
                    idx + 1
                ),
            ));
        }
        if !orig.arguments.is_empty() {
            for (pos, ((slot, &a), &b)) in orig
                .arguments
                .iter()
                .zip(orig.values.iter())
                .zip(recomp.values.iter())
                .enumerate()
            {
                if a != b
                    && (strict_float
                        || !(slot.kind == SlotKind::Float
                            && is_nan(a, slot.bits)
                            && is_nan(b, slot.bits)))
                    && !(on_stack(a) && on_stack(b))
                {
                    let target_lbl =
                        label_address(recomp.target, ptr_bases, orig_image, addr_names);
                    let ours_val = format_value(
                        slot.kind, slot.bits, b, ptr_bases, orig_image, addr_names, false,
                    );
                    let game_val = format_value(
                        slot.kind, slot.bits, a, ptr_bases, orig_image, addr_names, false,
                    );
                    return Some((
                        idx,
                        format!(
                            "call #{} to {target_lbl}: arg {} is {ours_val}, the game passes {game_val}",
                            idx + 1,
                            pos + 1
                        ),
                    ));
                }
            }
        } else if recomp.site_known {
            for (pos, &slot) in recomp.site_arguments.iter().enumerate() {
                if let (Some(a), Some(b)) = (
                    indirect_slot_value(orig, pos, slot),
                    recomp
                        .site_values
                        .get(pos)
                        .copied()
                        .or_else(|| indirect_slot_value(recomp, pos, slot)),
                ) && a != b
                    && (strict_float
                        || !(slot.kind == SlotKind::Float
                            && is_nan(a, slot.bits)
                            && is_nan(b, slot.bits)))
                    && !(on_stack(a) && on_stack(b))
                {
                    let target_lbl =
                        label_address(recomp.target, ptr_bases, orig_image, addr_names);
                    let ours_val = format_value(
                        slot.kind, slot.bits, b, ptr_bases, orig_image, addr_names, false,
                    );
                    let game_val = format_value(
                        slot.kind, slot.bits, a, ptr_bases, orig_image, addr_names, false,
                    );
                    let loc = slot_location(pos, slot.kind);
                    return Some((
                        idx,
                        format!(
                            "call #{} to {target_lbl} (indirect): arg {} ({loc}) is {ours_val}, the game passes {game_val}",
                            idx + 1,
                            pos + 1
                        ),
                    ));
                }
            }
        } else if let ((a, _), (b, _)) = (orig.loose[0], recomp.loose[0])
            && a != b
            && !(on_stack(a) && on_stack(b))
        {
            let target_lbl = label_address(recomp.target, ptr_bases, orig_image, addr_names);
            let ours_val = format_value(
                SlotKind::Int,
                64,
                b,
                ptr_bases,
                orig_image,
                addr_names,
                false,
            );
            let game_val = format_value(
                SlotKind::Int,
                64,
                a,
                ptr_bases,
                orig_image,
                addr_names,
                false,
            );
            return Some((
                idx,
                format!(
                    "call #{} to {target_lbl}: rcx is {ours_val}, the game passes {game_val}",
                    idx + 1
                ),
            ));
        }
    }
    if orig_calls.len() != recomp_calls.len() {
        let idx = orig_calls.len().min(recomp_calls.len());
        return Some((
            idx,
            if recomp_calls.len() < orig_calls.len() {
                let target_lbl =
                    label_address(orig_calls[idx].target, ptr_bases, orig_image, addr_names);
                format!(
                    "call #{}: missing call to {target_lbl} (ours makes {} calls, game makes {})",
                    idx + 1,
                    recomp_calls.len(),
                    orig_calls.len()
                )
            } else {
                let target_lbl =
                    label_address(recomp_calls[idx].target, ptr_bases, orig_image, addr_names);
                format!(
                    "call #{}: extra call to {target_lbl} (ours makes {} calls, game makes {})",
                    idx + 1,
                    recomp_calls.len(),
                    orig_calls.len()
                )
            },
        ));
    }
    None
}

pub(super) fn earliest_write_order(
    events: &[WriteEvent],
    start: u64,
    len: usize,
) -> Option<(usize, usize)> {
    let end = start.saturating_add(len as u64);
    for (seq, ev) in events.iter().enumerate() {
        let ev_end = ev.address.saturating_add(ev.size as u64);
        if ev.address < end && start < ev_end {
            return Some((ev.after_calls, seq));
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub(super) fn format_call_window(
    calls: &[Call],
    peer_calls: Option<&[Call]>,
    returns: &[CallReturn],
    limit_inclusive: usize,
    div_idx: Option<usize>,
    ptr_bases: &[(u64, String)],
    orig_image: &OrigImage,
    addr_names: &HashMap<u64, String>,
) -> Vec<String> {
    let count = calls.len().min(limit_inclusive + 1);
    if count == 0 {
        return Vec::new();
    }
    let site_for = |idx: usize, call: &Call| -> Option<&[Slot]> {
        peer_calls
            .and_then(|peers| peers.get(idx))
            .filter(|peer| peer.target == call.target && peer.site_known)
            .map(|peer| peer.site_arguments.as_slice())
    };
    let mut lines = Vec::new();
    if count <= 16 {
        for (idx, call) in calls.iter().enumerate().take(count) {
            lines.push(format_call_line(
                idx,
                call,
                site_for(idx, call),
                returns.get(idx),
                ptr_bases,
                orig_image,
                addr_names,
                div_idx == Some(idx),
            ));
        }
    } else {
        for (idx, call) in calls.iter().enumerate().take(4) {
            lines.push(format_call_line(
                idx,
                call,
                site_for(idx, call),
                returns.get(idx),
                ptr_bases,
                orig_image,
                addr_names,
                div_idx == Some(idx),
            ));
        }
        lines.push(format!("... ({} calls omitted) ...", count - 16));
        for (idx, call) in calls.iter().enumerate().take(count).skip(count - 12) {
            lines.push(format_call_line(
                idx,
                call,
                site_for(idx, call),
                returns.get(idx),
                ptr_bases,
                orig_image,
                addr_names,
                div_idx == Some(idx),
            ));
        }
    }
    lines
}
