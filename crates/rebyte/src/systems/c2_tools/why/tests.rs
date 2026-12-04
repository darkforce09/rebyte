use super::compare::*;
use iced_x86::Instruction;

struct Fixed;

impl Resolver for Fixed {
    fn constant(&self, _instruction: &Instruction, offset: usize) -> Option<String> {
        (offset == 0x10).then(|| "3f000000".to_string())
    }
    fn call_target(&self, instruction: &Instruction, _offset: usize) -> String {
        format!("{:x}", instruction.near_branch_target())
    }
}

#[test]
fn reads_prologue_calls_constants_and_registers() {
    let code = [
        0x40, 0x53, // push rbx
        0x48, 0x83, 0xec, 0x20, // sub rsp, 0x20
        0x0f, 0x29, 0x74, 0x24, 0x10, // movaps [rsp+0x10], xmm6
        0xe8, 0x00, 0x00, 0x00, 0x00, // call +0 (offset 0xb)
        0xf3, 0x0f, 0x10, 0x05, 0x00, 0x00, 0x00, 0x00, // movss xmm0, [rip] (offset 0x10)
        0x48, 0x83, 0xc4, 0x20, // add rsp, 0x20
        0x5b, // pop rbx
        0xc3,
    ];
    let f = facts(&code, &Fixed);
    assert_eq!(f.pushes, vec!["rbx"]);
    assert_eq!(f.frame_size, Some(0x20));
    assert_eq!(f.xmm_saves, vec!["xmm6"]);
    assert_eq!(f.calls, vec!["10"]);
    assert_eq!(f.constants.get("3f000000"), Some(&1));
    assert_eq!(f.registers.get("rbx"), Some(&2));
    assert_eq!(f.registers.get("xmm0"), Some(&1));
}

#[test]
fn constant_keys_and_register_names_follow_msvc() {
    assert_eq!(constant_key(&[0x00, 0x00, 0x00, 0x3f]), "3f000000");
    assert_eq!(plain_register("fxmm15s"), "xmm15");
    assert_eq!(plain_register("r14d"), "r14");
    assert_eq!(plain_register("ebx"), "rbx");
    assert_eq!(plain_register("xmm6"), "xmm6");
}

use super::{Basis, Finding, hint_text, is_near_miss};
use crate::engines::binary::disasm::DiffMetrics;

fn metrics(match_pct: f32, target: usize) -> DiffMetrics {
    DiffMetrics {
        match_pct,
        orig_insns: 100,
        recomp_insns: 100,
        matched: 90,
        reg_only: 10,
        offset_imm: 0,
        target,
        missing: 0,
        extra: 0,
    }
}

#[test]
fn hints_only_for_near_misses_without_target_differences() {
    assert!(is_near_miss(&metrics(92.0, 0), 85.0));
    assert!(
        !is_near_miss(&metrics(92.0, 1), 85.0),
        "call or target differences"
    );
    assert!(!is_near_miss(&metrics(60.0, 0), 85.0), "too far off");
    assert!(!is_near_miss(&metrics(100.0, 0), 85.0), "already identical");
}

#[test]
fn hint_text_respects_its_budget() {
    let findings: Vec<Finding> = (0..50)
        .map(|i| Finding {
            area: "register",
            basis: if i % 2 == 0 {
                Basis::Confirmed
            } else {
                Basis::Fact
            },
            text: format!("finding number {i} with some explanatory text"),
        })
        .collect();
    let text = hint_text(&findings, 0x1406aa1a0, 600);
    assert!(text.len() <= 600 + 80, "{}", text.len());
    assert!(text.contains("[CONFIRMED] register: finding number 0"));
    assert!(text.contains("more findings: `rebyte c2 why 0x1406aa1a0`"));
}
