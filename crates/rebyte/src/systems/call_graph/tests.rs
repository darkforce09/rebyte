//! Unit tests for iterative Tarjan SCC condensation, soft-ready parked callees, difficulty-weighted
//! global priority ranking, and intra-unit SCC grouping.

use std::collections::{BTreeSet, HashMap, HashSet};

use rebyte_core::units::{FunctionState, UnitFile, UnitFunction};
use rebyte_storage::GhidraFunctionMetrics;

use super::*;

fn make_unit(area: &str, stem: &str, rows: &[(u64, u64, FunctionState)]) -> UnitFile {
    UnitFile {
        area: area.to_string(),
        stem: stem.to_string(),
        name: stem.to_string(),
        rows: rows
            .iter()
            .map(|&(addr, bytes, state)| UnitFunction::new(addr, bytes, state))
            .collect(),
    }
}

#[test]
fn tarjan_condenses_chain_and_mutual_recursion_scc_cycle() {
    // Chain: A -> B -> C; leaf cycle: X <-> Y; caller Z -> X.
    let nodes = vec![0x100, 0x200, 0x300, 0x400, 0x500, 0x600];
    let callees = HashMap::from([
        (0x100, BTreeSet::from([0x200])),
        (0x200, BTreeSet::from([0x300])),
        (0x300, BTreeSet::new()),
        (0x400, BTreeSet::from([0x500])),
        (0x500, BTreeSet::from([0x400])),
        (0x600, BTreeSet::from([0x400])),
    ]);
    let c = condense_call_graph(&nodes, &callees);

    // Chain levels: C=0, B=1, A=2.
    assert_eq!(c.scc_level[c.scc_of[&0x300] as usize], 0);
    assert_eq!(c.scc_level[c.scc_of[&0x200] as usize], 1);
    assert_eq!(c.scc_level[c.scc_of[&0x100] as usize], 2);
    assert_eq!(c.unfinished_deps[&0x300], 0);
    assert_eq!(c.unfinished_deps[&0x200], 1);
    assert_eq!(c.unfinished_deps[&0x100], 1);
    assert_eq!(c.unblocks_count[&0x300], 1);

    // Mutual-recursion leaf cycle: X and Y share one SCC of size 2, level 0, 0 external deps.
    assert_eq!(c.scc_of[&0x400], c.scc_of[&0x500]);
    let cyc = c.scc_of[&0x400] as usize;
    assert_eq!(c.scc_sizes[cyc], 2);
    assert_eq!(c.scc_level[cyc], 0);
    assert_eq!(c.unfinished_deps[&0x400], 0);
    assert_eq!(c.unfinished_deps[&0x500], 0);

    // Z calls X -> level 1, blocked by 1 external dep.
    assert_eq!(c.scc_level[c.scc_of[&0x600] as usize], 1);
    assert_eq!(c.unfinished_deps[&0x600], 1);
}

#[test]
fn parked_callee_yields_soft_ready_caller_ranked_below_clean_leaf() {
    let units = vec![
        make_unit(
            "core",
            "Alpha",
            &[
                (0x1000, 40, FunctionState::Parked),
                (0x1010, 40, FunctionState::Open), // calls parked 0x1000
                (0x1020, 40, FunctionState::Open), // clean leaf
                (0x1030, 40, FunctionState::Identical),
            ],
        ),
        make_unit("battleye", "Ignored", &[(0x2000, 40, FunctionState::Open)]),
    ];
    let callees = HashMap::from([
        (0x1010, BTreeSet::from([0x1000, 0x1030])),
        (0x1020, BTreeSet::from([0x1030])),
    ]);
    let metrics = HashMap::from([
        (
            0x1010,
            GhidraFunctionMetrics {
                address: 0x1010,
                pseudo_lines: 10,
                branch_count: 1,
                loop_count: 0,
                vcall_count: 0,
                lock_count: 0,
                field_offsets: 1,
                has_float_sse: false,
                has_rstringb: false,
                difficulty: 12.0,
            },
        ),
        (
            0x1020,
            GhidraFunctionMetrics {
                address: 0x1020,
                pseudo_lines: 10,
                branch_count: 1,
                loop_count: 0,
                vcall_count: 0,
                lock_count: 0,
                field_offsets: 1,
                has_float_sse: false,
                has_rstringb: false,
                difficulty: 12.0,
            },
        ),
    ]);
    let deferred = HashSet::from(["battleye".to_string()]);
    let rows = build_work_queue_rows("main", &units, &callees, &metrics, &deferred);

    // Finished 0x1030 and deferred battleye 0x2000 are excluded.
    assert_eq!(rows.len(), 3);
    assert!(
        rows.iter()
            .all(|r| r.address != 0x1030 && r.address != 0x2000)
    );

    let clean = rows.iter().find(|r| r.address == 0x1020).unwrap();
    let soft = rows.iter().find(|r| r.address == 0x1010).unwrap();
    assert_eq!(clean.unfinished_deps, 0);
    assert_eq!(soft.unfinished_deps, 0);
    assert!(soft.park_reason.contains("soft-ready"));
    assert!(
        clean.priority_rank > soft.priority_rank,
        "clean leaf ({}) must rank above soft-ready caller ({})",
        clean.priority_rank,
        soft.priority_rank
    );
}

#[test]
fn order_unit_candidates_puts_ready_leaves_and_scc_cycles_first() {
    let takes = vec![(0x10, 60), (0x20, 40), (0x30, 50), (0x40, 30)];
    let queue_by_addr = HashMap::from([
        (0x10, (2, 10, 1, 90.0)), // blocked
        (0x20, (0, 1, 2, 85.0)),  // ready SCC #1
        (0x30, (0, 2, 1, 95.0)),  // ready singleton
        (0x40, (0, 1, 2, 80.0)),  // ready SCC #1
    ]);
    let ordered = order_unit_candidates(&takes, &queue_by_addr);
    // Ready SCC #1 members (0x20, 0x40) grouped adjacently before singleton 0x30, all before blocked 0x10.
    assert_eq!(ordered[0].0, 0x20);
    assert_eq!(ordered[1].0, 0x40);
    assert_eq!(ordered[2].0, 0x30);
    assert_eq!(ordered[3].0, 0x10);
}

#[test]
fn digest_bump_tags_review_and_parked_rows_for_requeue_without_touching_open() {
    let units = vec![make_unit(
        "shared",
        "BumpUnit",
        &[
            (0x1000, 120, FunctionState::Review),
            (0x1010, 120, FunctionState::Parked),
            (0x1020, 120, FunctionState::Open),
            (0x1030, 120, FunctionState::Review),
        ],
    )];
    let verdict_checkers = HashMap::from([
        (0x1000, "chk_v1".to_string()),
        (0x1030, "chk_v2".to_string()),
    ]);
    let call_checkers = HashMap::from([(0x1010, "chk_v1".to_string())]);
    let rows = build_work_queue_rows_with_digests(
        "main",
        &units,
        &HashMap::new(),
        &HashMap::new(),
        &HashSet::new(),
        DigestContext {
            current_generator: "gen_v2",
            current_checker: "chk_v2",
            last_generator: Some("gen_v1"),
            verdict_checkers: Some(&verdict_checkers),
            call_checkers: Some(&call_checkers),
        },
    );
    let by_addr: HashMap<u64, _> = rows.into_iter().map(|r| (r.address, r)).collect();
    // Stale-checker review row is tagged `checker_digest`.
    assert_eq!(by_addr[&0x1000].requeue_reason, "checker_digest");
    // Fresh-checker review row is NOT requeued.
    assert_eq!(by_addr[&0x1030].requeue_reason, "");
    // Parked row with BOTH old checker and bumped generator gets `checker_digest+generator_digest`.
    assert_eq!(
        by_addr[&0x1010].requeue_reason,
        "checker_digest+generator_digest"
    );
    // Open row is never tagged as requeued.
    assert_eq!(by_addr[&0x1020].requeue_reason, "");
    // Requeued review row gets a priority bump over identical non-requeued review row.
    assert!(by_addr[&0x1000].priority_rank > by_addr[&0x1030].priority_rank);
}
