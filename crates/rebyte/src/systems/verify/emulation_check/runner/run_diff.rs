//! Per-run result comparison between orig and recomp executions.

use std::collections::HashSet;

use crate::engines::binary::signature::{Signature, Slot, SlotKind};
use crate::engines::emulator::seeded_values::is_nan;
use crate::engines::emulator::{Call, Run, WriteMap};

/// The name the compiler calls its stack probe by.
pub(in crate::systems::verify::emulation_check) const STACK_PROBE_NAME: &str = "__chkstk";

pub(in crate::systems::verify::emulation_check) fn on_stack(value: u64) -> bool {
    const STACK_LOW: u64 = 0x7f00_0000_0000;
    const STACK_SIZE: u64 = 0x20_0000;
    (STACK_LOW..STACK_LOW + STACK_SIZE).contains(&value)
}

/// Extracts and masks the `position`-th Win64 ABI argument value of `slot` from an
/// indirect call's raw register and stack snapshots.
pub(in crate::systems::verify::emulation_check) fn indirect_slot_value(
    call: &Call,
    position: usize,
    slot: Slot,
) -> Option<u64> {
    let raw = if position < 4 {
        if slot.kind == SlotKind::Float {
            call.raw_xmms[position]
        } else {
            call.raw_ints[position]
        }
    } else {
        *call.raw_stack.get(position - 4)?
    };
    let mask = if slot.bits >= 64 {
        u64::MAX
    } else {
        (1u64 << slot.bits) - 1
    };
    Some(raw & mask)
}

pub(in crate::systems::verify::emulation_check) fn slot_location(
    position: usize,
    kind: SlotKind,
) -> String {
    match (position, kind) {
        (0, SlotKind::Float) => "xmm0".to_string(),
        (1, SlotKind::Float) => "xmm1".to_string(),
        (2, SlotKind::Float) => "xmm2".to_string(),
        (3, SlotKind::Float) => "xmm3".to_string(),
        (0, _) => "rcx".to_string(),
        (1, _) => "rdx".to_string(),
        (2, _) => "r8".to_string(),
        (3, _) => "r9".to_string(),
        (p, _) => format!("stack+{:#x}", 8 + 8 * p),
    }
}

fn f32_ulp_distance(a: u32, b: u32) -> Option<u32> {
    if is_nan(u64::from(a), 32) || is_nan(u64::from(b), 32) {
        return None;
    }
    if f32::from_bits(a).is_infinite() || f32::from_bits(b).is_infinite() {
        return None;
    }
    let ord = |bits: u32| -> u32 {
        if (bits & 0x8000_0000) != 0 {
            !bits
        } else {
            bits ^ 0x8000_0000
        }
    };
    Some(ord(a).abs_diff(ord(b)))
}

fn f64_ulp_distance(a: u64, b: u64) -> Option<u64> {
    if is_nan(a, 64) || is_nan(b, 64) {
        return None;
    }
    if f64::from_bits(a).is_infinite() || f64::from_bits(b).is_infinite() {
        return None;
    }
    let ord = |bits: u64| -> u64 {
        if (bits & 0x8000_0000_0000_0000) != 0 {
            !bits
        } else {
            bits ^ 0x8000_0000_0000_0000
        }
    };
    Some(ord(a).abs_diff(ord(b)))
}

/// Formats bit-exact IEEE-754 float/double mismatch details (hex bits, decoded values, ULP or kind).
pub(in crate::systems::verify::emulation_check) fn format_strict_float_detail(
    ours: u64,
    game: u64,
    bits: u32,
) -> String {
    if bits <= 32 {
        let o = ours as u32;
        let g = game as u32;
        let of = f32::from_bits(o);
        let gf = f32::from_bits(g);
        let tag = if (o ^ g) == 0x8000_0000 && (o & 0x7fff_ffff) == 0 {
            "signed-zero mismatch".to_string()
        } else if is_nan(ours, 32) && is_nan(game, 32) {
            "NaN payload/sign mismatch".to_string()
        } else if let Some(ulps) = f32_ulp_distance(o, g) {
            format!("{ulps} ULP")
        } else {
            "non-finite mismatch".to_string()
        };
        format!("{o:#010x} ({of}f) vs game {g:#010x} ({gf}f) [strict-float: {tag}]")
    } else {
        let of = f64::from_bits(ours);
        let gf = f64::from_bits(game);
        let tag = if (ours ^ game) == 0x8000_0000_0000_0000 && (ours & 0x7fff_ffff_ffff_ffff) == 0 {
            "signed-zero mismatch".to_string()
        } else if is_nan(ours, 64) && is_nan(game, 64) {
            "NaN payload/sign mismatch".to_string()
        } else if let Some(ulps) = f64_ulp_distance(ours, game) {
            format!("{ulps} ULP")
        } else {
            "non-finite mismatch".to_string()
        };
        format!("{ours:#018x} ({of}) vs game {game:#018x} ({gf}) [strict-float: {tag}]")
    }
}

fn float_differs(ours: u64, game: u64, bits: u32, strict_float: bool) -> bool {
    if ours == game {
        return false;
    }
    if strict_float {
        return true;
    }
    !(is_nan(ours, bits) && is_nan(game, bits))
}

/// What differs between the orig's run and recomp, as model feedback.
/// Compares two completed emulation runs and returns descriptions of any differences.
pub fn differences(orig: &Run, recomp: &Run, own: Option<&Signature>) -> Vec<String> {
    differences_with_options(orig, recomp, own, false)
}

/// Like [`differences`], enforcing bit-exact IEEE-754 float/double equality (rejecting `-0.0`
/// vs `+0.0` and differing NaN sign/payload bits) when `strict_float` is `true`.
pub fn differences_with_options(
    orig: &Run,
    recomp: &Run,
    own: Option<&Signature>,
    strict_float: bool,
) -> Vec<String> {
    let mut found = Vec::new();
    if orig.status != recomp.status {
        return vec![format!(
            "the game's run ends {} {}, ours {} {}",
            orig.status, orig.fault, recomp.status, recomp.fault
        )];
    }
    if let Some(own) = own
        && own.result.kind != SlotKind::None
    {
        let (kind, bits) = (own.result.kind, own.result.bits);
        let (ours_value, game_value) = if kind == SlotKind::Float {
            (recomp.xmm0, orig.xmm0)
        } else {
            (recomp.rax, orig.rax)
        };
        let mask = if bits >= 64 {
            u64::MAX
        } else {
            (1 << bits) - 1
        };
        let ours_masked = ours_value & mask;
        let game_masked = game_value & mask;
        let differs = if kind == SlotKind::Float {
            float_differs(ours_masked, game_masked, bits, strict_float)
        } else {
            ours_masked != game_masked
        };
        if differs {
            if kind == SlotKind::Float && strict_float {
                found.push(format!(
                    "returns {}",
                    format_strict_float_detail(ours_masked, game_masked, bits)
                ));
            } else {
                found.push(format!(
                    "returns {ours_masked:#x}, the game returns {game_masked:#x}"
                ));
            }
        }
    }
    if orig.calls.len() != recomp.calls.len() {
        let show = |calls: &[Call]| {
            calls
                .iter()
                .take(8)
                .map(|call| format!("{:#x}", call.target))
                .collect::<Vec<_>>()
                .join(", ")
        };
        found.push(format!(
            "makes {} calls, the game {}: ours [{}], game [{}]",
            recomp.calls.len(),
            orig.calls.len(),
            show(&recomp.calls),
            show(&orig.calls)
        ));
    }
    for (number, (orig, recomp)) in orig.calls.iter().zip(recomp.calls.iter()).enumerate() {
        if orig.target != recomp.target {
            found.push(format!(
                "call {} goes to {:#x}, the game's to {:#x}",
                number + 1,
                recomp.target,
                orig.target
            ));
            break;
        }
        if !orig.arguments.is_empty() {
            for (position, ((slot, a), b)) in orig
                .arguments
                .iter()
                .zip(orig.values.iter())
                .zip(recomp.values.iter())
                .enumerate()
            {
                let differs = if slot.kind == SlotKind::Float {
                    float_differs(*b, *a, slot.bits, strict_float)
                } else {
                    a != b && !(on_stack(*a) && on_stack(*b))
                };
                if differs {
                    if slot.kind == SlotKind::Float && strict_float {
                        found.push(format!(
                            "call {} to {:#x}: argument {} is {}",
                            number + 1,
                            recomp.target,
                            position + 1,
                            format_strict_float_detail(*b, *a, slot.bits)
                        ));
                    } else {
                        found.push(format!(
                            "call {} to {:#x}: argument {} is {b:#x}, the game passes {a:#x}",
                            number + 1,
                            recomp.target,
                            position + 1
                        ));
                    }
                }
            }
        } else if recomp.site_known {
            // Indirect call whose full signature was recovered from CodeView S_CALLSITEINFO (M6).
            // A known 0-argument indirect call has empty `site_arguments` and must not compare `rcx`.
            for (position, &slot) in recomp.site_arguments.iter().enumerate() {
                if let (Some(a), Some(b)) = (
                    indirect_slot_value(orig, position, slot),
                    recomp
                        .site_values
                        .get(position)
                        .copied()
                        .or_else(|| indirect_slot_value(recomp, position, slot)),
                ) {
                    let differs = if slot.kind == SlotKind::Float {
                        float_differs(b, a, slot.bits, strict_float)
                    } else {
                        a != b && !(on_stack(a) && on_stack(b))
                    };
                    if differs {
                        if slot.kind == SlotKind::Float && strict_float {
                            found.push(format!(
                                "call {} to {:#x} (indirect): argument {} ({}) is {}",
                                number + 1,
                                recomp.target,
                                position + 1,
                                slot_location(position, slot.kind),
                                format_strict_float_detail(b, a, slot.bits)
                            ));
                        } else {
                            found.push(format!(
                                "call {} to {:#x} (indirect): argument {} ({}) is {b:#x}, the game passes {a:#x}",
                                number + 1,
                                recomp.target,
                                position + 1,
                                slot_location(position, slot.kind)
                            ));
                        }
                    }
                }
            }
        } else if let ((a, _), (b, _)) = (orig.loose[0], recomp.loose[0])
            && a != b
            && !(on_stack(a) && on_stack(b))
        {
            // Fallback when neither a direct signature nor CodeView call-site info is available.
            found.push(format!(
                "call {} to {:#x} (signature unknown): rcx is {b:#x}, the game's {a:#x}",
                number + 1,
                recomp.target
            ));
        }
    }
    if orig.writes != recomp.writes {
        let mut wrong: Vec<u64> = orig
            .writes
            .keys()
            .chain(recomp.writes.keys())
            .collect::<HashSet<u64>>()
            .into_iter()
            .filter(|address| orig.writes.get(address) != recomp.writes.get(address))
            .collect();
        wrong.sort_unstable();
        let show = |writes: &WriteMap, address: u64| {
            writes
                .get(&address)
                .map(|byte| byte.to_string())
                .unwrap_or_else(|| "unwritten".to_string())
        };
        let shown = wrong
            .iter()
            .take(6)
            .map(|address| {
                format!(
                    "{address:#x}: ours {}, game {}",
                    show(&recomp.writes, *address),
                    show(&orig.writes, *address)
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        found.push(format!(
            "{} bytes of memory end different ({shown})",
            wrong.len()
        ));
    }
    found
}
