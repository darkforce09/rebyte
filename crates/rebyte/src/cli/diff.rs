//! `rebyte diff <fn|audit|kuna> <addr>`: read-only diff of one rebuilt function against the game.

use std::path::PathBuf;

use clap::{Args, Subcommand};
use serde::Serialize;

use super::value_parsers::parse_address;
use crate::Error;
use crate::systems::function_diff::{
    self, DiffSource, RegionSpec, WindowRequest, parse_ranges, parse_region_count,
};

/// Which function, which compiled side, and how to split it into regions.
#[derive(Args)]
pub(crate) struct DiffTargetArgs {
    /// Function address in hex (e.g. `0x1406aa1a0`).
    #[arg(value_parser = parse_address)]
    pub(crate) address: u64,
    /// Compile this `.cpp` instead of the unit's source (includes from its own checkout).
    #[arg(long, value_name = "PATH", conflicts_with = "obj")]
    pub(crate) source: Option<PathBuf>,
    /// Analyse this already compiled `.obj`; nothing is compiled.
    #[arg(long, value_name = "PATH")]
    pub(crate) obj: Option<PathBuf>,
    /// Region count, or `calls` for one region per call (default: about one per 1,700 B).
    #[arg(long, value_name = "N|calls", value_parser = parse_region_count, conflicts_with = "ranges")]
    pub(crate) regions: Option<RegionSpec>,
    /// Game-side offset ranges (`0x0-0x9c,0x9c-0x4b9`); each range's first aligned call starts a region.
    #[arg(long, value_name = "RANGES", value_parser = parse_ranges)]
    pub(crate) ranges: Option<RegionSpec>,
    /// Print the report as JSON.
    #[arg(long)]
    pub(crate) json: bool,
}

#[derive(Subcommand)]
pub(crate) enum DiffAction {
    /// Size, exact and fuzzy match, calls, prologue, region table, side-by-side window.
    Fn {
        #[command(flatten)]
        target: DiffTargetArgs,
        /// Show the classified instruction diff of this region.
        #[arg(long, value_name = "K")]
        region: Option<usize>,
        /// Center the window on this game-side function offset (default: first mismatch).
        #[arg(long, value_name = "0x…", value_parser = parse_address)]
        offset: Option<u64>,
        /// Instructions shown after the window's center.
        #[arg(long, default_value_t = 12)]
        context: usize,
    },
    /// Call alignment, stack frame and slots, opcode and read-only constant histograms.
    Audit {
        #[command(flatten)]
        target: DiffTargetArgs,
    },
    /// Kuna pseudo-C of both sides, diffed per call-anchored segment.
    Kuna {
        #[command(flatten)]
        target: DiffTargetArgs,
        /// Print the diff of the segment holding this region.
        #[arg(long, value_name = "K")]
        region: Option<usize>,
    },
}

fn emit<T: Serialize>(
    json: bool,
    report: &T,
    text: impl FnOnce(&T) -> String,
) -> Result<(), Error> {
    let out = if json {
        serde_json::to_string_pretty(report)
            .map_err(|err| Error::Service(format!("serialize report: {err}")))?
    } else {
        text(report)
    };
    rebyte_core::job_context::emit_stdout(out.trim_end().to_string());
    Ok(())
}

fn load(
    args: &DiffTargetArgs,
    worktree: Option<String>,
) -> Result<(function_diff::Target, function_diff::Analysis), Error> {
    let target = function_diff::load_target(&DiffSource {
        address: args.address,
        source: args.source.clone(),
        obj: args.obj.clone(),
        worktree,
    })?;
    let spec = args
        .regions
        .clone()
        .or_else(|| args.ranges.clone())
        .unwrap_or(RegionSpec::Auto);
    let analysis = function_diff::analyze(&target, &spec);
    Ok((target, analysis))
}

pub(super) fn run(action: DiffAction, worktree: Option<String>) -> Result<i32, Error> {
    match action {
        DiffAction::Fn {
            target,
            region,
            offset,
            context,
        } => {
            let (loaded, analysis) = load(&target, worktree)?;
            let report = function_diff::fn_report(
                &loaded,
                &analysis,
                WindowRequest {
                    region,
                    offset: offset.map(|o| o as u32),
                    context,
                },
            );
            emit(target.json, &report, function_diff::fn_text)?;
        }
        DiffAction::Audit { target } => {
            let (loaded, analysis) = load(&target, worktree)?;
            let report = function_diff::audit_report(&loaded, &analysis);
            emit(target.json, &report, function_diff::audit_text)?;
        }
        DiffAction::Kuna { target, region } => {
            let (loaded, analysis) = load(&target, worktree)?;
            let report = function_diff::kuna_report(
                loaded.address,
                loaded.class_name.as_deref(),
                &loaded.obj_bytes,
                &analysis,
                region,
            )?;
            emit(target.json, &report, function_diff::kuna_text)?;
        }
    }
    Ok(0)
}
