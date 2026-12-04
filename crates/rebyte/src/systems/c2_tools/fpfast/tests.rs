use super::*;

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

#[test]
fn constants_render_like_the_original_report() {
    assert_eq!(
        constant_text(&Value::Hex(0x4069_0000_0000_0000)),
        "200 (f64=0x4069000000000000)"
    );
    assert_eq!(
        constant_text(&Value::Hex(0x4348_0000)),
        "200 (f32=0x43480000, raw=0x0000000043480000)"
    );
    assert_eq!(constant_text(&Value::Missing), "?");
}

#[test]
fn folded_and_rejected_attempts() {
    let s = |t: &str| Value::Str(t.to_string());
    let mut first = vec![Value::Missing; 12];
    first[0] = Value::Hex(0x974d710);
    first[3] = Value::Hex(0x2f0e8f0);
    first[4] = Value::Hex(6);
    first[6] = Value::Hex(0x4069_0000_0000_0000);
    first[9] = Value::Hex(0);
    first[10] = Value::Int(0);
    first[11] = s("?case1_single_use@@YAXAEBUVec3@@0@Z");
    let mut second = first.clone();
    second[0] = Value::Hex(0x974afa8);
    let events = vec![
        entry(0, first),
        entry(1, vec![Value::Hex(0x974d710), Value::Int(1), Value::Hex(0)]),
        entry(2, vec![Value::Hex(0x974d710), Value::Int(1)]),
        entry(3, vec![Value::Hex(0x974d710)]),
        entry(0, second),
        entry(1, vec![Value::Hex(0x974afa8), Value::Int(0), Value::Hex(0)]),
    ];
    let f = parse(&events);
    let text = render(&f, "repro");
    assert!(text.contains("Attempts matched: 2 | Folded: 1"), "{text}");
    assert!(text.contains(
        "  # 0 fn=case1_single_use neg=974d710 cmp=2f0e8f0 cc=0x06 rhs=200 (f64=0x4069000000000000)       multi=0(n=0) prof=1 safe=1 -> FOLDED"
    ), "{text}");
    assert!(
        text.contains("prof=0 safe=None -> REJECT(not-profitable)"),
        "{text}"
    );
}
