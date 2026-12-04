//! `rebyte c2 why`: why a near-miss function compiles differently from the game.
//!
//! Reads static facts from the game function and from our traced object the same way (frame,
//! calls, constant loads by value, register use, sign-mask negations), runs the allocator,
//! duplicate-spill, subsumption, frame-packer and float-fold probes in one traced compile, and ties
//! each difference to the compiler decision that explains it. Lines are tagged CONFIRMED (seen in
//! the trace of our build) or INFERRED (deduced for the game build, which cannot be traced).

pub mod compare;
mod diagnose;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::fmt::Write as _;

use iced_x86::Instruction;
use serde::Serialize;

pub use diagnose::{Basis, Finding, diagnose, render};

use crate::Error;
use crate::engines::binary::disasm;
use crate::engines::binary::object_file::{ObjectFile, address_of_name};
use crate::engines::binary::orig_image::OrigImage;
use crate::systems::c2_tools::fpfast::{self, FloatFolds};
use crate::systems::c2_tools::regs::{self, Allocation, dds, subsume};
use crate::systems::c2_tools::slots::{self, Packing};
use crate::systems::c2_tools::target::TraceTarget;
use crate::systems::c2_tools::tracer::{Probe, TraceRun};
use compare::{CodeFacts, Resolver, constant_key, facts};

/// The probes `why` runs together.
pub fn probes() -> Result<Vec<Probe>, Error> {
    Ok(vec![
        regs::probe()?,
        dds::probe()?,
        subsume::probe()?,
        slots::probe()?,
        fpfast::probe()?,
    ])
}

/// Everything the diagnosis reads.
#[derive(Debug, Clone, Serialize)]
pub struct Evidence {
    /// Game function facts.
    pub game: CodeFacts,
    /// Our function facts.
    pub ours: CodeFacts,
    /// Weighted instruction match (`0..=100`).
    pub match_pct: f32,
    /// Register-only instruction differences.
    pub register_only: usize,
    /// Allocator trace.
    pub allocation: Allocation,
    /// Duplicate-spill trace.
    pub duplicate_spills: dds::DuplicateSpills,
    /// Subsumption pairs.
    pub subsumption: Vec<subsume::Pair>,
    /// Frame-packer trace.
    pub packing: Packing,
    /// Float-fold trace.
    pub folds: FloatFolds,
}

struct GameResolver<'a> {
    orig: &'a OrigImage,
    address: u64,
}

impl Resolver for GameResolver<'_> {
    fn constant(&self, instruction: &Instruction, _offset: usize) -> Option<String> {
        let target = self
            .address
            .wrapping_add(instruction.ip_rel_memory_address());
        let section = self.orig.section_of(target)?;
        if section.executable || section.writable {
            return None;
        }
        let size = instruction.memory_size().size();
        if !matches!(size, 4 | 8 | 16) {
            return None;
        }
        Some(constant_key(&self.orig.read(target, size)))
    }

    fn call_target(&self, instruction: &Instruction, _offset: usize) -> String {
        format!(
            "{:x}",
            self.address.wrapping_add(instruction.near_branch_target())
        )
    }
}

struct ObjectResolver {
    relocations: HashMap<usize, String>,
}

impl ObjectResolver {
    fn symbol_in(&self, instruction: &Instruction, offset: usize) -> Option<&String> {
        (offset..offset + instruction.len()).find_map(|at| self.relocations.get(&at))
    }
}

impl Resolver for ObjectResolver {
    fn constant(&self, instruction: &Instruction, offset: usize) -> Option<String> {
        let name = self.symbol_in(instruction, offset)?;
        name.strip_prefix("__real@")
            .or_else(|| name.strip_prefix("__xmm@"))
            .map(str::to_ascii_lowercase)
    }

    fn call_target(&self, instruction: &Instruction, offset: usize) -> String {
        self.symbol_in(instruction, offset).map_or_else(
            || "?".to_string(),
            |name| address_of_name(name).map_or_else(|| name.clone(), |a| format!("{a:x}")),
        )
    }
}

/// Our traced function's code and the symbol each relocation in it names (function-relative).
fn our_function(run: &TraceRun) -> Result<(Vec<u8>, HashMap<usize, String>), Error> {
    let coff = ObjectFile::from_bytes(&run.obj)?;
    let target = &run.target;
    let (symbol, section) = target
        .address
        .and_then(|a| coff.function(a, target.symbol.as_deref().unwrap_or("")))
        .or_else(|| {
            coff.all_functions().into_iter().find(|(s, _)| {
                coff.symbols[*s].as_ref().is_some_and(|sym| {
                    target
                        .functions
                        .iter()
                        .all(|f| sym.name.contains(f.as_str()))
                })
            })
        })
        .ok_or_else(|| Error::Service("the traced function is not in the object".into()))?;
    let start = coff.symbols[symbol].as_ref().map_or(0, |s| s.value) as usize;
    let code = coff.code_of_any(symbol, section);
    let relocations = coff.sections[section]
        .relocs
        .iter()
        .filter_map(|r| {
            let at = (r.offset as usize).checked_sub(start)?;
            let name = coff.symbols.get(r.symbol as usize)?.as_ref()?.name.clone();
            Some((at, name))
        })
        .collect();
    Ok((code, relocations))
}

/// Gathers the evidence for `run` (a trace carrying [`probes`]) against the game image.
pub fn evidence(run: &TraceRun, orig: &OrigImage) -> Result<Evidence, Error> {
    let target: &TraceTarget = &run.target;
    let address = target
        .address
        .ok_or_else(|| Error::Service("`why` needs a 0x14… function address".into()))?;
    let (code, relocations) = our_function(run)?;
    let size = target.game_bytes.map_or_else(|| code.len(), |b| b as usize);
    let size = disasm::code_size(orig, address, size);
    let game_code = orig.read(address, size);
    let metrics = disasm::classified_diff_with_metrics(&game_code, &code)?.metrics;
    Ok(Evidence {
        game: facts(&game_code, &GameResolver { orig, address }),
        ours: facts(&code, &ObjectResolver { relocations }),
        match_pct: metrics.match_pct,
        register_only: metrics.reg_only,
        allocation: regs::parse(&run.probe_events("regs")),
        duplicate_spills: dds::parse(&run.probe_events("dds")),
        subsumption: subsume::parse(&run.probe_events("subsume")),
        packing: slots::parse(&run.probe_events("slots")),
        folds: fpfast::parse(&run.probe_events("fpfast")),
    })
}

/// Most characters of a compiler-decision hint placed in a retry prompt or agent reply.
pub const MAX_HINT_CHARS: usize = 2400;

/// Trace target for a candidate compiled outside the unit file (an agent or retry trial):
/// the recipe's unit, flags and symbol for `address`, compiled from `source` with
/// `extra_includes` searched first.
pub fn candidate_target(
    root: &std::path::Path,
    address: u64,
    source: &std::path::Path,
    extra_includes: &[std::path::PathBuf],
) -> Result<TraceTarget, Error> {
    let mut target = crate::systems::c2_tools::target::resolve(
        root,
        &crate::systems::c2_tools::target::TargetArgs {
            target: format!("{address:#x}"),
            source: Some(source.to_path_buf()),
            ..Default::default()
        },
    )?;
    let mut includes = extra_includes.to_vec();
    includes.append(&mut target.input.includes);
    target.input.includes = includes;
    Ok(target)
}

/// Traces `target` with [`probes`] (cached when possible) and returns its findings.
pub fn findings_for(
    root: &std::path::Path,
    target: &TraceTarget,
) -> Result<(TraceRun, Vec<Finding>), Error> {
    let tc = crate::systems::c2_tools::tracer::Toolchain::open(root)?;
    let run = crate::systems::c2_tools::tracer::run_probes(
        &tc,
        target,
        &probes()?,
        crate::systems::c2_tools::tracer::RunOptions::default(),
    )?;
    let orig = OrigImage::load_cached(&rebyte_core::workspace::executable_for(root)?)?;
    let findings = diagnose(&evidence(&run, &orig)?);
    Ok((run, findings))
}

/// Compact hint text for a model: traced (CONFIRMED) and deduced (INFERRED) findings with the
/// facts they explain, cut to `budget` characters.
pub fn hint_text(findings: &[Finding], address: u64, budget: usize) -> String {
    let mut out = String::from(
        "Compiler back-end trace of this attempt (MSVC 14.43 c2.dll; CONFIRMED = observed while compiling it, INFERRED = deduced for the game build):\n",
    );
    let mut omitted = 0;
    for finding in findings {
        let tag = match finding.basis {
            Basis::Fact => "fact",
            Basis::Confirmed => "CONFIRMED",
            Basis::Inferred => "INFERRED",
        };
        let line = format!("- [{tag}] {}: {}\n", finding.area, finding.text);
        if out.len() + line.len() > budget {
            omitted += 1;
            continue;
        }
        out.push_str(&line);
    }
    if omitted > 0 {
        let _ = writeln!(
            out,
            "({omitted} more findings: `rebyte c2 why {address:#x}`)"
        );
    }
    out
}

/// Whether a check result is a near miss worth a compiler-decision hint: no call or symbol
/// target differences, and at least `min_match_pct` of instructions matching.
pub fn is_near_miss(metrics: &disasm::DiffMetrics, min_match_pct: f32) -> bool {
    metrics.target == 0 && metrics.match_pct >= min_match_pct && metrics.match_pct < 100.0
}
