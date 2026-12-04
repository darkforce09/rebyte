//! Unit tests for opt-in diff-aimed near-miss micro-rewriting (`nmrewrite`):
//! deterministic variant generation, `1..=10` diff-insn eligibility window, deduplication,
//! strict `<= 12` variant cap, comment/string preservation, and symptom priority ordering.

use crate::engines::binary::disasm::DiffMetrics;

use super::super::fixers::{
    MAX_NMREWRITE_DIFF_INSNS, MAX_NMREWRITE_VARIANTS, MIN_NMREWRITE_DIFF_INSNS, diff_insn_count,
    generate_nmrewrite_variants, generate_nmrewrite_variants_with_hints, is_eligible_diff_distance,
};

#[test]
fn eligibility_window_matches_1_to_10_diff_insns_only() {
    assert!(!is_eligible_diff_distance(0));
    for d in MIN_NMREWRITE_DIFF_INSNS..=MAX_NMREWRITE_DIFF_INSNS {
        assert!(is_eligible_diff_distance(d), "expected {d} to be eligible");
    }
    assert!(!is_eligible_diff_distance(11));
    assert!(!is_eligible_diff_distance(50));

    let metrics = DiffMetrics {
        match_pct: 91.0,
        orig_insns: 30,
        recomp_insns: 31,
        matched: 25,
        reg_only: 2,
        offset_imm: 1,
        target: 1,
        missing: 1,
        extra: 2,
    };
    assert_eq!(diff_insn_count(&metrics), 7);
    assert!(is_eligible_diff_distance(diff_insn_count(&metrics)));

    let code = "int f(int n) { for (int i = 0; i < n; ++i) {} return n; }";
    assert!(generate_nmrewrite_variants(code, 0).is_empty());
    assert!(generate_nmrewrite_variants(code, 11).is_empty());
    assert!(generate_nmrewrite_variants("   ", 3).is_empty());
}

fn by_rule<'a>(vars: &'a [super::super::fixers::RewriteVariant], name: &str) -> Option<&'a str> {
    vars.iter()
        .find(|v| v.rule == name)
        .map(|v| v.code.as_str())
}

#[test]
fn generates_loop_sign_ternary_commutative_ptr_inc_temp_while_zero_pin_polarity_and_interlocked() {
    let loop_code = "int FUN_140001000(int n) { int s = 0; for (int i = 0; i < n; ++i) { s = s + i; } return s + 1; }";
    let loop_vars = generate_nmrewrite_variants(loop_code, 3);
    assert!(!loop_vars.is_empty());
    assert!(loop_vars.len() <= MAX_NMREWRITE_VARIANTS);
    assert!(
        by_rule(&loop_vars, "loop_bound_lt_ne")
            .unwrap()
            .contains("i != n")
    );
    assert!(
        by_rule(&loop_vars, "loop_counter_sign")
            .unwrap()
            .contains("unsigned int i = 0")
    );
    assert!(
        by_rule(&loop_vars, "commutative_add_eq")
            .unwrap()
            .contains("i + s")
    );
    assert!(by_rule(&loop_vars, "inc_pre_post").unwrap().contains("i++"));
    assert!(
        by_rule(&loop_vars, "temp_split_return")
            .unwrap()
            .contains("auto _nm_tmp = (s + 1); return _nm_tmp;")
    );
    assert!(
        by_rule(&loop_vars, "zero_literal_unsigned")
            .unwrap()
            .contains("= 0u;")
    );

    // Bidirectional ternary <-> if/else.
    let if_code = "int f(int c, int a, int b) { int r = 0; if (c) r = a; else r = b; return r; }";
    let if_vars = generate_nmrewrite_variants(if_code, 2);
    assert!(
        by_rule(&if_vars, "if_else_ternary")
            .unwrap()
            .contains("r = (c) ? (a) : (b);")
    );
    let tern_code = "int f(int c, int a, int b) { int r = 0; r = c ? a : b; return r; }";
    let tern_vars = generate_nmrewrite_variants(tern_code, 2);
    assert!(
        by_rule(&tern_vars, "if_else_ternary")
            .unwrap()
            .contains("if (c) r = a; else r = b;")
    );

    // Pointer null check + member pin + early return polarity.
    let ptr_code = "int f(S* p) { if (p != nullptr) return p->val; return 0; }";
    let ptr_vars = generate_nmrewrite_variants(ptr_code, 4);
    assert!(
        by_rule(&ptr_vars, "ptr_null_explicit")
            .unwrap()
            .contains("if (p)")
    );
    assert!(
        by_rule(&ptr_vars, "member_addr_pin")
            .unwrap()
            .contains("(&p->val)[0]")
    );
    assert!(
        by_rule(&ptr_vars, "early_return_polarity")
            .unwrap()
            .contains("if (!(p != nullptr)) return 0; return p->val;")
    );

    // While -> guarded do/while + interlocked decrement -> exchange_add.
    let while_code =
        "void f(volatile long* p, int n) { while (n > 0) { _InterlockedDecrement(p); --n; } }";
    let while_vars = generate_nmrewrite_variants(while_code, 5);
    assert!(
        by_rule(&while_vars, "while_do_while_guard")
            .unwrap()
            .contains("if (n > 0) { do {")
    );
    assert!(
        by_rule(&while_vars, "interlocked_exchange_add")
            .unwrap()
            .contains("_InterlockedExchangeAdd(p, -1)")
    );
}

#[test]
fn variants_are_deduplicated_capped_at_12_and_prioritize_diff_symptoms() {
    let dense = "\
int FUN_140002000(S* p, volatile long* refc, int n) {
    // comment: i < n must not be touched
    const char* s = \"if (p != nullptr)\";
    int acc = 0;
    for (int i = 0; i < n; ++i) {
        if (p != nullptr) acc = p->val; else acc = i;
        while (n > 0) { acc = acc + n; _InterlockedDecrement(refc); --n; }
    }
    if (acc == n) return acc + 1;
    return 0;
}";
    let variants = generate_nmrewrite_variants(dense, 6);
    assert!(variants.len() <= MAX_NMREWRITE_VARIANTS);
    assert!(variants.len() >= 8, "got {} variants", variants.len());

    // Strict uniqueness (none equal to original or to each other).
    let mut uniq = std::collections::HashSet::new();
    uniq.insert(dense.to_string());
    for v in &variants {
        assert!(
            uniq.insert(v.code.clone()),
            "duplicate variant for rule {}",
            v.rule
        );
        // Comment and string literal stay intact.
        assert!(v.code.contains("// comment: i < n must not be touched"));
        assert!(v.code.contains("\"if (p != nullptr)\""));
    }

    // Symptom-prioritized ordering elevates `interlocked_exchange_add` first on `lock` diffs.
    let diff_lines =
        vec!["< lock xadd dword ptr [rcx], eax | > lock dec dword ptr [rcx]".to_string()];
    let prioritized = generate_nmrewrite_variants_with_hints(dense, 2, &diff_lines);
    assert_eq!(prioritized[0].rule, "interlocked_exchange_add");
    assert!(prioritized.len() <= MAX_NMREWRITE_VARIANTS);
}
