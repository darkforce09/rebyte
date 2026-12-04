use super::*;
use crate::engines::c2trace::log::Value;

fn event(hook: usize, values: Vec<Value>) -> Event {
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

fn hex(v: u64) -> Value {
    Value::Hex(v)
}

fn issue(node: u64, order: u64, st: u64, dynamic: u64, earliest: u64, opcode: &str) -> Event {
    // Static priority 0x23a2 = successors 8, height 29, flag bit 0.
    let (height, succ, flags) = if st == 0x23a2 { (29, 8, 1) } else { (0, 0, 0) };
    event(
        2,
        vec![
            hex(node),
            hex(order),
            hex(st),
            hex(dynamic),
            hex(earliest),
            hex(height),
            hex(succ),
            hex(flags),
            Value::Str(opcode.to_string()),
        ],
    )
}

fn sample_events() -> Vec<Event> {
    vec![
        event(
            0,
            vec![
                hex(0x100),
                Value::Items(vec![Some(0x200), Some(1), Some(0), Some(2)]),
            ],
        ),
        event(1, vec![hex(0x100), hex(0x200), hex(0x80)]),
        event(3, vec![hex(0)]),
        issue(0x100, 1, 0x23a2, 0x200_23a2, 0, "xor"),
        event(3, vec![hex(1)]),
        issue(0x200, 2, 0, 0, 1, "mov"),
    ]
}

#[test]
fn parses_nodes_edges_and_cycles() {
    let graphs = parse(&sample_events());
    assert_eq!(graphs.len(), 1);
    let graph = &graphs[0];
    assert_eq!(
        graph.edges,
        vec![Edge {
            from: 1,
            to: 2,
            kind: 0x80
        }]
    );
    assert_eq!(graph.issues[0].order, 1);
    assert_eq!(graph.issues[0].cycle, 0);
    assert_eq!(graph.issues[1].order, 2);
    assert_eq!(graph.issues[1].cycle, 1);
}

#[test]
fn renders_rows_in_the_dag_report_format() {
    let graphs = parse(&sample_events());
    let code = vec![
        Instruction {
            offset: 0,
            mnemonic: "push".into(),
            text: "push rbx".into(),
        },
        Instruction {
            offset: 2,
            mnemonic: "xor".into(),
            text: "xor ecx, ecx".into(),
        },
        Instruction {
            offset: 4,
            mnemonic: "mov".into(),
            text: "mov dword ptr [rbx + 8], ecx".into(),
        },
    ];
    assert_eq!(align(&graphs[0], &code), Some((1, 2)));
    let text = render(&graphs, &code, Some(0)).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[0],
        format!(
            "  1 st=  23a2 dyn= 20023a2 est=  0 cyc=  0 {:40} <- ",
            "xor ecx, ecx"
        )
    );
    assert_eq!(
        lines[1],
        format!(
            "  2 st=     0 dyn=       0 est=  1 cyc=  1 {:40} <- 1m",
            "mov dword ptr [rbx + 8], ecx"
        )
    );
    assert_eq!(lines.len(), 2, "no formula note when every node matches");
}

#[test]
fn flags_nodes_whose_priority_breaks_the_formula() {
    let mut events = sample_events();
    events[5] = issue(0x200, 2, 0x99, 0, 1, "mov");
    let text = render(&parse(&events), &[], Some(0)).unwrap();
    assert!(
        text.contains("differs from the 14.43 formula for nodes 2"),
        "{text}"
    );
}

#[test]
fn missing_graph_is_an_error() {
    assert!(render(&[], &[], Some(3)).is_err());
}
