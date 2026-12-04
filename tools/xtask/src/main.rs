#![forbid(unsafe_code)]
//! Repository maintenance runner (`cargo xtask`).

mod code_map;
mod commands;
mod laws;

use std::path::Path;
use std::process::ExitCode;

use commands::{git_hook, package_ui, process, repo_paths};
use laws::{LAWS, Severity, Verdict};

fn usage() -> &'static str {
    "usage: cargo xtask <command>

commands:
  check fmt                   Check formatting across the workspace
  check clippy                Run clippy across all workspace targets with -D warnings
  check test                  Run workspace unit and integration tests
  check laws [--only <law>]   Run static repository law checkers
  check links                 Verify markdown links, anchors, and doc naming
  check code-map              Verify documentation/architecture/code_map.md and symbols/*.md
  check all                   Run all workspace checks
  code-map                    Regenerate documentation/architecture/code_map.md and symbols/*.md
  install-hooks               Install the pre-commit and prepare-commit-msg hooks and clear core.hooksPath
  package [ui]                Build release rebyte & rebyte-report into .rebyte/bin/
  help                        Print this help message"
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code as u8),
        Err(err) => {
            eprintln!("xtask: {err}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<i32, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "help" | "-h" | "--help") {
        println!("{}", usage());
        return Ok(0);
    }

    let root = repo_paths::root()?;
    match args[0].as_str() {
        "check" => run_check(&root, &args[1..]),
        "code-map" => code_map::write_code_map(&root),
        "install-hooks" => git_hook::install_hooks(&root),
        "package" => match args.get(1).map(String::as_str) {
            None | Some("ui") => package_ui::package_ui(&root),
            other => Err(format!(
                "unknown package target {other:?}; expected no target or `ui`"
            )),
        },
        other => Err(format!("unknown xtask command `{other}`\n\n{}", usage())),
    }
}

fn run_check(root: &Path, args: &[String]) -> Result<i32, String> {
    let Some(sub) = args.first().map(String::as_str) else {
        return Err(format!("missing `check` target\n\n{}", usage()));
    };
    match sub {
        "fmt" => process::run_cmd(root, "cargo", &["fmt", "--all", "--", "--check"]),
        "clippy" => process::run_cmd(
            root,
            "cargo",
            &[
                "clippy",
                "--locked",
                "--all-targets",
                "--workspace",
                "--",
                "-D",
                "warnings",
            ],
        ),
        "test" => process::run_cmd(root, "cargo", &["test", "--locked", "--workspace"]),
        "links" => run_laws(root, Some(&["doc-links".to_string()])),
        "laws" => {
            let mut only = Vec::new();
            let mut i = 1usize;
            while i < args.len() {
                if args[i] == "--only" {
                    i += 1;
                    while i < args.len() && !args[i].starts_with('-') {
                        only.push(args[i].clone());
                        i += 1;
                    }
                    if only.is_empty() {
                        return Err(format!(
                            "`--only` requires at least one law from: {}",
                            LAWS.join(", ")
                        ));
                    }
                } else {
                    only.push(args[i].clone());
                    i += 1;
                }
            }
            let filter = (!only.is_empty()).then_some(only.as_slice());
            run_laws(root, filter)
        }
        "code-map" => code_map::check_code_map(root),
        "all" => {
            for (label, gate) in [
                ("fmt", Gate::Fmt),
                ("clippy", Gate::Clippy),
                ("test", Gate::Test),
                ("laws", Gate::Laws),
                ("code-map", Gate::CodeMap),
            ] {
                println!("==> xtask check {label}");
                let code = match gate {
                    Gate::Fmt => {
                        process::run_cmd(root, "cargo", &["fmt", "--all", "--", "--check"])?
                    }
                    Gate::Clippy => process::run_cmd(
                        root,
                        "cargo",
                        &[
                            "clippy",
                            "--locked",
                            "--all-targets",
                            "--workspace",
                            "--",
                            "-D",
                            "warnings",
                        ],
                    )?,
                    Gate::Test => {
                        process::run_cmd(root, "cargo", &["test", "--locked", "--workspace"])?
                    }
                    Gate::Laws => run_laws(root, None)?,
                    Gate::CodeMap => code_map::check_code_map(root)?,
                };
                if code != 0 {
                    return Ok(code);
                }
            }
            Ok(0)
        }
        other => Err(format!("unknown check target `{other}`\n\n{}", usage())),
    }
}

enum Gate {
    Fmt,
    Clippy,
    Test,
    Laws,
    CodeMap,
}

fn run_laws(root: &Path, only: Option<&[String]>) -> Result<i32, String> {
    let report = laws::run_all(root, only);
    for outcome in &report.outcomes {
        println!(
            "[{}] {}: {}",
            outcome.verdict.label(),
            outcome.law,
            outcome.summary
        );
        for f in &outcome.findings {
            let sev = match f.severity {
                Severity::Error => "error",
                Severity::Warn => "warn",
            };
            let loc = match (&f.path, f.line) {
                (Some(p), Some(line)) => format!("{}:{line}", display_rel(root, p)),
                (Some(p), None) => display_rel(root, p),
                (None, _) => "<repo>".to_string(),
            };
            println!("  {sev}: {loc}: {}", f.message);
        }
    }
    if report.verdict == Verdict::NotRun {
        return Ok(2);
    }
    Ok(report.verdict.exit_code())
}

fn display_rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}
