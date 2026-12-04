use super::*;

#[test]
fn frame_pointer_from_mov_rax_rsp_prologue() {
    // mov rax, rsp; push rbp; push rdi; lea rbp, [rax-0xa18]; sub rsp, 0xaf8; ret
    let code = [
        0x48, 0x8b, 0xc4, // mov rax, rsp
        0x55, // push rbp
        0x57, // push rdi
        0x48, 0x8d, 0xa8, 0xe8, 0xf5, 0xff, 0xff, // lea rbp, [rax-0xa18]
        0x48, 0x81, 0xec, 0xf8, 0x0a, 0x00, 0x00, // sub rsp, 0xaf8
        0xc3,
    ];
    // rbp = entry - 0xa18; rsp = entry - 16 - 0xaf8 -> rbp - rsp = 0xaf8 + 16 - 0xa18 = 0xf0
    assert_eq!(frame_pointer_offset(&code), Some(0xf0));
}

#[test]
fn frame_pointer_through_chkstk() {
    // push rbp; mov eax, 0x1050; call +0; sub rsp, rax; lea rbp, [rsp+0x20]; ret
    let code = [
        0x55, 0xb8, 0x50, 0x10, 0x00, 0x00, 0xe8, 0x00, 0x00, 0x00, 0x00, 0x48, 0x2b, 0xe0, 0x48,
        0x8d, 0x6c, 0x24, 0x20, 0xc3,
    ];
    assert_eq!(frame_pointer_offset(&code), Some(0x20));
}

#[test]
fn no_frame_pointer_is_none() {
    // sub rsp, 0x28; ret
    assert_eq!(frame_pointer_offset(&[0x48, 0x83, 0xec, 0x28, 0xc3]), None);
}

fn entry(hook: usize, values: Vec<Value>) -> Event {
    Event {
        kind: EventKind::Entry,
        seq: 0,
        depth: 0,
        hook,
        thread: 0,
        rax: 0,
        registers: vec![0; 5],
        values,
    }
}

fn exit(hook: usize, values: Vec<Value>) -> Event {
    Event {
        kind: EventKind::Exit,
        ..entry(hook, values)
    }
}

#[test]
fn packs_colors_and_renders_offsets() {
    let i = Value::Int;
    let events = vec![
        exit(6, vec![i(16), i(8), i(0x14f0), i(0x1500)]),
        entry(0, vec![Value::Hex(1), i(3), i(1), i(0)]),
        entry(
            1,
            vec![
                i(5),
                Value::Hex(7),
                Value::Hex(4),
                Value::Hex(0),
                i(12),
                Value::Hex(3),
                i(9),
                Value::Str("torque".into()),
                i(1),
                i(0),
            ],
        ),
        entry(3, vec![i(5), i(1), i(12)]),
        exit(4, vec![i(5), i(0), i(1)]),
        entry(5, vec![i(1), i(0)]),
        exit(6, vec![i(12), i(4), i(0), i(12)]),
        entry(
            7,
            vec![
                i(1),
                i(0),
                i(5),
                Value::Hex(7),
                Value::Hex(4),
                i(12),
                Value::Hex(3),
                i(9),
                Value::Str("torque".into()),
            ],
        ),
        exit(0, vec![Value::Hex(1), i(2), i(1), i(12)]),
        exit(
            8,
            vec![
                Value::Hex(1),
                i(0xa98),
                i(0x50),
                i(0x20),
                i(0x50),
                Value::Hex(1),
                Value::Hex(0),
                i(12),
            ],
        ),
    ];
    let p = parse(&events);
    assert_eq!(p.reservations[0].phase, "PreSP");
    assert_eq!(p.reservations[1].phase, "StackPack");
    assert_eq!(p.elements[0].action, "JOIN");
    assert_eq!(p.elements[0].conflicts, vec![0]);
    let text = render(&p, "FUN_1", Some(0x100), RenderOptions::default()).unwrap();
    assert!(
        text.contains("  sub rsp, 0xa98 (2712 B) | A(out_args)=0x50 (80 B)"),
        "{text}"
    );
    assert!(text.contains("rbp_off = raw - 0xb0"), "{text}");
    assert!(
        text.contains("  C 1 rbp-00b0 rsp+0x050 (raw 0x000..0x00c sz= 12-> 12 al= 4 pad= 0 key=  750) | torque(12B,u=9,alC=3)"),
        "{text}"
    );
    assert!(text.contains("interf=[0](1)"), "{text}");
}
