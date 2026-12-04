//! The zero-perturbation self-test: one real unit compiled three ways (stock toolchain, staged
//! proxy with no hooks, staged proxy with every report's hooks plus a smoke probe) must give
//! identical objects, and the hooked compile must log events.

use rebyte_core::workspace as paths;

use crate::Error;
use crate::engines::c2trace::layout;
use crate::engines::c2trace::run::{ObjectIdentity, compare_objects, compile};
use crate::systems::c2_tools::target::{TargetArgs, resolve};
use crate::systems::c2_tools::tracer::{Probe, RunOptions, Toolchain, run_probes, stock_object};

/// Function the self-test traces when no target is given: the LightReflector constructor, a
/// small unit on the main branch that exercises the scheduler, allocator and frame packer.
pub const DEFAULT_SELF_TEST_TARGET: &str = "0x14109f5d0";

/// Result of a passing self-test.
#[derive(Debug, Clone)]
pub struct SelfTestReport {
    /// What was compiled.
    pub target: String,
    /// Identity of the pass-through compile.
    pub passthrough: ObjectIdentity,
    /// Identity of the hooked compile.
    pub hooked: ObjectIdentity,
    /// Hooks installed in the hooked compile.
    pub hooks: usize,
    /// Events logged by the hooked compile.
    pub events: usize,
}

impl SelfTestReport {
    /// One-line summary.
    pub fn summary(&self) -> String {
        format!(
            "{}: stock = pass-through = hooked ({} sections, {} code bytes); {} hooks logged {} events",
            self.target,
            self.hooked.sections_checked,
            self.hooked.code_bytes,
            self.hooks,
            self.events
        )
    }
}

/// Hooks that exercise every relocation kind and value source the proxy supports: a function
/// entry with an exit (shadow stack, saved arguments), TLS reads, a table lookup, a linked-list
/// walk and a deliberately bad pointer (must log `?`, not crash).
pub fn smoke_probe() -> Result<Probe, Error> {
    Probe::new(
        "smoke",
        &[
            (
                layout::ncolor::NCOLOR,
                0,
                "rcx,tfb20>0>0>0x18$,g0>0x7fff0000/xa0,rax",
            ),
            (
                layout::scheduler::COMPUTE_STATIC_PRIORITY,
                0,
                "rcx>0,rcx>0*8:0:q0:q0x58",
            ),
            (
                layout::ncolor::INSERT_CAND_STORE,
                0,
                "rdx>8>24$,r8>4:4~831d40$,rcx>4:8~8d34b0$",
            ),
        ],
    )
}

/// Every report probe plus the smoke probe.
pub fn all_probes() -> Result<Vec<Probe>, Error> {
    let mut probes = crate::systems::c2_tools::report_probes()?;
    probes.push(smoke_probe()?);
    Ok(probes)
}

/// Runs the self-test on `target` (default: [`DEFAULT_SELF_TEST_TARGET`]).
pub fn self_test(tc: &Toolchain, target: &TargetArgs) -> Result<SelfTestReport, Error> {
    let mut args = target.clone();
    if args.target.is_empty() {
        args.target = DEFAULT_SELF_TEST_TARGET.to_string();
    }
    let resolved = resolve(&tc.root, &args)?;
    let stock = stock_object(tc, &resolved, false)?;
    let work = paths::tmp_for(&tc.root).join("c2trace").join("self-test");
    let passthrough = compile(&tc.staging.bin, &resolved.input, &work, "passthrough", None)?;
    let _ = std::fs::remove_dir_all(&work);
    let passthrough = compare_objects(&stock, &passthrough.obj)
        .map_err(|difference| Error::Service(format!("pass-through proxy: {difference}")))?;
    let probes = all_probes()?;
    let run = run_probes(
        tc,
        &resolved,
        &probes,
        RunOptions {
            use_cache: false,
            verify: false,
        },
    )?;
    let hooked = compare_objects(&stock, &run.obj)
        .map_err(|difference| Error::Service(format!("hooked proxy: {difference}")))?;
    if run.log.events.is_empty() {
        return Err(Error::Service(format!(
            "the hooked compile logged no events for {}",
            resolved.functions.join(",")
        )));
    }
    let bad_pointer_logged = run
        .probe_events("smoke")
        .iter()
        .filter(|event| event.hook == 0)
        .any(|event| {
            event.kind == crate::engines::c2trace::log::EventKind::Entry
                && event.value(2) == &crate::engines::c2trace::log::Value::Missing
        });
    if !bad_pointer_logged {
        return Err(Error::Service(
            "the smoke probe's bad-pointer read did not log `?`".into(),
        ));
    }
    Ok(SelfTestReport {
        target: resolved.label,
        passthrough,
        hooked,
        hooks: run.hooks.len(),
        events: run.log.events.len(),
    })
}
