//! Aligns trace-only `FastVM` [`RegionCheckpoint`] and [`HangHotLoop`] records between `orig`
//! and `recomp` runs to localize the first diverging region or infinite loop (`<= 6` lines).

use super::super::runner::report::DivergenceKind;
use crate::engines::emulator::{HangHotLoop, RegionCheckpoint, Status, TracedRun};

const GPR_NAMES: [&str; 16] = [
    "rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12", "r13",
    "r14", "r15",
];

fn format_hang_loop(side: &str, h: &HangHotLoop) -> String {
    let reg_note = if let Some(&name) = GPR_NAMES.get(usize::from(h.induction_reg)) {
        format!(", induction/exit reg {name}={:#x}", h.induction_val)
    } else {
        String::new()
    };
    format!(
        "Hang localized in {side} loop {:#x} -> {:#x} ({} iterations){reg_note}",
        h.target_va, h.latch_va, h.iterations
    )
}

fn checkpoints_match(a: &RegionCheckpoint, b: &RegionCheckpoint) -> bool {
    a.call_index == b.call_index && a.write_count == b.write_count && a.write_hash == b.write_hash
}

/// Produces up to 6 concise region-checkpoint / hang-loop localization lines comparing
/// `orig` against `recomp`.
pub(super) fn build_region_checkpoints(
    orig: &TracedRun,
    recomp: &TracedRun,
    kind: DivergenceKind,
) -> Vec<String> {
    let mut out = Vec::new();

    if kind == DivergenceKind::Hang {
        let mut any_loop = false;
        if recomp.run.status == Status::Hang {
            for h in recomp.hang_loops.iter().take(2) {
                out.push(format_hang_loop("our", h));
                any_loop = true;
            }
        }
        if orig.run.status == Status::Hang {
            for h in orig.hang_loops.iter().take(2) {
                out.push(format_hang_loop("game", h));
                any_loop = true;
            }
        }
        if !any_loop {
            for h in recomp.hang_loops.iter().chain(&orig.hang_loops).take(2) {
                let side = if recomp.run.status == Status::Hang {
                    "our"
                } else {
                    "game"
                };
                out.push(format_hang_loop(side, h));
            }
        }
    }

    let o_cps = &orig.checkpoints;
    let r_cps = &recomp.checkpoints;
    if o_cps.is_empty() && r_cps.is_empty() {
        out.truncate(6);
        return out;
    }

    let shared = o_cps.len().min(r_cps.len());
    let mut matching = 0usize;
    while matching < shared && checkpoints_match(&o_cps[matching], &r_cps[matching]) {
        matching += 1;
    }

    if matching < shared {
        if matching > 0 {
            let prev_o = &o_cps[matching - 1];
            let prev_r = &r_cps[matching - 1];
            out.push(format!(
                "Last matching checkpoint #{} (orig {:#x}, recomp {:#x}): after {} call(s), {} write(s)",
                matching - 1,
                prev_o.block_va,
                prev_r.block_va,
                prev_o.call_index,
                prev_o.write_count
            ));
        }
        let o = &o_cps[matching];
        let r = &r_cps[matching];
        out.push(format!(
            "Checkpoint #{matching} (orig {:#x}, recomp {:#x}): registers/writes diverged after {matching} matching checkpoints (orig: calls={}, writes={}, hash={:#x}; recomp: calls={}, writes={}, hash={:#x})",
            o.block_va,
            r.block_va,
            o.call_index,
            o.write_count,
            o.write_hash,
            r.call_index,
            r.write_count,
            r.write_hash
        ));
    } else if o_cps.len() != r_cps.len() {
        if matching > 0 {
            let prev_o = &o_cps[matching - 1];
            let prev_r = &r_cps[matching - 1];
            out.push(format!(
                "Last matching checkpoint #{} (orig {:#x}, recomp {:#x}): after {} call(s), {} write(s)",
                matching - 1,
                prev_o.block_va,
                prev_r.block_va,
                prev_o.call_index,
                prev_o.write_count
            ));
        }
        let extra_orig = o_cps.get(matching).map(|c| c.block_va);
        let extra_recomp = r_cps.get(matching).map(|c| c.block_va);
        out.push(format!(
            "Checkpoint #{matching} (orig {}, recomp {}): registers/writes diverged after {matching} matching checkpoints (orig has {} checkpoints, recomp has {})",
            extra_orig
                .map(|v| format!("{v:#x}"))
                .unwrap_or_else(|| "none".to_string()),
            extra_recomp
                .map(|v| format!("{v:#x}"))
                .unwrap_or_else(|| "none".to_string()),
            o_cps.len(),
            r_cps.len()
        ));
    } else if matching > 0 {
        // Check if register state hashes diverged even though call/write digests matched.
        let reg_div = (0..shared).find(|&i| o_cps[i].state_hash != r_cps[i].state_hash);
        if let Some(idx) = reg_div
            && kind != DivergenceKind::Hang
        {
            let o = &o_cps[idx];
            let r = &r_cps[idx];
            out.push(format!(
                "Checkpoint #{idx} (orig {:#x}, recomp {:#x}): registers diverged after {idx} matching checkpoints (calls={}, writes={})",
                o.block_va, r.block_va, o.call_index, o.write_count
            ));
        } else {
            let last_o = &o_cps[matching - 1];
            let last_r = &r_cps[matching - 1];
            out.push(format!(
                "All {matching} checkpoints matched through orig {:#x} / recomp {:#x} ({} call(s), {} write(s)); divergence occurred after the last checkpoint",
                last_o.block_va, last_r.block_va, last_o.call_index, last_o.write_count
            ));
        }
    }

    out.truncate(6);
    out
}
