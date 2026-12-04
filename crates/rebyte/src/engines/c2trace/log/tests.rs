use super::*;

const SAMPLE: &str = "# c2trace64 base 6ffff1e70000 hooks 2 tlsidx 96d1c8\n\
# func_filters 1\n\
# installed 2 pool 6ffffb650000\n\
E 0 0 0 51a5c18 77aa980 77aaa78 51a5c38 77aaa78 312fc98 | \"this$1\" ? -21906 f32:3f000000 [1 ? 3]\n\
# thread 1\n\
X 1 0 1 1 3ff0000000000000 | f64:4069000000000000 [a b]\n\
# end seq 2\n";

fn formats(hook: usize, kind: EventKind) -> Vec<Format> {
    match (hook, kind) {
        (0, EventKind::Entry) => vec![
            Format::Str,
            Format::Hex,
            Format::I32,
            Format::F32,
            Format::Array {
                width: crate::engines::c2trace::hooks::Width::B8,
                count: 3,
            },
        ],
        (1, EventKind::Exit) => vec![
            Format::F64,
            Format::List {
                count: 2,
                next: 0,
                fields: Vec::new(),
            },
        ],
        _ => Vec::new(),
    }
}

#[test]
fn decodes_entries_exits_threads_and_notes() {
    let log = decode(SAMPLE, formats);
    assert_eq!(log.events.len(), 2);
    assert_eq!(log.installed_hooks(), Some(2));
    assert!(log.errors().is_empty());

    let entry = &log.events[0];
    assert_eq!(entry.kind, EventKind::Entry);
    assert_eq!(entry.thread, 0);
    assert_eq!(
        entry.registers,
        vec![0x77aa980, 0x77aaa78, 0x51a5c38, 0x77aaa78, 0x312fc98]
    );
    assert_eq!(entry.value(0).as_str(), Some("this$1"));
    assert_eq!(entry.value(1), &Value::Missing);
    assert_eq!(entry.value(2).as_i64(), Some(-21906));
    assert_eq!(entry.value(3).as_f32(), Some(0.5));
    assert_eq!(entry.value(4).items(), &[Some(1), None, Some(3)]);

    let exit = &log.events[1];
    assert_eq!(exit.kind, EventKind::Exit);
    assert_eq!(exit.thread, 1);
    assert_eq!(exit.rax, 1);
    assert_eq!(exit.value(0).as_f64(), Some(200.0));
    assert_eq!(exit.value(1).items(), &[Some(0xa), Some(0xb)]);
}

#[test]
fn split_keeps_brackets_and_quotes_together() {
    assert_eq!(
        split_values("\"a b\" [1 2] x"),
        vec!["\"a b\"", "[1 2]", "x"]
    );
}

#[test]
fn raw_text_matches_the_proxy_print_form() {
    assert_eq!(Value::F32(0x3f00_0000).raw_text(), "f32:3f000000");
    assert_eq!(Value::Items(vec![Some(1), None]).raw_text(), "[1 ?]");
    assert_eq!(Value::Int(-3).raw_text(), "-3");
}

#[test]
fn proxy_errors_are_reported() {
    let log = decode("# error hook 3 reloc failed\n", |_, _| Vec::new());
    assert_eq!(log.errors(), vec!["error hook 3 reloc failed"]);
}
