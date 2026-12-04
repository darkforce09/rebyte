//! `rebyte objdiff <addr>`: exports Win64 COFF `.obj` pairs + `objdiff.json` for interactive diffing.

use std::path::PathBuf;

use clap::Args;

use super::value_parsers::parse_address;
use crate::Error;
use crate::systems::verify::objdiff::{ObjdiffOptions, export_objdiff};

/// Arguments for `rebyte objdiff`.
#[derive(Args)]
pub(crate) struct ObjdiffArgs {
    /// Target function address in hex (e.g. `0x1405ac8e0`).
    #[arg(value_parser = parse_address)]
    pub(crate) address: u64,
    /// Output directory for `target.obj`, optional `base.obj`, and `objdiff.json`
    /// (default: `.rebyte/tmp/objdiff/<addr>`).
    #[arg(long, value_name = "DIR")]
    pub(crate) out: Option<PathBuf>,
    /// Export only `target.obj` without compiling the unit's current `.cpp` into `base.obj`.
    #[arg(long)]
    pub(crate) no_compile: bool,
}

pub(super) fn run(args: ObjdiffArgs) -> Result<i32, Error> {
    let exported = export_objdiff(&ObjdiffOptions {
        address: args.address,
        out_dir: args.out,
        compile_base: !args.no_compile,
    })?;
    rebyte_core::job_context::emit_stdout(format!(
        "objdiff export ready for {:#x} ({}, {} B, symbol `{}`):",
        args.address, exported.unit_name, exported.orig_bytes, exported.symbol_name
    ));
    rebyte_core::job_context::emit_stdout(format!("  target: {}", exported.target_obj.display()));
    if let Some(base) = &exported.base_obj {
        let pct = exported
            .match_pct
            .map(|p| format!(" ({p:.1}% insn match)"))
            .unwrap_or_default();
        rebyte_core::job_context::emit_stdout(format!("  base:   {}{pct}", base.display()));
    } else {
        rebyte_core::job_context::emit_stdout("  base:   (none — unit not yet compiled)");
    }
    rebyte_core::job_context::emit_stdout(format!("  config: {}", exported.config_json.display()));
    Ok(0)
}
