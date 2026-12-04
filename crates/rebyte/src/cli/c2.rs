//! `rebyte c2 …`: trace the MSVC back end (`c2.dll`) while it compiles one function.

use std::path::PathBuf;

use clap::{Args, Subcommand};
use rebyte_core::job_context::emit_stdout;
use rebyte_core::workspace as paths;

use super::RunContext;
use crate::Error;
use crate::engines::c2trace::run::compare_objects;
use crate::systems::c2_tools::target::{TargetArgs, resolve};
use crate::systems::c2_tools::tracer::{
    Probe, RunOptions, Toolchain, TraceRun, function_code, run_probes, stock_object, store_report,
    traced_function,
};
use crate::systems::c2_tools::{browse, fpfast, il, regs, sched, setup, slots, trace, why};

/// What to trace and how.
#[derive(Args, Clone)]
pub(crate) struct TargetCli {
    /// `0x14…` function address (unit, flags and symbol from the recipe) or a `.cpp` file.
    pub(crate) target: String,
    /// Source file to compile instead of the unit's own (for example a scratch prototype).
    pub(crate) source: Option<PathBuf>,
    /// Decorated-name substring selecting the traced function (default: the recipe symbol).
    #[arg(long = "func", value_name = "NAME")]
    pub(crate) function: Option<String>,
    /// Extra `cl.exe` flag, repeatable (`--cl /EHsc`).
    #[arg(long = "cl", value_name = "FLAG", allow_hyphen_values = true)]
    pub(crate) cl: Vec<String>,
    /// Trace again even when `cache.db` holds this exact trace.
    #[arg(long)]
    pub(crate) fresh: bool,
    /// Skip compiling with the stock toolchain to prove the trace changed nothing.
    #[arg(long)]
    pub(crate) no_verify: bool,
}

impl TargetCli {
    fn args(&self, ctx: &RunContext) -> TargetArgs {
        TargetArgs {
            target: self.target.clone(),
            source: self.source.clone(),
            function: self.function.clone(),
            cl: self.cl.clone(),
            worktree: ctx.explicit_worktree.clone(),
        }
    }

    fn options(&self) -> RunOptions {
        RunOptions {
            use_cache: !self.fresh,
            verify: !self.no_verify,
        }
    }
}

/// Self-test target for setup and doctor.
#[derive(Args, Clone, Default)]
pub(crate) struct SelfTestCli {
    /// Function address or `.cpp` file the self-test compiles (default: 0x14109f5d0).
    #[arg(long = "self-test", value_name = "TARGET")]
    pub(crate) target: Option<String>,
}

/// `rebyte c2` subcommands.
#[derive(Subcommand)]
pub(crate) enum C2Action {
    /// Stage the traced toolchain, fetch and index `c2.pdb`, build the proxy, run the self-test.
    Setup(SelfTestCli),
    /// Check the traced toolchain without changing it; `--quick` skips the self-test.
    Doctor {
        #[command(flatten)]
        self_test: SelfTestCli,
        /// Skip the three-compile self-test.
        #[arg(long)]
        quick: bool,
    },
    /// Search `c2.dll`'s public symbols by regex over decorated names.
    Symbols {
        /// Regular expression.
        pattern: String,
        /// Most matches to print.
        #[arg(short = 'n', long, default_value_t = 80)]
        limit: usize,
    },
    /// Disassemble `c2.dll` at a symbol or RVA.
    Dis {
        /// Symbol name, decorated name or hex RVA.
        site: String,
        /// Byte offset into the site, hex (`0x160`).
        #[arg(long, value_parser = parse_hex_u32, default_value = "0")]
        off: u32,
        /// Instructions to print.
        #[arg(short = 'n', long, default_value_t = 60)]
        count: usize,
    },
    /// Scheduler dependence DAG and issue order, per scheduled block.
    Sched {
        #[command(flatten)]
        target: TargetCli,
        /// Print only this graph (block), as rows without a header.
        #[arg(long)]
        graph: Option<usize>,
        /// Print the report model as JSON.
        #[arg(long)]
        json: bool,
    },
    /// `NColor` register-allocation candidates, regions, spills and reloads.
    Regs {
        #[command(flatten)]
        target: TargetCli,
        /// List every candidate.
        #[arg(long)]
        all: bool,
        /// List the candidate lines matching this regex (case-insensitive).
        #[arg(long)]
        grep: Option<String>,
        /// Print the report model as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Lifetime subsumption: which lifetimes merged, and the check that kept others apart.
    Subsume {
        #[command(flatten)]
        target: TargetCli,
        /// List the pairs matching this regex (case-insensitive).
        #[arg(long)]
        grep: Option<String>,
        /// Print the report model as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Duplicate-spill renaming: the 32-bit candidate mask, dropped tail and renames.
    Dds {
        #[command(flatten)]
        target: TargetCli,
        /// Print the report model as JSON.
        #[arg(long)]
        json: bool,
    },
    /// `StackPack` frame layout: frame formula, packed colors with offsets, visit order.
    Slots {
        #[command(flatten)]
        target: TargetCli,
        /// Show colors and elements matching this regex (case-insensitive).
        #[arg(long)]
        grep: Option<String>,
        /// Also list the reservations made before the packer.
        #[arg(long)]
        all_allotemp: bool,
        /// Print the report model as JSON.
        #[arg(long)]
        json: bool,
    },
    /// `/fp:fast` compare-negation folds (`SimplifyFloatCmp`).
    Fpfast {
        #[command(flatten)]
        target: TargetCli,
        /// Also trace the eight-case reproducer and list what each case compiled to.
        #[arg(long)]
        repro: bool,
        /// Print the report model as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Final IL tuples (compiler opcode names) beside the instructions they became.
    Il {
        #[command(flatten)]
        target: TargetCli,
        /// Print the report model as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Why a function compiles differently from the game: each difference with its cause.
    Why {
        #[command(flatten)]
        target: TargetCli,
        /// Print the findings as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Trace with hooks given as `NAME[+0xOFF][=spec,…][/xspec,…]`.
    Trace {
        #[command(flatten)]
        target: TargetCli,
        /// Hook, repeatable.
        #[arg(short = 'H', long = "hook", value_name = "SPEC", required = true)]
        hooks: Vec<String>,
        /// Print the raw proxy log instead of the decoded listing.
        #[arg(long)]
        raw: bool,
    },
}

fn parse_hex_u32(text: &str) -> Result<u32, String> {
    let digits = text.strip_prefix("0x").unwrap_or(text);
    u32::from_str_radix(digits, 16).map_err(|error| format!("`{text}`: {error}"))
}

fn self_test_args(cli: &SelfTestCli, ctx: &RunContext) -> TargetArgs {
    TargetArgs {
        target: cli.target.clone().unwrap_or_default(),
        worktree: ctx.explicit_worktree.clone(),
        ..TargetArgs::default()
    }
}

fn traced(
    root: &std::path::Path,
    ctx: &RunContext,
    target: &TargetCli,
    probes: &[Probe],
) -> Result<TraceRun, Error> {
    let tc = Toolchain::open(root)?;
    let resolved = resolve(root, &target.args(ctx))?;
    let run = run_probes(&tc, &resolved, probes, target.options())?;
    let origin = if run.cached {
        "cached trace".to_string()
    } else {
        format!("traced in {:.1}s", run.seconds)
    };
    let checked = run.identity.map_or_else(String::new, |identity| {
        format!(
            ", object identical to stock ({} sections)",
            identity.sections_checked
        )
    });
    rebyte_core::job_context::emit_stderr(format!("# {}: {origin}{checked}", resolved.label));
    Ok(run)
}

fn emit_report(
    root: &std::path::Path,
    run: &TraceRun,
    kind: &str,
    text: &str,
    model: &impl serde::Serialize,
    json: bool,
) -> Result<i32, Error> {
    store_report(root, run, kind, text, model)?;
    if json {
        emit_stdout(serde_json::to_string_pretty(model)?);
    } else {
        emit_stdout(text.trim_end_matches('\n'));
    }
    Ok(0)
}

fn print_checks(checks: &[setup::Check]) -> i32 {
    for check in checks {
        emit_stdout(check.line());
    }
    i32::from(checks.iter().any(|check| !check.ok))
}

pub(super) fn run(action: C2Action, ctx: &RunContext) -> Result<i32, Error> {
    let root = paths::root()?;
    match action {
        C2Action::Setup(cli) => Ok(print_checks(&setup::setup(
            &root,
            &self_test_args(&cli, ctx),
        )?)),
        C2Action::Doctor { self_test, quick } => Ok(print_checks(&setup::doctor(
            &root,
            &self_test_args(&self_test, ctx),
            quick,
        ))),
        C2Action::Symbols { pattern, limit } => {
            let tc = Toolchain::open(&root)?;
            emit_stdout(browse::search(&tc.image, &pattern, limit)?.trim_end());
            Ok(0)
        }
        C2Action::Dis { site, off, count } => {
            let tc = Toolchain::open(&root)?;
            emit_stdout(browse::disassemble(&tc.image, &site, off, count)?.trim_end());
            Ok(0)
        }
        C2Action::Sched {
            target,
            graph,
            json,
        } => {
            let run = traced(&root, ctx, &target, &[sched::probe()?])?;
            let graphs = sched::parse(&run.probe_events("sched"));
            let code = traced_function(&run.obj, &run.target)
                .map(|(_, code)| sched::instructions(&code))
                .transpose()?
                .unwrap_or_default();
            let text = sched::render(&graphs, &code, graph)?;
            emit_report(&root, &run, "sched", &text, &graphs, json)
        }
        C2Action::Regs {
            target,
            all,
            grep,
            json,
        } => {
            let run = traced(&root, ctx, &target, &[regs::probe()?])?;
            let model = regs::parse(&run.probe_events("regs"));
            let function = run.target.functions.join(",");
            let text = regs::render(&model, &function, all, grep.as_deref())?;
            emit_report(&root, &run, "regs", &text, &model, json)
        }
        C2Action::Subsume { target, grep, json } => {
            let run = traced(&root, ctx, &target, &[regs::subsume::probe()?])?;
            let model = regs::subsume::parse(&run.probe_events("subsume"));
            let function = run.target.functions.join(",");
            let text = regs::subsume::render(&model, &function, grep.as_deref())?;
            emit_report(&root, &run, "subsume", &text, &model, json)
        }
        C2Action::Slots {
            target,
            grep,
            all_allotemp,
            json,
        } => {
            let run = traced(&root, ctx, &target, &[slots::probe()?])?;
            let model = slots::parse(&run.probe_events("slots"));
            let frame = traced_function(&run.obj, &run.target)
                .and_then(|(_, code)| slots::frame_pointer_offset(&code));
            let function = run.target.functions.join(",");
            let text = slots::render(
                &model,
                &function,
                frame,
                slots::RenderOptions {
                    grep: grep.as_deref(),
                    all_reservations: all_allotemp,
                },
            )?;
            emit_report(&root, &run, "slots", &text, &model, json)
        }
        C2Action::Fpfast {
            target,
            repro,
            json,
        } => {
            let run = traced(&root, ctx, &target, &[fpfast::probe()?])?;
            let model = fpfast::parse(&run.probe_events("fpfast"));
            let mut text = fpfast::render(&model, &run.target.functions.join(","));
            if repro {
                let tc = Toolchain::open(&root)?;
                let repro_run = run_probes(
                    &tc,
                    &fpfast::repro_target(&root)?,
                    &[fpfast::probe()?],
                    target.options(),
                )?;
                let repro_model = fpfast::parse(&repro_run.probe_events("fpfast"));
                text.push_str(&fpfast::render(&repro_model, &repro_run.target.label));
                text.push_str(&fpfast::emitted_code(&repro_run.obj)?);
            }
            emit_report(&root, &run, "fpfast", &text, &model, json)
        }
        C2Action::Il { target, json } => {
            let tc = Toolchain::open(&root)?;
            let resolved = resolve(&root, &target.args(ctx))?;
            let mut listed = resolved.clone();
            listed.input.flags.push_str(" /FA");
            let run = run_probes(
                &tc,
                &listed,
                &[il::probe()?],
                RunOptions {
                    use_cache: !target.fresh,
                    verify: false,
                },
            )?;
            if !target.no_verify {
                let stock = stock_object(&tc, &resolved, !target.fresh)?;
                let identity = compare_objects(&stock, &run.obj).map_err(|difference| {
                    Error::Service(format!(
                        "the /FA traced object differs from the stock object ({difference})"
                    ))
                })?;
                rebyte_core::job_context::emit_stderr(format!(
                    "# {}: traced with /FA, object identical to stock without /FA ({} sections)",
                    resolved.label, identity.sections_checked
                ));
            }
            let functions = il::parse(&run.probe_events("il"));
            let mut text = String::new();
            for function in &functions {
                let code = function_code(&run.obj, &function.function)
                    .map(|code| sched::instructions(&code))
                    .transpose()?
                    .unwrap_or_default();
                text.push_str(&il::render_function(function, &code));
            }
            emit_report(&root, &run, "il", &text, &functions, json)
        }
        C2Action::Why { target, json } => {
            let run = traced(&root, ctx, &target, &why::probes()?)?;
            let orig =
                crate::engines::binary::orig_image::OrigImage::load_cached(&paths::executable()?)?;
            let evidence = why::evidence(&run, &orig)?;
            let findings = why::diagnose(&evidence);
            let text = why::render(&findings, &run.target.label);
            emit_report(&root, &run, "why", &text, &findings, json)
        }
        C2Action::Dds { target, json } => {
            let run = traced(&root, ctx, &target, &[regs::dds::probe()?])?;
            let model = regs::dds::parse(&run.probe_events("dds"));
            let text = regs::dds::render(&model);
            emit_report(&root, &run, "dds", &text, &model, json)
        }
        C2Action::Trace { target, hooks, raw } => {
            let tc = Toolchain::open(&root)?;
            let resolved = resolve(&root, &target.args(ctx))?;
            let probe = Probe {
                kind: "trace",
                hooks: trace::parse_hooks(&hooks).map_err(Error::Service)?,
            };
            let run = run_probes(&tc, &resolved, &[probe], target.options())?;
            if raw {
                emit_stdout(run.log_text.trim_end());
            } else {
                emit_stdout(trace::listing(&run.log.events, &run.log.notes, &run.hooks).trim_end());
            }
            Ok(0)
        }
    }
}
