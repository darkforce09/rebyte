//! Structured [`Divergence`] construction from traced orig and recomp runs.

use std::collections::{HashMap, HashSet};

use super::super::runner::report::{Divergence, DivergenceKind};
use super::super::runner::run_diff::differences_with_options;
use super::call_lines::{earliest_write_order, first_call_divergence, format_call_window};
use super::value_format::{
    format_bytes_value, format_float32_hint, format_value, is_arena_ptr, label_address,
};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::binary::signature::{Signature, SlotKind};
use crate::engines::emulator::{InputArg, Status, TracedRun};

/// Builds a rich [`Divergence`] report from traced runs of the orig and our candidate.
pub fn build_divergence(
    orig_image: &OrigImage,
    orig: &TracedRun,
    recomp: &TracedRun,
    own: Option<&Signature>,
    addr_names: &HashMap<u64, String>,
) -> Divergence {
    build_divergence_with_strict(orig_image, orig, recomp, own, addr_names, false)
}

/// Like [`build_divergence`], enforcing strict IEEE-754 float comparison when `strict_float` is set.
pub(super) fn build_divergence_with_strict(
    orig_image: &OrigImage,
    orig: &TracedRun,
    recomp: &TracedRun,
    own: Option<&Signature>,
    addr_names: &HashMap<u64, String>,
    strict_float: bool,
) -> Divergence {
    let param_labels = own.map(Signature::param_labels).unwrap_or_default();
    let is_member = own.is_some_and(Signature::is_member);
    let mut ptr_bases: Vec<(u64, String)> = Vec::new();
    for arg in &orig.inputs {
        if arg.kind == SlotKind::Int && arg.bits == 64 && is_arena_ptr(arg.value) {
            let short = if arg.index == 0 && is_member {
                "this".to_string()
            } else if let Some(lbl) = param_labels.get(arg.index)
                && lbl.starts_with("ret*")
            {
                "ret*".to_string()
            } else {
                format!("arg{}", arg.index + 1)
            };
            ptr_bases.push((arg.value, short));
        }
    }

    let inputs: Vec<String> = orig
        .inputs
        .iter()
        .map(|arg: &InputArg| {
            let role = param_labels
                .get(arg.index)
                .cloned()
                .unwrap_or_else(|| format!("arg{}", arg.index + 1));
            let val = format_value(
                arg.kind, arg.bits, arg.value, &ptr_bases, orig_image, addr_names, true,
            );
            format!("{} ({role}) = {val}", arg.location)
        })
        .collect();

    // Prioritize reads from input pointers, then writable orig globals, then other reads.
    let mut ranked_reads: Vec<(u8, usize, String)> = orig
        .reads
        .iter()
        .enumerate()
        .map(|(order, read)| {
            let near_ptr = ptr_bases
                .iter()
                .any(|(base, _)| read.address >= *base && read.address - *base < 0x10000);
            let writable_global = orig_image
                .section_of(read.address)
                .is_some_and(|sec| sec.writable);
            let rank = if near_ptr {
                0
            } else if writable_global {
                1
            } else {
                2
            };
            let loc = label_address(read.address, &ptr_bases, orig_image, addr_names);
            let val = match read.size {
                1 => format!("{:#04x}", read.value & 0xff),
                2 => format!("{:#06x}", read.value & 0xffff),
                4 => {
                    let v = read.value as u32;
                    if let Some(hint) = format_float32_hint(v) {
                        format!("{v:#010x} ({hint})")
                    } else {
                        let s = v as i32;
                        if s != 0 && (-1_000_000..=1_000_000).contains(&s) {
                            format!("{v:#010x} ({s})")
                        } else {
                            format!("{v:#010x}")
                        }
                    }
                }
                8 => {
                    if is_arena_ptr(read.value) || addr_names.contains_key(&read.value) {
                        let lbl = label_address(read.value, &ptr_bases, orig_image, addr_names);
                        format!("{:#018x} ({lbl})", read.value)
                    } else {
                        format!("{:#018x}", read.value)
                    }
                }
                _ => format!("{:#x}", read.value),
            };
            (rank, order, format!("{loc} ({}B) = {val}", read.size))
        })
        .collect();
    ranked_reads.sort_by_key(|(rank, order, _)| (*rank, *order));
    let memory_reads: Vec<String> = ranked_reads
        .into_iter()
        .take(16)
        .map(|(_, _, line)| line)
        .collect();

    let call_diff = first_call_divergence(
        &orig.run.calls,
        &recomp.run.calls,
        &ptr_bases,
        orig_image,
        addr_names,
        strict_float,
    );

    // Coalesce differing written bytes into 1..=8 byte chunks sorted by execution order.
    let mut wrong_addrs: Vec<u64> = orig
        .run
        .writes
        .keys()
        .chain(recomp.run.writes.keys())
        .collect::<HashSet<u64>>()
        .into_iter()
        .filter(|addr| orig.run.writes.get(addr) != recomp.run.writes.get(addr))
        .collect();
    wrong_addrs.sort_unstable();
    let mut chunks: Vec<(u64, usize)> = Vec::new();
    for addr in wrong_addrs {
        if let Some((start, len)) = chunks.last_mut()
            && *start + *len as u64 == addr
            && *len < 8
        {
            *len += 1;
        } else {
            chunks.push((addr, 1));
        }
    }
    let mut ordered_writes: Vec<(usize, usize, u64, String)> = chunks
        .into_iter()
        .map(|(start, len)| {
            let g_ord = earliest_write_order(&orig.writes_ordered, start, len);
            let o_ord = earliest_write_order(&recomp.writes_ordered, start, len);
            let (after_calls, seq) = match (g_ord, o_ord) {
                (Some(a), Some(b)) => a.min(b),
                (Some(a), None) => a,
                (None, Some(b)) => b,
                (None, None) => (usize::MAX, usize::MAX),
            };
            let timing = if after_calls == usize::MAX {
                String::new()
            } else if after_calls == 0 {
                ", before any call".to_string()
            } else {
                format!(", after call #{after_calls}")
            };
            let loc = label_address(start, &ptr_bases, orig_image, addr_names);
            let ours_val = format_bytes_value(
                &recomp.run.writes,
                start,
                len,
                &ptr_bases,
                orig_image,
                addr_names,
            );
            let game_val = format_bytes_value(
                &orig.run.writes,
                start,
                len,
                &ptr_bases,
                orig_image,
                addr_names,
            );
            (
                after_calls,
                seq,
                start,
                format!("{loc} ({len}B{timing}): ours {ours_val}, game {game_val}"),
            )
        })
        .collect();
    ordered_writes.sort_by_key(|(after_calls, seq, start, _)| (*after_calls, *seq, *start));
    let earliest_write_addr = ordered_writes.first().map(|(_, _, start, _)| *start);
    let earliest_write_after_calls = ordered_writes.first().map(|(ac, _, _, _)| *ac);
    let write_diffs: Vec<String> = ordered_writes
        .into_iter()
        .take(8)
        .map(|(_, _, _, line)| line)
        .collect();

    let kind = if orig.run.status != recomp.run.status {
        match (orig.run.status, recomp.run.status) {
            (Status::Hang, _) | (_, Status::Hang) => DivergenceKind::Hang,
            (Status::Fault, _) => DivergenceKind::GameFault,
            _ => DivergenceKind::OurFault,
        }
    } else if let (Some(write_ac), Some((call_idx, _))) = (earliest_write_after_calls, &call_diff)
        && write_ac <= *call_idx
        && !write_diffs.is_empty()
    {
        DivergenceKind::Write
    } else if call_diff.is_some() {
        DivergenceKind::Call
    } else if !write_diffs.is_empty() {
        DivergenceKind::Write
    } else if own.is_some_and(|own| own.result.kind != SlotKind::None) {
        DivergenceKind::Return
    } else {
        DivergenceKind::Other
    };
    let first_difference = if orig.run.status != recomp.run.status {
        format!(
            "the game's run ends {} {}, ours {} {}",
            orig.run.status, orig.run.fault, recomp.run.status, recomp.run.fault
        )
    } else if let (Some(write_ac), Some((call_idx, _))) = (earliest_write_after_calls, &call_diff)
        && write_ac <= *call_idx
        && !write_diffs.is_empty()
    {
        format!("write at {}", write_diffs[0])
    } else if let Some((_, ref desc)) = call_diff {
        desc.clone()
    } else if !write_diffs.is_empty() {
        format!("write at {}", write_diffs[0])
    } else if let Some(own) = own
        && own.result.kind != SlotKind::None
    {
        let (kind, bits) = (own.result.kind, own.result.bits);
        let (o_raw, g_raw) = if kind == SlotKind::Float {
            (recomp.run.xmm0, orig.run.xmm0)
        } else {
            (recomp.run.rax, orig.run.rax)
        };
        let mask = if bits >= 64 {
            u64::MAX
        } else {
            (1u64 << bits) - 1
        };
        let ours_val = format_value(
            kind,
            bits,
            o_raw & mask,
            &ptr_bases,
            orig_image,
            addr_names,
            false,
        );
        let game_val = format_value(
            kind,
            bits,
            g_raw & mask,
            &ptr_bases,
            orig_image,
            addr_names,
            false,
        );
        format!("return value: ours {ours_val}, game {game_val}")
    } else {
        differences_with_options(&orig.run, &recomp.run, own, strict_float)
            .into_iter()
            .next()
            .unwrap_or_else(|| "behavior differs".to_string())
    };

    let (orig_calls, recomp_calls) = match &call_diff {
        Some((div_idx, _)) => (
            format_call_window(
                &orig.run.calls,
                Some(&recomp.run.calls),
                &orig.call_returns,
                *div_idx,
                Some(*div_idx),
                &ptr_bases,
                orig_image,
                addr_names,
            ),
            format_call_window(
                &recomp.run.calls,
                None,
                &recomp.call_returns,
                *div_idx,
                Some(*div_idx),
                &ptr_bases,
                orig_image,
                addr_names,
            ),
        ),
        None => {
            let cap = earliest_write_after_calls
                .filter(|&ac| ac != usize::MAX && ac > 0)
                .map(|ac| ac - 1)
                .unwrap_or_else(|| orig.run.calls.len().saturating_sub(1));
            let gc = if orig.run.calls.is_empty() {
                Vec::new()
            } else {
                format_call_window(
                    &orig.run.calls,
                    Some(&recomp.run.calls),
                    &orig.call_returns,
                    cap,
                    None,
                    &ptr_bases,
                    orig_image,
                    addr_names,
                )
            };
            (gc, Vec::new())
        }
    };

    let slice_target = if let (Some(write_ac), Some((call_idx, _))) =
        (earliest_write_after_calls, &call_diff)
        && write_ac <= *call_idx
        && let Some(addr) = earliest_write_addr
    {
        Some(crate::engines::emulator::SliceTarget::Mem(addr))
    } else if let Some((call_idx, _)) = &call_diff {
        Some(crate::engines::emulator::SliceTarget::CallArg {
            call_index: *call_idx,
            reg: 1, // RCX (primary first integer arg / `this` in Win64)
        })
    } else if let Some(addr) = earliest_write_addr {
        Some(crate::engines::emulator::SliceTarget::Mem(addr))
    } else if let Some(own_sig) = own
        && own_sig.result.kind != SlotKind::None
    {
        let reg = if own_sig.result.kind == SlotKind::Float {
            16 // XMM0
        } else {
            0 // RAX
        };
        Some(crate::engines::emulator::SliceTarget::Reg(reg))
    } else {
        None
    };

    let format_slice = |steps: &[crate::engines::emulator::ExecTraceStep]| -> Vec<String> {
        let Some(target) = slice_target else {
            return Vec::new();
        };
        crate::engines::emulator::backward_slice_steps(steps, target, 10)
            .into_iter()
            .map(|st| {
                let dis = if orig_image.section_of(st.va).is_some() {
                    crate::engines::binary::disasm::listing(orig_image, st.va, usize::from(st.len))
                        .ok()
                        .and_then(|(s, _)| s.lines().next().map(str::to_string))
                } else {
                    None
                };
                let head = dis.unwrap_or_else(|| format!("{:#x}", st.va));
                if st.mem_write_addr != 0 {
                    format!(
                        "{head}  ; store [{}] = {:#x}",
                        label_address(st.mem_write_addr, &ptr_bases, orig_image, addr_names),
                        st.rhs_val
                    )
                } else if st.mem_read_addr != 0 {
                    format!(
                        "{head}  ; load [{}]",
                        label_address(st.mem_read_addr, &ptr_bases, orig_image, addr_names)
                    )
                } else {
                    format!("{head}  ; val={:#x}", st.lhs_val)
                }
            })
            .collect()
    };

    let orig_slice = format_slice(&orig.exec_steps);
    let recomp_slice = format_slice(&recomp.exec_steps);
    let region_checkpoints = super::checkpoints::build_region_checkpoints(orig, recomp, kind);

    Divergence {
        inputs,
        memory_reads,
        orig_calls,
        recomp_calls,
        first_difference,
        kind,
        write_diffs,
        orig_slice,
        recomp_slice,
        region_checkpoints,
    }
}
