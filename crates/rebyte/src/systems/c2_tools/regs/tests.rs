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

fn exit(hook: usize, values: Vec<Value>) -> Event {
    Event {
        kind: EventKind::Exit,
        ..entry(hook, values)
    }
}

fn s(text: &str) -> Value {
    Value::Str(text.to_string())
}

fn candidate_events() -> Vec<Event> {
    let lifetime = 0x1000 + 2 * 0xf8;
    vec![
        entry(
            0,
            vec![
                Value::Hex(lifetime),
                Value::Hex(0x1000),
                Value::Hex(0x5000),
                Value::Hex(0x10f),
                Value::Hex(2),
                s("__real@3f000000$1"),
                Value::Int(-21906),
                Value::Int(470),
                Value::Int(9798),
                Value::Missing,
                Value::Items(vec![Some(470)]),
                Value::Items(vec![Some(500), Some(600)]),
            ],
        ),
        entry(
            1,
            vec![
                Value::Hex(lifetime),
                Value::Hex(0),
                s("movss"),
                Value::Hex(0x10),
                Value::Hex(2),
                s("__real@3f000000"),
            ],
        ),
        entry(6, vec![Value::Hex(lifetime), Value::Int(1)]),
        entry(7, vec![Value::Hex(lifetime), Value::Int(0x100)]),
        exit(0, vec![Value::Hex(lifetime), Value::Hex(4)]),
        entry(
            9,
            vec![
                Value::Hex(0x10f),
                Value::Hex(2),
                s("__real@3f000000$1"),
                s("xmm15"),
                s("movss"),
            ],
        ),
        entry(
            10,
            vec![
                Value::Hex(0x10f),
                Value::Hex(2),
                s("__real@3f000000$1"),
                s("xmm15"),
            ],
        ),
        entry(
            10,
            vec![Value::Hex(7), Value::Hex(3), Value::Missing, s("rbx")],
        ),
    ]
}

#[test]
fn parses_candidates_and_spills() {
    let a = parse(&candidate_events());
    assert_eq!(a.candidates.len(), 1);
    let c = &a.candidates[0];
    assert_eq!(c.index, 2);
    assert!(!c.is_int, "type class 5 is XMM (classes 1-4 are integer)");
    assert_eq!(c.def_src_name, "@5:__real@3f000000");
    assert_eq!(c.can_recalc, Some(0));
    assert_eq!(c.flags, 4);
    assert_eq!(a.spills.len(), 3);
    assert_eq!(
        a.spills[2].name, "t7",
        "unnamed temporaries use the kind prefix"
    );
}

#[test]
fn candidate_line_matches_the_original_format() {
    let a = parse(&candidate_events());
    assert_eq!(
        candidate_line(&a.candidates[0]),
        format!(
            "#  0 idx=   2 XMM {:28} prio=  -21906 [ 470..9798] d= 1 u= 2 -> {:32} {}",
            "__real@3f000000$1",
            "MEM/SPILLED",
            "def=movss(k2,@5:__real@3f000000) foldable=1 recalc=0"
        )
    );
}

#[test]
fn spill_section_orders_by_traffic() {
    let a = parse(&candidate_events());
    let text = render(&a, "FUN_1", false, None).unwrap();
    assert!(
        text.contains("1 candidates, 1 cand-stores, 2 cand-loads"),
        "{text}"
    );
    let spills: Vec<&str> = text.lines().filter(|l| l.contains("stores=")).collect();
    assert!(spills[0].starts_with("  __real@3f000000$1"));
    assert!(spills[0].contains("regs=['xmm15']"));
    assert!(spills[1].starts_with("  t7"));
}

#[test]
fn grep_filters_candidate_lines() {
    let a = parse(&candidate_events());
    assert!(
        render(&a, "f", false, Some("3F000000"))
            .unwrap()
            .contains("#  0")
    );
    assert!(
        !render(&a, "f", false, Some("nomatch"))
            .unwrap()
            .contains("#  0")
    );
}

#[test]
fn dds_reports_bits_truncation_and_renames() {
    let events = vec![
        entry(
            5,
            vec![
                Value::Hex(1),
                s("__real@3f7d70a4$1"),
                Value::Missing,
                s("__real@3f7d70a4"),
            ],
        ),
        entry(
            5,
            vec![
                Value::Hex(0x8000_0000),
                s("__real@3f000000$1"),
                Value::Missing,
                s("__real@3f000000"),
            ],
        ),
        entry(
            5,
            vec![
                Value::Hex(0),
                s("__xmm@7fff$1"),
                Value::Missing,
                s("__xmm@7fff"),
            ],
        ),
        entry(
            6,
            vec![
                Value::Hex(9),
                s("__xmm@7fff$1"),
                s("__real@3dcccccd$1"),
                Value::Missing,
                Value::Missing,
                Value::Missing,
            ],
        ),
        entry(4, vec![Value::Hex(1), s("a$1"), Value::Hex(2), s("a")]),
        entry(4, vec![Value::Hex(1), s("b$1"), Value::Hex(2), s("b")]),
        entry(4, vec![Value::Hex(1), s("b$1"), Value::Hex(2), s("b")]),
    ];
    let d = dds::parse(&events);
    let text = dds::render(&d);
    assert!(
        text.contains("  bit  0 (0x00000001)  cand=__real@3f7d70a4$1"),
        "{text}"
    );
    assert!(text.contains("  bit 31 (0x80000000)"), "{text}");
    assert!(text.contains("  TRUNC! (0x00000000)"), "{text}");
    assert!(text.contains("DROPPED (keep stack spill): ['__xmm@7fff$1', '__real@3dcccccd$1']"));
    let renames: Vec<&str> = text.lines().filter(|l| l.contains(" -> ")).collect();
    assert!(
        renames[0].starts_with("    2x  b$1"),
        "most frequent first: {renames:?}"
    );
}

#[test]
fn subsume_explains_each_pair() {
    let events = vec![
        entry(
            0,
            vec![
                Value::Hex(1),
                Value::Hex(2),
                s("denom$1"),
                s("__real@42200000$1"),
                Value::Hex(5),
                Value::Hex(5),
                Value::Int(478),
            ],
        ),
        entry(1, vec![Value::Hex(1), Value::Hex(2), Value::Hex(0)]),
        entry(2, vec![Value::Hex(1), Value::Hex(2), Value::Hex(0)]),
        entry(
            3,
            vec![
                Value::Hex(1),
                Value::Hex(2),
                s("denom$1"),
                s("__real@42200000$1"),
            ],
        ),
        entry(
            0,
            vec![
                Value::Hex(3),
                Value::Hex(4),
                s("x$1"),
                s("y$1"),
                Value::Hex(5),
                Value::Hex(6),
                Value::Int(9),
            ],
        ),
        entry(
            0,
            vec![
                Value::Hex(5),
                Value::Hex(6),
                s("p$1"),
                s("q$1"),
                Value::Hex(5),
                Value::Hex(5),
                Value::Int(10),
            ],
        ),
        entry(1, vec![Value::Hex(5), Value::Hex(6), Value::Hex(1)]),
    ];
    let pairs = subsume::parse(&events);
    let outcomes: Vec<subsume::Outcome> = pairs.iter().map(|p| p.outcome).collect();
    assert_eq!(
        outcomes,
        vec![
            subsume::Outcome::Merged,
            subsume::Outcome::WordsDiffer,
            subsume::Outcome::Interferes
        ]
    );
    let text = subsume::render(&pairs, "FUN_1", None).unwrap();
    assert!(text.contains("3 pairs considered, 1 merged"));
    assert!(
        text.contains("denom$1                      absorbed 1: __real@42200000$1"),
        "{text}"
    );
}
