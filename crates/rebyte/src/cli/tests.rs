//! CLI argument parsing tests covering subcommand flags, defaults, conflicts, and value parsers.

use std::path::PathBuf;

use clap::Parser;

use super::arguments::*;
use super::generate::GenerateArgs;
use super::library::LibraryArgs;
use super::llm::{LadderAction, LlmAction, StageArg};
use super::verify::VerifyArgs;
use crate::engines::llm::catalog::LadderSelection as LadderArgs;
use crate::systems::agent_session::AgentArgs;
use crate::systems::band_sweep::SweepArgs;
use crate::systems::model_loop::RunArgs;
use crate::systems::selection::{Selection, WorkState};

/// Makes this test thread's active project define the `p1` and `sub25` bands and the `p2-all` group.
fn use_fixture_bands() {
    rebyte_core::project::set_thread_active(Some(crate::runtime::test_support::config(&[
        (
            "size_bands.bands",
            r#"[{"id": "p1", "description": "", "min_bytes": 0, "max_bytes": 1000, "all_engine": false, "areas": ["uav"]},
                {"id": "sub25", "description": "", "min_bytes": 0, "max_bytes": 25, "all_engine": true}]"#,
        ),
        (
            "size_bands.groups",
            r#"[{"id": "p2-all", "bands": ["sub25"]}]"#,
        ),
    ])));
}

fn run_of(argv: &[&str]) -> Command {
    let mut full = vec!["rebyte"];
    full.extend(argv.iter());
    Cli::try_parse_from(full).unwrap().command
}

#[test]
fn run_names_are_required() {
    assert!(Cli::try_parse_from(["rebyte", "run"]).is_err());
}

#[test]
fn status_takes_optional_name_and_rejects_removed_svg_flag() {
    let Command::Status { name } = run_of(&["status"]) else {
        panic!("not a status command");
    };
    assert_eq!(name, None);
    let Command::Status { name } = run_of(&["status", "render"]) else {
        panic!("not a status command");
    };
    assert_eq!(name.as_deref(), Some("render"));
    assert!(Cli::try_parse_from(["rebyte", "status", "--svg", "documentation/status"]).is_err());
}

#[test]
fn verify_takes_a_time_budget_and_update_but_not_with_the_selftest() {
    let Command::Verify(VerifyArgs {
        names,
        jobs,
        selftest,
        seconds,
        update,
        reopen,
        accept,
        changed,
        non_code,
        float_audit,
        fp_precise,
        json,
    }) = run_of(&["verify", "targets"])
    else {
        panic!("not a verify command");
    };
    assert_eq!(names, ["targets"]);
    assert_eq!(
        (
            jobs,
            selftest,
            seconds,
            update,
            changed,
            non_code,
            float_audit,
            fp_precise,
            json
        ),
        (6, false, None, false, false, false, false, false, false)
    );
    assert!(reopen.is_empty());
    assert!(accept.is_empty());
    let Command::Verify(VerifyArgs {
        seconds,
        update,
        accept,
        changed,
        ..
    }) = run_of(&[
        "verify",
        "--seconds",
        "1800",
        "--update",
        "--accept",
        "0x140e34ab0",
        "--changed",
    ])
    else {
        panic!("not a verify command");
    };
    assert_eq!(
        (seconds, update, accept.as_slice(), changed),
        (Some(1800), true, [0x140e34ab0].as_slice(), true)
    );
    assert!(Cli::try_parse_from(["rebyte", "verify", "--seconds", "0"]).is_err());
    assert!(Cli::try_parse_from(["rebyte", "verify", "--selftest", "--update"]).is_err());
    assert!(
        Cli::try_parse_from(["rebyte", "verify", "--selftest", "--accept", "0x140e34ab0"]).is_err()
    );
    assert!(Cli::try_parse_from(["rebyte", "verify", "--selftest", "--changed"]).is_err());
    assert!(Cli::try_parse_from(["rebyte", "verify", "--selftest", "--seconds", "9"]).is_err());
}

#[test]
fn reopen_names_addresses_and_needs_update() {
    let Command::Verify(VerifyArgs { names, reopen, .. }) = run_of(&[
        "verify",
        "TankType",
        "--update",
        "--reopen",
        "0x140eebc60",
        "140EEBC70",
    ]) else {
        panic!("not a verify command");
    };
    assert_eq!(names, ["TankType"]);
    assert_eq!(reopen, [0x140eebc60, 0x140eebc70]);
    assert!(Cli::try_parse_from(["rebyte", "verify", "--reopen", "0x140eebc60"]).is_err());
    assert!(Cli::try_parse_from(["rebyte", "verify", "--update", "--reopen", "TankType"]).is_err());
    assert!(Cli::try_parse_from(["rebyte", "verify", "--update", "--reopen"]).is_err());
}

#[test]
fn fn_selects_functions_without_names_and_only_is_gone() {
    let Command::Run(RunArgs { selection, .. }) =
        run_of(&["run", "--fn", "0x140953c70", "--fn", "140953d00"])
    else {
        panic!("not a run command");
    };
    assert!(selection.names.is_empty());
    assert_eq!(selection.functions, [0x1_4095_3c70, 0x1_4095_3d00]);
    let Command::Run(RunArgs { selection, .. }) = run_of(&[
        "run",
        "audio",
        "--state",
        "open,parked",
        "--min-bytes",
        "10",
        "--max-bytes",
        "300",
        "--limit",
        "2",
    ]) else {
        panic!("not a run command");
    };
    assert_eq!(
        selection,
        Selection {
            names: vec!["audio".to_string()],
            states: vec![WorkState::Open, WorkState::Parked],
            min_bytes: Some(10),
            max_bytes: Some(300),
            limit: Some(2),
            ..Selection::default()
        }
    );
    for bad in [
        &["run", "U", "--only", "0x1"][..],
        &["run", "U", "--fn", "0x1"],
        &["run", "U", "--band", "sub25", "--max-bytes", "9"],
        &["run", "U", "--state", "identical"],
        &["run", "U", "--limit", "0"],
        &["agent", "U", "--include-parked"],
    ] {
        let mut argv = vec!["rebyte"];
        argv.extend_from_slice(bad);
        assert!(Cli::try_parse_from(argv).is_err(), "{bad:?}");
    }
}

#[test]
fn run_args_round_trip_through_the_job_parameters() {
    let Command::Run(args) = run_of(&[
        "run",
        "--fn",
        "0x140953c70",
        "--model",
        "claude/sonnet:low",
        "--tries",
        "2",
        "--from-step",
        "2",
        "--agent",
    ]) else {
        panic!("not a run command");
    };
    let params = serde_json::to_value(&args).unwrap();
    assert_eq!(params["functions"], serde_json::json!([0x1_4095_3c70u64]));
    assert_eq!(params["jobs"], 1);
    let back: RunArgs = serde_json::from_value(params).unwrap();
    assert_eq!(back, args);
}

#[test]
fn agent_and_no_agent_override_each_other() {
    let agent_of = |argv: &[&str]| {
        let Command::Run(RunArgs { agent, .. }) = run_of(argv) else {
            panic!("not a run command");
        };
        agent
    };
    assert!(agent_of(&["run", "U", "--no-agent", "--agent"]));
    assert!(!agent_of(&["run", "U", "--agent", "--no-agent"]));
    assert!(Cli::try_parse_from(["rebyte", "run", "U", "--from-step", "0"]).is_err());
}

#[test]
fn run_defaults_match_specification() {
    let Command::Run(RunArgs {
        selection,
        jobs,
        unit_jobs,
        from_step,
        ladder,
        commit,
        ..
    }) = run_of(&["run", "U"])
    else {
        panic!("not a run command");
    };
    assert_eq!((selection.min_bytes, selection.max_bytes), (None, None));
    assert_eq!((jobs, unit_jobs, from_step), (1, 1, 1));
    assert_eq!(ladder, LadderArgs::default());
    assert!(!commit);
    let Command::Run(RunArgs { unit_jobs, .. }) = run_of(&["run", "U", "--unit-jobs", "4"]) else {
        panic!("not a run command");
    };
    assert_eq!(unit_jobs, 4);
    assert!(Cli::try_parse_from(["rebyte", "run", "U", "--unit-jobs", "0"]).is_err());
}

fn ladder_of(args: &[&str]) -> LadderArgs {
    let Command::Run(RunArgs { ladder, .. }) = run_of(args) else {
        panic!("not a run command");
    };
    ladder
}

#[test]
fn ladder_and_model_flags_parse_and_the_old_ones_are_gone() {
    assert_eq!(
        ladder_of(&["run", "U", "--ladder", "agy-claude"])
            .ladder
            .as_deref(),
        Some("agy-claude")
    );
    let single = ladder_of(&["run", "U", "--model", "claude/sonnet:low", "--tries", "4"]);
    assert_eq!(
        (single.ladder, single.model.as_deref(), single.tries),
        (None, Some("claude/sonnet:low"), Some(4))
    );
    for bad in [
        &["run", "U", "--ladder", "claude", "--model", "claude/opus"][..],
        &["run", "U", "--tries", "2"],
        &["run", "U", "--model", "claude/opus", "--tries", "0"],
        &["run", "U", "--caller", "agy"],
        &["run", "U", "--models", "a", "b"],
        &["run", "U", "--steps", "agy-claude"],
        &["run", "U", "--tries-per-step", "4"],
    ] {
        let mut argv = vec!["rebyte"];
        argv.extend_from_slice(bad);
        assert!(Cli::try_parse_from(argv).is_err(), "{bad:?}");
    }
    use_fixture_bands();
    for (command, target) in [("agent", "U"), ("sweep", "p1")] {
        let single = ["rebyte", command, target, "--model", "muse/spark-1.3:high"];
        assert!(Cli::try_parse_from(single).is_ok(), "{command}");
        let old = ["rebyte", command, target, "--caller", "muse"];
        assert!(Cli::try_parse_from(old).is_err(), "{command}");
    }
}

#[test]
fn sweep_defaults_match_specification() {
    use_fixture_bands();
    let mut full = vec!["rebyte", "sweep"];
    let command = Cli::try_parse_from(full.clone()).unwrap().command;
    let Command::Sweep(SweepArgs {
        phase,
        jobs,
        ladder,
        no_commit,
        no_verify,
        ..
    }) = command
    else {
        panic!("not a sweep command");
    };
    assert_eq!((phase.as_str(), jobs), ("list", 20));
    assert_eq!(ladder, LadderArgs::default());
    assert!(!no_commit && !no_verify);
    full.push("p2-all");
    let Command::Sweep(SweepArgs { phase, .. }) = Cli::try_parse_from(full).unwrap().command else {
        panic!("not a sweep command");
    };
    assert_eq!(phase, "p2-all");
    for band_id in rebyte_core::size_bands::size_band_ids().into_iter().chain(
        rebyte_core::size_bands::size_band_groups()
            .into_iter()
            .map(|group| group.id),
    ) {
        let Command::Sweep(SweepArgs { phase, .. }) = run_of(&["sweep", &band_id]) else {
            panic!("not a sweep command for {band_id}");
        };
        assert_eq!(phase, band_id);
    }
    assert!(Cli::try_parse_from(["rebyte", "sweep", "dashboard"]).is_err());
    assert!(Cli::try_parse_from(["rebyte", "sweep", "watch"]).is_err());
    assert!(Cli::try_parse_from(["rebyte", "sweep", "p1", "--port", "8765"]).is_err());
}

#[test]
fn library_flags_parse() {
    let Command::Library(LibraryArgs {
        names,
        msvc,
        dry_run,
        min_bytes,
        jobs,
        ..
    }) = Cli::try_parse_from(["rebyte", "library", "cpp-runtime", "--msvc", "--dry-run"])
        .unwrap()
        .command
    else {
        panic!("not a library command");
    };
    assert_eq!(names, vec!["cpp-runtime"]);
    assert!(msvc && dry_run);
    assert_eq!(min_bytes, crate::systems::library_match::DEFAULT_MIN_BYTES);
    assert_eq!(jobs, 8);
}

#[test]
fn generate_flags_parse() {
    let Command::Generate(GenerateArgs {
        names,
        max_bytes,
        jobs,
        dry_run,
        no_clones,
    }) = Cli::try_parse_from([
        "rebyte",
        "generate",
        "debug",
        "jobs",
        "--dry-run",
        "--jobs",
        "4",
    ])
    .unwrap()
    .command
    else {
        panic!("not a generate command");
    };
    assert_eq!(names, vec!["debug", "jobs"]);
    assert_eq!(
        max_bytes,
        crate::systems::pattern_generator::DEFAULT_MAX_BYTES
    );
    assert_eq!(jobs, 4);
    assert!(dry_run && !no_clones);
    assert!(Cli::try_parse_from(["rebyte", "gen", "debug"]).is_err());
}

#[test]
fn run_agent_flags_and_agent_subcommand_parse() {
    let Command::Run(RunArgs {
        agent,
        agent_budget,
        ..
    }) = run_of(&["run", "U"])
    else {
        panic!("not a run command");
    };
    assert!(!agent);
    assert_eq!(agent_budget, None);

    let Command::Run(RunArgs {
        agent,
        agent_budget,
        ..
    }) = run_of(&["run", "U", "--agent", "--agent-budget", "40"])
    else {
        panic!("not a run command");
    };
    assert!(agent);
    assert_eq!(agent_budget, Some(40));
    assert!(Cli::try_parse_from(["rebyte", "run", "U", "--agent-budget", "0"]).is_err());
    assert!(Cli::try_parse_from(["rebyte", "run", "U", "--l3"]).is_err());
    assert!(Cli::try_parse_from(["rebyte", "run", "U", "--l3-budget", "40"]).is_err());

    let Command::Agent(AgentArgs {
        selection,
        budget,
        jobs,
        ladder,
        no_park,
        ..
    }) = Cli::try_parse_from([
        "rebyte",
        "agent",
        "--fn",
        "0x140123450",
        "--budget",
        "30",
        "--no-park",
    ])
    .unwrap()
    .command
    else {
        panic!("not an agent command");
    };
    assert_eq!(selection, Selection::function(0x1_4012_3450));
    assert_eq!(budget, Some(30));
    assert_eq!(jobs, 1);
    assert_eq!(ladder, LadderArgs::default());
    assert!(no_park);
    assert!(Cli::try_parse_from(["rebyte", "agent", "U", "--budget", "0"]).is_err());
    assert!(Cli::try_parse_from(["rebyte", "l3", "U"]).is_err());
}

#[test]
fn waive_subcommands_parse() {
    let Command::Waive {
        action:
            WaiveAction::Sign {
                unit,
                address,
                reason,
                signer,
                instructions,
                no_update,
            },
    } = Cli::try_parse_from([
        "rebyte",
        "waive",
        "sign",
        "SuppressCache",
        "0x1413ac8e0",
        "--reason",
        "unreachable branch",
        "--signer",
        "Sam",
        "--instructions",
        "0x1413aca67,0x1413aca6b",
        "--no-update",
    ])
    .unwrap()
    .command
    else {
        panic!("not a waive sign command");
    };
    assert_eq!(unit, "SuppressCache");
    assert_eq!(address, 0x1413ac8e0);
    assert_eq!(reason, "unreachable branch");
    assert_eq!(signer.as_deref(), Some("Sam"));
    assert_eq!(instructions, vec![0x1413aca67, 0x1413aca6b]);
    assert!(no_update);

    let Command::Waive {
        action: WaiveAction::Inspect { names, only },
    } = Cli::try_parse_from([
        "rebyte",
        "waive",
        "inspect",
        "SuppressCache",
        "--only",
        "0x1413ac8e0",
    ])
    .unwrap()
    .command
    else {
        panic!("not a waive inspect command");
    };
    assert_eq!(names, vec!["SuppressCache"]);
    assert_eq!(only, vec![0x1413ac8e0]);

    let Command::Waive {
        action: WaiveAction::List { json },
    } = Cli::try_parse_from(["rebyte", "waive", "list", "--json"])
        .unwrap()
        .command
    else {
        panic!("not a waive list command");
    };
    assert!(json);
}

#[test]
fn split_and_watch_parse_and_legacy_commands_removed() {
    let Command::Split { names, dry_run } = run_of(&["split", "tankorcar", "--dry-run"]) else {
        panic!("not a split command");
    };
    assert_eq!(names, vec!["tankorcar"]);
    assert!(dry_run);

    assert!(Cli::try_parse_from(["rebyte", "dashboard", "--repo", "/tmp/example"]).is_err());

    let Command::Watch { repo, once } = run_of(&["watch", "--once"]) else {
        panic!("not a watch command");
    };
    assert_eq!(repo, None);
    assert!(once);

    assert!(Cli::try_parse_from(["rebyte", "serve", "--port-file", "p"]).is_err());
    assert!(
        Cli::try_parse_from(["rebyte", "check", "--port-file", "p", "--request-file", "r"])
            .is_err()
    );
    assert!(Cli::try_parse_from(["rebyte", "convert"]).is_err());
}

#[test]
fn global_storage_flags_and_config_inspect_embed_parse() {
    let parsed = Cli::try_parse_from([
        "rebyte",
        "--db",
        "tmp/rebyte.db",
        "--export-db",
        "tmp/ghidra.db",
        "--worktree",
        "wt1",
        "config",
        "set",
        "target.image_base",
        "0x140000000",
    ])
    .unwrap();
    assert_eq!(parsed.db, Some(PathBuf::from("tmp/rebyte.db")));
    assert_eq!(parsed.export_db, Some(PathBuf::from("tmp/ghidra.db")));
    assert_eq!(parsed.worktree.as_deref(), Some("wt1"));
    let Command::Config {
        action: ConfigAction::Set { key, value },
    } = parsed.command
    else {
        panic!("not config set");
    };
    assert_eq!(
        (key.as_str(), value.as_str()),
        ("target.image_base", "0x140000000")
    );

    let Command::Inspect {
        action:
            InspectAction::Similar {
                address,
                compare_ranking,
                json,
            },
    } = run_of(&[
        "inspect",
        "similar",
        "0x1413ac580",
        "--compare-ranking",
        "--json",
    ])
    else {
        panic!("not inspect similar");
    };
    assert_eq!(address, 0x1413ac580);
    assert!(compare_ranking && json);

    let Command::Embed {
        action:
            EmbedAction::Backfill {
                model,
                dim,
                limit,
                dry_run,
            },
    } = run_of(&[
        "embed",
        "backfill",
        "--model",
        "gemini-embedding-2",
        "--dim",
        "256",
        "--limit",
        "5",
        "--dry-run",
    ])
    else {
        panic!("not embed backfill");
    };
    assert_eq!(model.as_deref(), Some("gemini-embedding-2"));
    assert_eq!((dim, limit, dry_run), (Some(256), Some(5), true));
    assert!(Cli::try_parse_from(["rebyte", "embed", "compare"]).is_err());
}

#[test]
fn phase3_daemon_ui_jobs_controls_and_worktree_parse() {
    let parsed = Cli::try_parse_from(["rebyte", "daemon", "--idle-timeout", "60"]).unwrap();
    let Command::Daemon {
        idle_timeout,
        auto_started,
        action,
    } = parsed.command
    else {
        panic!("not daemon command");
    };
    assert_eq!(idle_timeout, Some(60));
    assert!(!auto_started);
    assert!(action.is_none());

    // Headless invariant: `rebyte daemon --ui` and legacy `rebyte app` MUST NOT exist.
    assert!(Cli::try_parse_from(["rebyte", "daemon", "--ui"]).is_err());
    assert!(Cli::try_parse_from(["rebyte", "app"]).is_err());

    let Command::Daemon {
        action: Some(DaemonAction::Config { idle_timeout, json }),
        ..
    } = run_of(&["daemon", "config", "--idle-timeout", "180", "--json"])
    else {
        panic!("not daemon config");
    };
    assert_eq!(idle_timeout, Some(180));
    assert!(json);

    let Command::Daemon {
        action: Some(DaemonAction::Stop { now }),
        ..
    } = run_of(&["daemon", "stop", "--now"])
    else {
        panic!("not daemon stop");
    };
    assert!(now);

    let Command::Ui { repo } = run_of(&["ui"]) else {
        panic!("not ui");
    };
    assert_eq!(repo, None);

    let detached = Cli::try_parse_from(["rebyte", "verify", "targets", "--detach"]).unwrap();
    assert!(detached.detach);

    let Command::Jobs {
        action: None,
        state,
        json,
    } = run_of(&["jobs", "--state", "paused", "--json"])
    else {
        panic!("not jobs");
    };
    assert_eq!(state.as_deref(), Some("paused"));
    assert!(json);
    let Command::Jobs {
        action: Some(JobsAction::Show { id, json }),
        ..
    } = run_of(&["jobs", "show", "7"])
    else {
        panic!("not jobs show");
    };
    assert_eq!((id, json), (7, false));

    let Command::Stop { job, all, now } = run_of(&["stop", "--job", "42", "--now"]) else {
        panic!("not stop");
    };
    assert_eq!(job, Some(42));
    assert!(!all && now);
    assert!(Cli::try_parse_from(["rebyte", "stop", "--job", "1", "--all"]).is_err());
    assert!(Cli::try_parse_from(["rebyte", "stop", "--graceful"]).is_err());

    let Command::Pause { all, now, .. } = run_of(&["pause", "--all"]) else {
        panic!("not pause");
    };
    assert!(all && !now);
    assert!(Cli::try_parse_from(["rebyte", "pause", "--graceful"]).is_err());

    let Command::Resume { job, all, .. } = run_of(&["resume", "--all"]) else {
        panic!("not resume");
    };
    assert!(job.is_none() && all);
    let Command::Resume {
        job, jobs, ladder, ..
    } = run_of(&[
        "resume",
        "--job",
        "3",
        "--jobs",
        "2",
        "--ladder",
        "claude-fast",
    ])
    else {
        panic!("not resume");
    };
    assert_eq!(
        (job, jobs, ladder.as_deref()),
        (Some(3), Some(2), Some("claude-fast"))
    );
    assert!(Cli::try_parse_from(["rebyte", "resume", "--jobs", "2"]).is_err());
    assert!(Cli::try_parse_from(["rebyte", "resume", "--all", "--ladder", "claude"]).is_err());

    let Command::Pools {
        action: Some(PoolsAction::Clear { group }),
    } = run_of(&["pools", "clear", "agy-gemini"])
    else {
        panic!("not pools clear");
    };
    assert_eq!(group, "agy-gemini");
    assert!(matches!(
        run_of(&["pools"]),
        Command::Pools { action: None }
    ));

    let Command::Worktree {
        action: WorktreeAction::Remove { name },
    } = run_of(&["worktree", "remove", "ai"])
    else {
        panic!("not worktree remove");
    };
    assert_eq!(name, "ai");
}

#[test]
fn llm_prompt_parses_selection_ladder_stage_and_out() {
    let Command::Llm {
        action:
            LlmAction::Prompt {
                selection,
                ladder,
                stage,
                out,
            },
    } = run_of(&["llm", "prompt", "--fn", "0x140168b30"])
    else {
        panic!("not llm prompt");
    };
    assert_eq!(selection, Selection::function(0x1_4016_8b30));
    assert_eq!(
        (ladder, stage, out),
        (LadderArgs::default(), StageArg::Step, None)
    );

    let Command::Llm {
        action: LlmAction::Prompt {
            ladder, stage, out, ..
        },
    } = run_of(&[
        "llm",
        "prompt",
        "--fn",
        "0x140168b30",
        "--model",
        "gemini-api/tier-l1",
        "--stage",
        "agent",
        "--out",
        "dump",
    ])
    else {
        panic!("not llm prompt");
    };
    assert_eq!(ladder.model.as_deref(), Some("gemini-api/tier-l1"));
    assert_eq!(stage, StageArg::Agent);
    assert_eq!(out, Some(PathBuf::from("dump")));
    assert!(
        Cli::try_parse_from(["rebyte", "llm", "prompt", "--fn", "0x1", "--caller", "agy"]).is_err()
    );
    assert!(
        Cli::try_parse_from(["rebyte", "llm", "prompt", "--fn", "0x1", "--stage", "l9"]).is_err()
    );
    assert!(Cli::try_parse_from(["rebyte", "llm", "prompt", "0x1"]).is_ok_and(|cli| matches!(
        cli.command,
        Command::Llm { action: LlmAction::Prompt { selection, .. } } if selection.names == ["0x1"]
    )));
}

#[test]
fn llm_ladder_parses_ladder_size_and_json() {
    let Command::Llm {
        action: LlmAction::Ladder { action: None, show },
    } = run_of(&[
        "llm", "ladder", "--ladder", "agy-fast", "--size", "300", "--json",
    ])
    else {
        panic!("not llm ladder");
    };
    assert_eq!(
        (show.ladder.ladder.as_deref(), show.size, show.json),
        (Some("agy-fast"), Some(300), true)
    );
    let Command::Llm {
        action:
            LlmAction::Ladder {
                action: Some(LadderAction::Show(explicit)),
                ..
            },
    } = run_of(&[
        "llm", "ladder", "show", "--ladder", "agy-fast", "--size", "300", "--json",
    ])
    else {
        panic!("not llm ladder show");
    };
    assert_eq!(explicit, show);
    assert!(Cli::try_parse_from(["rebyte", "llm", "ladder", "--steps", "agy-fast"]).is_err());
}

#[test]
fn llm_ladder_set_takes_a_file_or_a_default_and_reset_takes_nothing() {
    let Command::Llm {
        action:
            LlmAction::Ladder {
                action:
                    Some(LadderAction::Set {
                        file,
                        default_ladder,
                    }),
                ..
            },
    } = run_of(&["llm", "ladder", "set", "--default", "agy"])
    else {
        panic!("not llm ladder set");
    };
    assert_eq!((file, default_ladder.as_deref()), (None, Some("agy")));
    assert!(Cli::try_parse_from(["rebyte", "llm", "ladder", "set"]).is_err());
    assert!(matches!(
        run_of(&["llm", "ladder", "reset"]),
        Command::Llm {
            action: LlmAction::Ladder {
                action: Some(LadderAction::Reset),
                ..
            }
        }
    ));
    assert!(Cli::try_parse_from(["rebyte", "llm", "ladder", "--json", "reset"]).is_err());
}

#[test]
fn llm_ping_takes_one_model_reference() {
    let Command::Llm {
        action: LlmAction::Ping { model },
    } = run_of(&["llm", "ping", "claude/sonnet:low"])
    else {
        panic!("not llm ping");
    };
    assert_eq!(model, "claude/sonnet:low");
    assert!(Cli::try_parse_from(["rebyte", "llm", "ping"]).is_err());
}

#[test]
fn llm_show_parses_model_and_json() {
    let Command::Llm {
        action: LlmAction::Show { model, json },
    } = run_of(&["llm", "show", "claude/sonnet:low", "--json"])
    else {
        panic!("not llm show");
    };
    assert_eq!((model.as_str(), json), ("claude/sonnet:low", true));
}

#[test]
fn objdiff_parses_address_out_and_no_compile() {
    let Command::Objdiff(super::objdiff::ObjdiffArgs {
        address,
        out,
        no_compile,
    }) = run_of(&["objdiff", "0x1405ac8e0", "--out", "out/dir", "--no-compile"])
    else {
        panic!("not objdiff");
    };
    assert_eq!(address, 0x1405ac8e0);
    assert_eq!(out, Some(PathBuf::from("out/dir")));
    assert!(no_compile);
    assert!(Cli::try_parse_from(["rebyte", "objdiff"]).is_err());
    assert!(Cli::try_parse_from(["rebyte", "objdiff", "not_hex"]).is_err());
}

#[test]
fn trial_and_setup_kuna_src_parse() {
    let Command::Trial(args) = run_of(&[
        "trial",
        "--fn",
        "0x1405ac8e0",
        "--fn",
        "0x140123450",
        "--variant",
        "ghidra=pseudoc:ghidra,obj_diff:off",
        "--variant",
        "kuna=pseudoc:kuna,obj_diff:on",
        "--model",
        "agy/gemini-4-hydrogen:low",
        "--tries",
        "2",
        "--jobs",
        "4",
    ]) else {
        panic!("not trial");
    };
    assert_eq!(args.fns, vec![0x1405ac8e0, 0x140123450]);
    assert_eq!(args.variants.len(), 2);
    assert_eq!(args.tries, 2);
    assert_eq!(args.jobs, 4);
    assert!(Cli::try_parse_from(["rebyte", "trial", "--fn", "0x1405ac8e0"]).is_err());

    let Command::Setup(setup_args) =
        run_of(&["setup", "--kuna-src", "/opt/kuna", "--accept-msvc-license"])
    else {
        panic!("not setup");
    };
    assert_eq!(setup_args.kuna_src, Some(PathBuf::from("/opt/kuna")));
    assert!(setup_args.accept_msvc_license);

    let Command::Doctor(doc_args) = run_of(&["doctor", "--json", "--fix-stale"]) else {
        panic!("not doctor");
    };
    assert!(doc_args.json && doc_args.fix_stale);
}

#[test]
fn tier3_cli_flags_and_subcommands_parse() {
    use super::peer::{PeerAction as PA, PeerCacheAction as PCA};

    let ins = |a: &[&str]| match run_of(a) {
        Command::Inspect {
            action: InspectAction::Insights { mine, limit, json },
        } => (mine, limit, json),
        _ => panic!("not insights"),
    };
    assert_eq!(ins(&["inspect", "insights"]), (false, None, false));
    assert_eq!(
        ins(&["inspect", "insights", "--mine", "--limit", "5", "--json"]),
        (true, Some(5), true)
    );
    assert!(Cli::try_parse_from(["rebyte", "inspect", "insights", "--limit", "0"]).is_err());

    let ver = |a: &[&str]| match run_of(a) {
        Command::Verify(v) => (
            v.names.len(),
            v.non_code,
            v.float_audit,
            v.fp_precise,
            v.json,
        ),
        _ => panic!("not verify"),
    };
    assert_eq!(
        ver(&["verify", "--non-code", "--json", "shared", "editor"]),
        (2, true, false, false, true)
    );
    assert_eq!(
        ver(&["verify", "--float-audit", "--fp-precise", "physics"]),
        (1, false, true, true, false)
    );
    for bad in [
        &["verify", "--fp-precise"][..],
        &["verify", "--non-code", "--update"],
        &["verify", "--non-code", "--selftest"],
        &["verify", "--non-code", "--float-audit"],
        &["verify", "--float-audit", "--update"],
        &["verify", "--float-audit", "--selftest"],
    ] {
        assert!(Cli::try_parse_from(std::iter::once("rebyte").chain(bad.iter().copied())).is_err());
    }

    let pc = |a: &[&str]| match run_of(a) {
        Command::Peer {
            action: PA::Cache { action },
        } => match action {
            PCA::Status { json } => (json, None, 0),
            PCA::Sync { peer, limit } => (false, peer, limit),
        },
        _ => panic!("not peer cache"),
    };
    assert_eq!(pc(&["peer", "cache", "status", "--json"]), (true, None, 0));
    assert_eq!(pc(&["peer", "cache", "status"]), (false, None, 0));
    assert_eq!(pc(&["peer", "cache", "sync"]), (false, None, 256));
    assert_eq!(
        pc(&["peer", "cache", "sync", "David", "--limit", "64"]),
        (false, Some("David".into()), 64)
    );
}
