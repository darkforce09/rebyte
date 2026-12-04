//! Unit tests for the agent session's read-only inspection loop guard.

use super::super::tools::{
    InspectLoopGuard, InspectLoopVerdict, MAX_CONSECUTIVE_READONLY_TURNS, MAX_INSPECT_TURNS,
    ReadOnlyKey, ToolCall, read_only_key_from_call,
};

#[test]
fn inspect_loop_guard_breaks_ping_pong_consecutive_and_total_caps() {
    assert_eq!(MAX_INSPECT_TURNS, 12);
    assert_eq!(MAX_CONSECUTIVE_READONLY_TURNS, 5);

    // Ping-ponging identical read-only calls (`data(A)` -> `data(B)` -> `data(A)`) aborts on turn 3.
    let mut guard = InspectLoopGuard::new();
    let a = ReadOnlyKey::Data {
        address: 0x141ab0a10,
        bytes: 64,
    };
    let b = ReadOnlyKey::Data {
        address: 0x141aab210,
        bytes: 64,
    };
    let c = ReadOnlyKey::Data {
        address: 0x141aac000,
        bytes: 64,
    };
    assert_eq!(
        guard.record_readonly_turn(std::slice::from_ref(&a)),
        InspectLoopVerdict::Continue(None)
    );
    assert_eq!(
        guard.record_readonly_turn(std::slice::from_ref(&b)),
        InspectLoopVerdict::Continue(None)
    );
    // Mixed turn containing both seen (`a`) and new (`c`) is allowed.
    assert_eq!(
        guard.record_readonly_turn(&[a.clone(), c]),
        InspectLoopVerdict::Continue(None)
    );
    // Pure repeat of previously seen `a` immediately aborts.
    assert!(matches!(
        guard.record_readonly_turn(std::slice::from_ref(&a)),
        InspectLoopVerdict::Abort(reason) if reason.contains("repeated/ping-ponging")
    ));

    // `disasm` normalization maps `offset: 0` and explicit `address: fn_addr` to the same key.
    let fn_addr = 0x14139fe60;
    let k1 = read_only_key_from_call(
        fn_addr,
        &ToolCall::Disasm {
            address: None,
            offset: Some(0),
            bytes: 128,
        },
    )
    .unwrap();
    let k2 = read_only_key_from_call(
        fn_addr,
        &ToolCall::Disasm {
            address: Some(fn_addr),
            offset: None,
            bytes: 128,
        },
    )
    .unwrap();
    assert_eq!(k1, k2);
    let mut dis_guard = InspectLoopGuard::new();
    assert_eq!(
        dis_guard.record_readonly_turn(&[k1]),
        InspectLoopVerdict::Continue(None)
    );
    assert!(matches!(
        dis_guard.record_readonly_turn(&[k2]),
        InspectLoopVerdict::Abort(_)
    ));

    // Consecutive read-only turns cap at 5 (warning on 5th, abort on 6th).
    let mut consec_guard = InspectLoopGuard::new();
    for i in 1..=MAX_CONSECUTIVE_READONLY_TURNS {
        let key = ReadOnlyKey::Pseudo {
            address: 0x140001000 + i * 0x10,
        };
        let verdict = consec_guard.record_readonly_turn(&[key]);
        if i < MAX_CONSECUTIVE_READONLY_TURNS {
            assert_eq!(verdict, InspectLoopVerdict::Continue(None));
        } else {
            assert!(matches!(verdict, InspectLoopVerdict::Continue(Some(_))));
        }
    }
    assert!(matches!(
        consec_guard.record_readonly_turn(&[ReadOnlyKey::Pseudo {
            address: 0x140009000
        }]),
        InspectLoopVerdict::Abort(reason) if reason.contains("consecutive")
    ));

    // Productive turns reset consecutive count & seen set, while total inspect turns still cap at 12.
    let mut total_guard = InspectLoopGuard::new();
    for i in 1..=MAX_INSPECT_TURNS {
        if i % 4 == 1 {
            total_guard.record_productive_turn();
        }
        let verdict = total_guard.record_readonly_turn(&[ReadOnlyKey::Data {
            address: 0x140002000 + i * 8,
            bytes: 8,
        }]);
        if i < MAX_INSPECT_TURNS {
            assert_eq!(verdict, InspectLoopVerdict::Continue(None));
        } else {
            assert!(matches!(verdict, InspectLoopVerdict::Continue(Some(_))));
        }
    }
    total_guard.record_productive_turn();
    assert!(matches!(
        total_guard.record_readonly_turn(&[ReadOnlyKey::Data {
            address: 0x140009999,
            bytes: 8
        }]),
        InspectLoopVerdict::Abort(reason) if reason.contains("total")
    ));

    // Consecutive `no-tool` turns also abort after 5.
    let mut no_tool_guard = InspectLoopGuard::new();
    for i in 1..=MAX_CONSECUTIVE_READONLY_TURNS {
        let v = no_tool_guard.record_no_tool_turn();
        assert!(matches!(v, InspectLoopVerdict::Continue(_)), "turn {i}");
    }
    assert!(matches!(
        no_tool_guard.record_no_tool_turn(),
        InspectLoopVerdict::Abort(_)
    ));
}
