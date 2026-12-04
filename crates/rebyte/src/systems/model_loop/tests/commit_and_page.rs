//! Phase 7 unit tests for `commit_area` pathspec isolation and cached base-page summary composition.

use std::path::Path;
use std::process::Command;

use super::super::runners::commit_area_with_message;
use super::super::stages::{
    build_base_function_page, prefix_sections_for_unit, with_prior_step_summary,
};
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::llm::{catalog, prompts};
use rebyte_core::units as recipe;

fn run_git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git {args:?} failed: stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn commit_area_noops_on_empty_present_and_isolates_unrelated_staged_files() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();

    run_git(root, &["init"]);
    run_git(root, &["config", "user.name", "rebyte-test"]);
    run_git(root, &["config", "user.email", "rebyte-test@example.com"]);
    run_git(root, &["config", "commit.gpgsign", "false"]);

    std::fs::write(root.join("README.md"), "init\n").expect("write readme");
    run_git(root, &["add", "README.md"]);
    run_git(root, &["commit", "-m", "initial"]);
    assert_eq!(run_git(root, &["rev-list", "--count", "HEAD"]), "1");

    // 1. Empty `present` (no engine/{src,include,units}/<area> dirs) must no-op immediately
    //    without touching the repo or staging unrelated changes.
    std::fs::write(root.join("unrelated.txt"), "staged work\n").expect("write unrelated");
    run_git(root, &["add", "unrelated.txt"]);

    let empty_res = commit_area_with_message(root, "missing_area", || {
        panic!("message builder must not run when no area folder exists")
    })
    .expect("empty present ok");
    assert!(!empty_res);
    assert_eq!(run_git(root, &["rev-list", "--count", "HEAD"]), "1");

    // 2. Changes in `engine/src/demo/` commit strictly via `--only -- <present>`, leaving
    //    the unrelated staged file out of the commit and intact in the index.
    let demo_src = root.join("engine/src/demo");
    std::fs::create_dir_all(&demo_src).expect("mkdir demo");
    std::fs::write(demo_src.join("Thing.cpp"), "int x = 1;\n").expect("write Thing.cpp");

    let committed = commit_area_with_message(root, "demo", || {
        Ok("Reconstruct demo: 1 of 1 functions accepted".to_string())
    })
    .expect("commit demo");
    assert!(committed);
    assert_eq!(run_git(root, &["rev-list", "--count", "HEAD"]), "2");

    let committed_files = run_git(root, &["show", "--name-only", "--pretty=", "HEAD"]);
    assert!(
        committed_files.contains("engine/src/demo/Thing.cpp"),
        "expected demo file in commit: {committed_files}"
    );
    assert!(
        !committed_files.contains("unrelated.txt"),
        "unrelated staged file leaked into area commit: {committed_files}"
    );

    let still_staged = run_git(root, &["diff", "--cached", "--name-only"]);
    assert_eq!(still_staged, "unrelated.txt");

    // 3. Re-running on a clean area is a no-op even while unrelated staged files remain.
    let second = commit_area_with_message(root, "demo", || {
        panic!("message builder must not run when area is clean")
    })
    .expect("clean area ok");
    assert!(!second);
    assert_eq!(run_git(root, &["rev-list", "--count", "HEAD"]), "2");
}

#[test]
fn base_function_page_and_prior_step_summary_compose_cleanly() {
    // Compile-time signature check ensuring `build_base_function_page` takes no prior_step_summary.
    #[allow(clippy::type_complexity)]
    let _sig: fn(
        &recipe::UnitFile,
        u64,
        u64,
        &crate::engines::llm::catalog::Profile,
        &str,
        &str,
        &OrigImage,
        &str,
        &[u64],
    ) -> Result<String, crate::Error> = build_base_function_page;

    let base = "# Task\nWrite FUN_140001000\n\n# Listing\nret";
    assert_eq!(with_prior_step_summary(base, None), base);
    assert_eq!(with_prior_step_summary(base, Some("")), base);
    assert_eq!(with_prior_step_summary(base, Some("   \n\t  ")), base);

    let step2 = with_prior_step_summary(base, Some("\n  ## Prior Step L1\nFailed on seed 3  \n"));
    assert_eq!(
        step2,
        format!("{base}\n\n## Prior Step L1\nFailed on seed 3")
    );

    // Reusing the same cached base for a later escalation step does not mutate or stack prior text.
    let step3 = with_prior_step_summary(base, Some("## Prior Step L2\nFailed on seed 9"));
    assert!(step3.starts_with(base));
    assert!(!step3.contains("Prior Step L1"));
    assert!(step3.ends_with("\n\n## Prior Step L2\nFailed on seed 9"));
}

#[test]
fn class_page_prefix_is_byte_identical_across_sibling_functions_above_task() {
    let unit = recipe::UnitFile {
        area: "world".to_string(),
        stem: "Entity".to_string(),
        name: "Entity".to_string(),
        rows: vec![
            recipe::UnitFunction {
                address: 0x140500100,
                bytes: 80,
                ..recipe::UnitFunction::default()
            },
            recipe::UnitFunction {
                address: 0x140500900,
                bytes: 120,
                ..recipe::UnitFunction::default()
            },
        ],
    };
    let mut packed_hdr = String::from("#pragma once\nclass Entity {\npublic:\n  ");
    for i in 0..220u64 {
        let addr = 0x140500000 + i * 0x10;
        packed_hdr.push_str(&format!("void FUN_{addr:x}();"));
    }
    packed_hdr.push_str("\n  int m_8;\n};\n");
    assert!(packed_hdr.len() > 4000);

    let mut full_layout = String::from(
        "Inheritance:\n- Entity\n\nvftable at 0x141a00000, for the sub-object at offset 0 (100 total slots):\n",
    );
    for slot in 0..100u64 {
        let va = 0x140500000 + slot * 0x10;
        full_layout.push_str(&format!(
            "  slot {slot} (+{:#x}): {va:#x} Entity::FUN_{va:x}\n",
            slot * 8
        ));
    }
    assert!(full_layout.len() > 2400);

    let mut big_src = String::from("#include \"world/Entity.h\"\n");
    for i in 0..85u64 {
        let addr = 0x140500000 + i * 0x10;
        big_src.push_str(&format!(
            "\n\n// ---- {addr:#x}\nvoid Entity::FUN_{addr:x}() {{\n  // accepted sibling function body line padding {i}\n  m_8 += {i};\n}}\n"
        ));
    }
    assert!(big_src.len() > prompts::PREFIX_SOURCE_MAX_CHARS);

    let profile = catalog::GLOBAL;
    let render_for = |addr: u64, size: u64, pseudo: &str, listing: &str| {
        let (header, layout, source) =
            prefix_sections_for_unit(&unit, &profile, &packed_hdr, &big_src, &full_layout);
        prompts::render(
            profile.page.text,
            &[
                ("address", &format!("{addr:#x}")),
                ("hexaddr", &format!("{addr:x}")),
                ("size", &size.to_string()),
                ("belongs", "a function of the engine class\n`Entity`"),
                ("flags", "/O2"),
                ("engine", "// engine.h"),
                ("header_name", "world/Entity.h"),
                ("header", &header),
                ("source_name", "src/world/Entity.cpp"),
                ("source", &source),
                ("layout", &layout),
                ("pseudo", pseudo),
                ("listing", listing),
                ("data", "(none)"),
                ("callees", "(none)"),
            ],
        )
    };
    let page_a = render_for(0x140500100, 80, "void f() { FUN_140500010(); }", "ret");
    let page_b = render_for(
        0x140500900,
        120,
        "void g() { FUN_140500020(); }",
        "nop\nret",
    );

    let split_a = page_a.find("\n# Task\n").expect("task marker in page_a");
    let split_b = page_b.find("\n# Task\n").expect("task marker in page_b");
    assert_eq!(
        &page_a[..split_a + "\n# Task\n".len()],
        &page_b[..split_b + "\n# Task\n".len()],
        "every byte above and including `# Task` must be identical across sibling functions"
    );
}

#[test]
fn warm_session_matching_supports_same_unit_cross_unit_and_rotation_limits() {
    use super::super::state::{
        ResumedSession, WarmReuseKind, WarmSessionLimits, bump_worker_warm_epoch,
        match_warm_session, next_warm_session, store_worker_warm_session, take_worker_warm_session,
    };
    use std::time::Instant;

    let limits = WarmSessionLimits {
        max_functions: 8,
        idle_ttl_secs: 180,
        cross_unit: true,
        max_context_tokens: 90_000,
    };
    let warm = ResumedSession {
        session_id: "conv-1".to_string(),
        model: "gemini-4-hydrogen-low".to_string(),
        unit_key: ("shared".to_string(), "UnitA".to_string()),
        fns_completed: 2,
        last_turn_context_tokens: 45_000,
        header_snapshot: "struct A { int x; };\n".to_string(),
        last_fn_accepted: true,
        last_used: Instant::now(),
    };

    assert_eq!(
        match_warm_session(
            &warm,
            limits,
            "gemini-4-hydrogen-low",
            "shared",
            "UnitA",
            "struct A { int x; };"
        ),
        Some(WarmReuseKind::SameUnit)
    );
    // Changed header on same unit falls back to CrossUnit when enabled, None when disabled.
    assert_eq!(
        match_warm_session(
            &warm,
            limits,
            "gemini-4-hydrogen-low",
            "shared",
            "UnitA",
            "struct A { float x; };"
        ),
        Some(WarmReuseKind::CrossUnit)
    );
    let no_cross_hdr = WarmSessionLimits {
        cross_unit: false,
        ..limits
    };
    assert_eq!(
        match_warm_session(
            &warm,
            no_cross_hdr,
            "gemini-4-hydrogen-low",
            "shared",
            "UnitA",
            "struct A { float x; };"
        ),
        None
    );
    // Different unit uses CrossUnit when enabled, None when disabled.
    assert_eq!(
        match_warm_session(
            &warm,
            limits,
            "gemini-4-hydrogen-low",
            "shared",
            "UnitB",
            "struct B {};"
        ),
        Some(WarmReuseKind::CrossUnit)
    );
    let no_cross = WarmSessionLimits {
        cross_unit: false,
        ..limits
    };
    assert_eq!(
        match_warm_session(
            &warm,
            no_cross,
            "gemini-4-hydrogen-low",
            "shared",
            "UnitB",
            "struct B {};"
        ),
        None
    );
    // Exceeding context cap forces rotation.
    let over_ctx = ResumedSession {
        last_turn_context_tokens: 90_000,
        ..warm
    };
    assert_eq!(
        match_warm_session(
            &over_ctx,
            limits,
            "gemini-4-hydrogen-low",
            "shared",
            "UnitB",
            "struct B {};"
        ),
        None
    );
    assert!(
        next_warm_session(
            true,
            0,
            1,
            2,
            95_000,
            limits,
            Some("conv-1"),
            "gemini-4-hydrogen-low",
            "shared",
            "UnitB",
            String::new(),
            true,
        )
        .is_none()
    );
    let kept = next_warm_session(
        true,
        0,
        2,
        2,
        62_000,
        limits,
        Some("conv-1"),
        "gemini-4-hydrogen-low",
        "shared",
        "UnitB",
        "struct B {};".to_string(),
        false,
    )
    .expect("within budget");
    assert_eq!(kept.fns_completed, 3);
    assert!(!kept.last_fn_accepted);
    assert_eq!(kept.unit_key, ("shared".to_string(), "UnitB".to_string()));

    // Worker slot carry respects epoch invalidation across wave boundaries.
    store_worker_warm_session(Some(kept));
    let taken = take_worker_warm_session().expect("same epoch");
    assert_eq!(taken.session_id, "conv-1");
    store_worker_warm_session(Some(taken));
    bump_worker_warm_epoch();
    assert!(take_worker_warm_session().is_none());
}

#[test]
fn partition_waves_splits_pure_model_effort_tiers_without_mutating_bounds() {
    use super::super::runners::partition_waves;

    let pipe = catalog::default_pipeline();
    let agy = catalog::ladder(&pipe, Some("agy")).expect("agy ladder");
    let waves = partition_waves(&agy.steps);
    assert_eq!(
        waves.len(),
        4,
        "agy should split into pure [low], [medium], [high], [xhigh] waves"
    );
    assert_eq!(waves[0].len(), 1);
    assert_eq!(waves[0][0].model.to_string(), "agy/gemini-4-hydrogen:low");
    assert_eq!(waves[0][0].max_bytes, agy.steps[0].max_bytes);
    assert_eq!(waves[1].len(), 1);
    assert_eq!(
        waves[1][0].model.to_string(),
        "agy/gemini-4-hydrogen:medium"
    );
    assert_eq!(waves[2].len(), 1);
    assert_eq!(waves[2][0].model.to_string(), "agy/gemini-4-hydrogen:high");
    assert_eq!(waves[3].len(), 1);
    assert_eq!(waves[3][0].model.to_string(), "agy/gemini-4-hydrogen:xhigh");

    let agy_fast = catalog::ladder(&pipe, Some("agy-fast")).expect("agy-fast ladder");
    let fast_waves = partition_waves(&agy_fast.steps);
    assert_eq!(
        fast_waves.len(),
        3,
        "agy-fast should split into pure [low], [medium], [high] waves"
    );
    assert_eq!(fast_waves[0].len(), 1);
    assert_eq!(fast_waves[1].len(), 1);
    assert_eq!(fast_waves[2].len(), 1);
    assert_eq!(
        fast_waves[1][0].model.to_string(),
        "agy/gemini-4-hydrogen:medium"
    );

    // Adjacent steps sharing the exact same (provider, model, effort) stay grouped in one wave.
    let mut dup_steps = vec![agy_fast.steps[0].clone(), agy_fast.steps[0].clone()];
    dup_steps.push(agy_fast.steps[1].clone());
    let grouped = partition_waves(&dup_steps);
    assert_eq!(grouped.len(), 2);
    assert_eq!(grouped[0].len(), 2);
    assert_eq!(grouped[1].len(), 1);
}

#[test]
fn context_providers_format_kuna_pseudoc_and_history_v3_metrics() {
    use super::super::stages::context_providers::{
        BuiltinProvider, ContextProvider, compute_match_pct, format_diff_summary_json,
        format_kuna_pseudoc,
    };
    use crate::engines::binary::disasm::DiffMetrics;
    use crate::engines::kuna::KunaDecompiledFn;
    use crate::systems::verify::unit_check::FunctionCheck;
    use rebyte_core::config::ContextSpec;

    let default_spec = ContextSpec::default();
    assert_eq!(default_spec.pseudoc_source, "kuna");
    assert!(BuiltinProvider::KunaObjDiff.enabled(&default_spec));
    assert!(BuiltinProvider::Examples.enabled(&default_spec));
    assert!(!default_spec.compiler_insights);
    assert!(!BuiltinProvider::CompilerInsights.enabled(&default_spec));
    let mut insights_on = default_spec.clone();
    insights_on.compiler_insights = true;
    assert!(BuiltinProvider::CompilerInsights.enabled(&insights_on));

    let kfn = KunaDecompiledFn {
        address: 0x140001000,
        pseudo_c: "int FUN_140001000(int x) { return x + 1; }".to_string(),
        assertions_applied: 5,
        assertions_rejected: 0,
        from_cache: true,
    };
    let kuna_only = format_kuna_pseudoc(&kfn, "int ghidra() {}", false);
    assert!(kuna_only.contains("assertions applied: 5"), "{kuna_only}");
    assert!(
        !kuna_only.contains("Ghidra reference pseudo-C"),
        "{kuna_only}"
    );

    let both = format_kuna_pseudoc(&kfn, "int ghidra() {}", true);
    assert!(both.contains("Ghidra reference pseudo-C"), "{both}");
    assert!(both.contains("int ghidra() {}"), "{both}");

    let check = FunctionCheck {
        verdict: "differs".to_string(),
        same: Some(80),
        bytes: Some(100),
        diff_metrics: Some(DiffMetrics {
            match_pct: 87.5,
            orig_insns: 20,
            recomp_insns: 21,
            matched: 16,
            reg_only: 2,
            offset_imm: 1,
            target: 0,
            missing: 1,
            extra: 2,
        }),
        ..FunctionCheck::default()
    };
    assert_eq!(compute_match_pct("identical", &check), Some(100.0));
    assert_eq!(compute_match_pct("differs", &check), Some(87.5));
    let summary = format_diff_summary_json(&check).expect("diff summary json");
    assert!(summary.contains("\"matched\":16"), "{summary}");
    assert!(summary.contains("\"reg_only\":2"), "{summary}");
}

#[test]
fn skeleton_split_helpers_gate_and_batch_holes_cleanly() {
    use super::super::stages::skeleton_split::{
        append_skeleton_phase_a_instructions, build_skeleton_phase_b_prompt,
        should_use_skeleton_split,
    };
    use crate::engines::binary::disasm::{RegionKind, RegionPlan, RegionSlice};
    use crate::engines::llm::catalog::RetryStyle;
    use rebyte_core::config::ContextSpec;

    let default_ctx = ContextSpec::default();
    let t3_ctx = ContextSpec::t3_large_fn();
    assert!(!should_use_skeleton_split(
        4_000,
        &default_ctx,
        RetryStyle::SessionFeedback
    ));
    assert!(!should_use_skeleton_split(
        1_500,
        &t3_ctx,
        RetryStyle::SessionFeedback
    ));
    assert!(!should_use_skeleton_split(
        4_000,
        &t3_ctx,
        RetryStyle::StatelessFull
    ));
    assert!(should_use_skeleton_split(
        2_000,
        &t3_ctx,
        RetryStyle::SessionFeedback
    ));

    let mk = |idx: usize, off: u64, kind: RegionKind| RegionSlice {
        index: idx,
        hole_id: format!("HOLE_0x{off:x}"),
        kind,
        start_off: off,
        end_off: off + 0x200,
        start_va: 0x140001000 + off,
        end_va: 0x140001200 + off,
        insn_count: 40,
        callees: Vec::new(),
        field_offsets: Vec::new(),
        loop_count: 0,
        switch_count: 0,
        eh_states: Vec::new(),
        pseudo_hint: String::new(),
    };
    let plan = RegionPlan {
        function_va: 0x140001000,
        function_size: 2_048,
        regions: vec![
            mk(1, 0x0, RegionKind::PrologueGuards),
            mk(2, 0x200, RegionKind::MainLoop),
            mk(3, 0x400, RegionKind::CallPhase),
            mk(4, 0x600, RegionKind::Epilogue),
        ],
    };
    let phase_a = append_skeleton_phase_a_instructions("# Task", &plan, |_| None);
    assert!(phase_a.contains("# Region Decomposition Map"), "{phase_a}");
    assert!(phase_a.contains("HOLE_0x400") && phase_a.contains("HOLE_0x600"));

    let mid = build_skeleton_phase_b_prompt(
        &[
            "HOLE_0x400".to_string(),
            "HOLE_0x600".to_string(),
            "HOLE_0x800".to_string(),
        ],
        2,
    );
    assert!(
        mid.contains("Next Batch") && mid.contains("HOLE_0x800"),
        "{mid}"
    );
    let fin = build_skeleton_phase_b_prompt(&["HOLE_0x800".to_string()], 2);
    assert!(
        fin.contains("Final Pass") && fin.contains("Remove ALL `HOLE_`"),
        "{fin}"
    );
}

#[test]
fn event_bus_header_coordinator_and_stage_pipeline_work_synchronously() {
    use std::sync::{Arc, Mutex};

    use super::super::stages::{Stage, StageContext, StageOutcome, StagePipeline};
    use super::super::state::{
        EventBus, EventSubscriber, HeaderCoordinator, JobOptions, LoopEvent, find_header_dependents,
    };
    use crate::systems::selection::FunctionFilter;

    struct Collector(Arc<Mutex<Vec<String>>>);
    impl EventSubscriber for Collector {
        fn on_event(&self, event: &LoopEvent) {
            let tag = match event {
                LoopEvent::FunctionAccepted { outcome, .. } => format!("accepted:{outcome}"),
                LoopEvent::HeaderUpdated { stem, .. } => format!("header:{stem}"),
                LoopEvent::AttemptFinished { attempt, .. } => format!("attempt:{attempt}"),
            };
            self.0.lock().unwrap().push(tag);
        }
    }

    let seen = Arc::new(Mutex::new(Vec::new()));
    let bus = EventBus::new();
    bus.subscribe(Arc::new(Collector(Arc::clone(&seen))));
    assert_eq!(bus.subscriber_count(), 1);
    bus.publish(&LoopEvent::AttemptFinished {
        area: "shared".to_string(),
        stem: "Demo".to_string(),
        address: 0x140001000,
        stage: "L1".to_string(),
        attempt: 1,
        outcome: "equivalent".to_string(),
        match_pct: Some(92.0),
    });
    bus.publish(&LoopEvent::HeaderUpdated {
        area: "shared".to_string(),
        stem: "Demo".to_string(),
        path: std::path::PathBuf::from("engine/include/shared/Demo.h"),
        changed_by: 0x140001000,
    });
    bus.publish(&LoopEvent::FunctionAccepted {
        area: "shared".to_string(),
        stem: "Demo".to_string(),
        address: 0x140001000,
        outcome: "equivalent".to_string(),
        header_changed: true,
    });
    assert_eq!(
        *seen.lock().unwrap(),
        vec!["attempt:1", "header:Demo", "accepted:equivalent"]
    );

    // Per-class HeaderCoordinator returns the same mutex per `(area, stem)` and finds dependents.
    let coord = HeaderCoordinator::new();
    let m1 = coord.mutex_for("editor", "Base");
    let m2 = coord.mutex_for("editor", "Base");
    assert!(Arc::ptr_eq(&m1, &m2));

    let dir = tempfile::tempdir().unwrap();
    let src_dir = dir.path().join("engine/src/editor");
    std::fs::create_dir_all(&src_dir).unwrap();
    std::fs::write(src_dir.join("Base.cpp"), "#include \"editor/Base.h\"\n").unwrap();
    std::fs::write(
        src_dir.join("Child.cpp"),
        "#include \"editor/Child.h\"\n#include \"editor/Base.h\"\n",
    )
    .unwrap();
    std::fs::write(src_dir.join("Other.cpp"), "#include \"editor/Other.h\"\n").unwrap();
    let deps = find_header_dependents(dir.path(), "editor", "Base");
    assert_eq!(deps.len(), 1);
    assert_eq!(deps[0].1, "Child");

    // StagePipeline skips disabled stages and short-circuits on the first Handled stage.
    struct MockStage {
        name: &'static str,
        is_enabled: bool,
        outcome: StageOutcome,
        ran: Arc<Mutex<Vec<&'static str>>>,
    }
    impl Stage for MockStage {
        fn name(&self) -> &'static str {
            self.name
        }
        fn enabled(&self, _ladder: &catalog::Ladder, _options: &JobOptions) -> bool {
            self.is_enabled
        }
        fn run(&mut self, _ctx: &mut StageContext<'_>) -> Result<StageOutcome, crate::Error> {
            self.ran.lock().unwrap().push(self.name());
            Ok(self.outcome.clone())
        }
    }

    let order = Arc::new(Mutex::new(Vec::new()));
    let mut pipeline = StagePipeline::new(vec![
        Box::new(MockStage {
            name: "disabled",
            is_enabled: false,
            outcome: StageOutcome::Handled("nope".to_string()),
            ran: Arc::clone(&order),
        }),
        Box::new(MockStage {
            name: "first",
            is_enabled: true,
            outcome: StageOutcome::Continue,
            ran: Arc::clone(&order),
        }),
        Box::new(MockStage {
            name: "second",
            is_enabled: true,
            outcome: StageOutcome::Handled("equivalent".to_string()),
            ran: Arc::clone(&order),
        }),
        Box::new(MockStage {
            name: "unreachable",
            is_enabled: true,
            outcome: StageOutcome::Continue,
            ran: Arc::clone(&order),
        }),
    ]);
    let ladder = catalog::ladder(&catalog::default_pipeline(), Some("agy")).unwrap();
    let opts = JobOptions {
        filter: FunctionFilter::default(),
        first_step: 0,
        parallel_jobs: 1,
        unit_jobs: 1,
        ladder,
        agent: false,
        owner: "test".to_string(),
        deadline: None,
        token_budget: None,
        calls_offset: 0,
        prior_summaries: crate::systems::model_loop::PriorSummaries::default(),
    };
    let mut unit = recipe::UnitFile::default();
    let mut baseline = std::collections::HashMap::new();
    let mut warm = None;
    let mut ctx = StageContext {
        unit: &mut unit,
        address: 0x140001000,
        size: 32,
        options: &opts,
        baseline_identities: &mut baseline,
        warm_session: &mut warm,
        last_outcome: "not-run".to_string(),
        last_draft: None,
        last_feedback: None,
        warm_carry: None,
    };
    let out = pipeline.execute(&mut ctx).unwrap();
    assert_eq!(out, "equivalent");
    assert_eq!(*order.lock().unwrap(), vec!["first", "second"]);
}

#[test]
fn prior_summaries_shares_cross_wave_handoff_and_fast_aborts() {
    use crate::systems::model_loop::PriorSummaries;

    let wave1 = PriorSummaries::default();
    let wave2 = wave1.clone();

    wave1.insert(0x140001000, "Prior L1 draft + divergence".to_string());
    assert_eq!(
        wave2.get(0x140001000).as_deref(),
        Some("Prior L1 draft + divergence")
    );
    let warm_cont = "# Next function\n`FUN_140001000`";
    let with_prior = with_prior_step_summary(warm_cont, wave2.get(0x140001000).as_deref());
    assert!(with_prior.contains("Prior L1 draft + divergence"));

    wave2.remove(0x140001000);
    assert!(wave1.get(0x140001000).is_none());

    wave1.mark_aborted(0x1403078e0);
    assert!(wave2.is_aborted(0x1403078e0));
    assert!(!wave2.is_aborted(0x140001000));
}

#[test]
fn c2_hints_are_opt_in_and_only_for_near_misses() {
    use super::super::stages::c2_hints::maybe_append_c2_hints;
    use super::super::stages::context_providers::{BuiltinProvider, ContextProvider};
    use crate::engines::binary::disasm::DiffMetrics;
    use crate::systems::verify::unit_check as judge;

    let off = rebyte_core::config::ContextSpec::default();
    assert!(!BuiltinProvider::C2Hints.enabled(&off), "off by default");
    let on = rebyte_core::config::ContextSpec {
        c2_hints: true,
        ..rebyte_core::config::ContextSpec::default()
    };
    assert!(BuiltinProvider::C2Hints.enabled(&on));
    let far = judge::FunctionCheck {
        diff_metrics: Some(DiffMetrics {
            match_pct: 40.0,
            orig_insns: 10,
            recomp_insns: 12,
            matched: 4,
            reg_only: 0,
            offset_imm: 0,
            target: 3,
            missing: 2,
            extra: 4,
        }),
        ..judge::FunctionCheck::default()
    };
    let source = Path::new("/nonexistent/unit.cpp");
    let include = Path::new("/nonexistent/include");
    for (outcome, spec) in [("differs", &off), ("identical", &on), ("differs", &on)] {
        let mut feedback = "base".to_string();
        maybe_append_c2_hints(
            &mut feedback,
            outcome,
            &far,
            0x1400_1000,
            source,
            include,
            spec,
        );
        assert_eq!(
            feedback, "base",
            "{outcome} with c2_hints={}",
            spec.c2_hints
        );
    }
}
