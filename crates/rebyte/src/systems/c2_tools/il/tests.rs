use super::*;
use crate::engines::c2trace::log::Value;

fn entry(values: Vec<Value>) -> Event {
    Event {
        kind: EventKind::Entry,
        seq: 0,
        depth: 0,
        hook: 0,
        thread: 0,
        rax: 0,
        registers: vec![0; 5],
        values,
    }
}

fn tuple(op: u64, name: &str, offset: u64, function: &str) -> Event {
    entry(vec![
        Value::Hex(0x1000),
        Value::Hex(op),
        Value::Str(name.to_string()),
        Value::Hex(offset),
        Value::Str(function.to_string()),
    ])
}

#[test]
fn groups_tuples_by_function_and_matches_offsets() {
    let events = vec![
        tuple(0x1d7, "comiss", 0x24, "?f@@YAXXZ"),
        tuple(0xb5, "_jcc", 0x2b, "?f@@YAXXZ"),
        tuple(0x17e, "ret", 0x0, "?g@@YAXXZ"),
    ];
    let functions = parse(&events);
    assert_eq!(functions.len(), 2);
    assert_eq!(functions[0].tuples.len(), 2);
    let code = vec![
        Instruction {
            offset: 0x24,
            mnemonic: "comiss".into(),
            text: "comiss xmm2, dword ptr [rip]".into(),
        },
        Instruction {
            offset: 0x2b,
            mnemonic: "jbe".into(),
            text: "jbe 0x37".into(),
        },
    ];
    let text = render_function(&functions[0], &code);
    assert!(text.contains("2/2 tuples match"), "{text}");
    assert!(
        text.contains("     24  comiss     op=0x1d7  = comiss xmm2"),
        "{text}"
    );
}

#[test]
fn conditional_jump_opcode_matches_any_jcc() {
    assert!(same_instruction("_jcc", "jae"));
    assert!(!same_instruction("_jcc", "jmp"));
    assert!(same_instruction("movss", "movss"));
    assert!(!same_instruction("mov", "movss"));
}
