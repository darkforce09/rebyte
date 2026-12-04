use super::*;

#[test]
fn trace_keys_change_with_every_input() {
    let base = trace_key("src", "/O2", &["f".to_string()], "cfg");
    assert_eq!(base.len(), 64);
    assert_eq!(base, trace_key("src", "/O2", &["f".to_string()], "cfg"));
    for other in [
        trace_key("src2", "/O2", &["f".to_string()], "cfg"),
        trace_key("src", "/O1", &["f".to_string()], "cfg"),
        trace_key("src", "/O2", &["g".to_string()], "cfg"),
        trace_key("src", "/O2", &["f".to_string()], "cfg2"),
        trace_key("src", "/O2", &["f".to_string()], ""),
    ] {
        assert_ne!(base, other);
    }
}

#[test]
fn probes_build_sites_from_typed_rvas() {
    let probe = Probe::new(
        "demo",
        &[
            (layout::ncolor::PROCESS_CANDIDATE, 0, "rcx,rcx>4:224:i/xa0"),
            (
                layout::ncolor::PROCESS_CANDIDATE,
                0x80,
                "rdi,r14>4:8~8d34b0$",
            ),
        ],
    )
    .unwrap();
    assert_eq!(probe.hooks[0].site, "2a158");
    assert_eq!(probe.hooks[0].offset, 0);
    assert_eq!(probe.hooks[0].exit.len(), 1);
    assert_eq!(probe.hooks[1].offset, 0x80);
    assert_eq!(
        probe.hooks[1].entry[1].render().unwrap(),
        "r14>4:0x8~8d34b0$"
    );
}

mod merging {
    use super::super::sites::{events_of, merge_sites};
    use crate::engines::c2trace::hooks::{
        Displaced, PlannedHook, Radix, Relocation, Spec, StealPlan,
    };
    use crate::engines::c2trace::log::{Event, EventKind, Value};

    fn hook(rva: u32, steal: usize, entry: &[&str], exit: &[&str]) -> PlannedHook {
        PlannedHook {
            label: format!("{rva:x}"),
            steal: StealPlan {
                hook_rva: rva,
                steal,
                instructions: vec![Displaced {
                    len: steal as u8,
                    relocation: Relocation::Copy,
                }],
            },
            log_exit: !exit.is_empty(),
            entry: entry
                .iter()
                .map(|s| Spec::parse(s, Radix::Strict).unwrap())
                .collect(),
            exit: exit
                .iter()
                .map(|s| Spec::parse(s, Radix::Strict).unwrap())
                .collect(),
        }
    }

    #[test]
    fn shared_sites_merge_and_split_back() {
        let (sites, slots) = merge_sites(vec![
            vec![hook(0x100, 5, &["rcx", "rdx"], &[])],
            vec![
                hook(0x100, 5, &["r8"], &["rax"]),
                hook(0x200, 6, &["rcx"], &[]),
            ],
        ])
        .unwrap();
        assert_eq!(sites.len(), 2);
        assert_eq!(sites[0].entry.len(), 3);
        assert!(sites[0].log_exit);
        let entry = Event {
            kind: EventKind::Entry,
            seq: 0,
            depth: 0,
            hook: 0,
            thread: 0,
            rax: 0,
            registers: vec![0; 5],
            values: vec![Value::Hex(1), Value::Hex(2), Value::Hex(3)],
        };
        let exit = Event {
            kind: EventKind::Exit,
            values: vec![Value::Hex(9)],
            ..entry.clone()
        };
        let first = events_of(&[entry.clone(), exit.clone()], &slots, 0);
        assert_eq!(first.len(), 1, "probe 0 asked for no return events");
        assert_eq!(first[0].values, vec![Value::Hex(1), Value::Hex(2)]);
        let second = events_of(&[entry, exit], &slots, 1);
        assert_eq!(second[0].values, vec![Value::Hex(3)]);
        assert_eq!(second[1].values, vec![Value::Hex(9)]);
    }

    #[test]
    fn overlapping_sites_are_refused() {
        let error = merge_sites(vec![vec![
            hook(0x100, 6, &[], &[]),
            hook(0x103, 5, &[], &[]),
        ]])
        .unwrap_err();
        assert!(error.to_string().contains("overlap"), "{error}");
    }
}
