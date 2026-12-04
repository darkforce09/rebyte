//! `rebyte c2`: compiler back-end reports built on the `c2trace` engine (setup and doctor, symbol
//! browsing, ad-hoc traces, and the scheduler, register-allocator, frame-packer, float-fold,
//! IL and diff-diagnosis reports).

pub mod browse;
pub mod fpfast;
pub mod il;
pub mod regs;
pub mod sched;
pub mod setup;
pub mod slots;
pub mod target;
pub mod trace;
pub mod tracer;
pub mod why;

use crate::Error;
use tracer::Probe;

/// The probes of every report, for combined runs and the self-test.
pub fn report_probes() -> Result<Vec<Probe>, Error> {
    Ok(vec![
        sched::probe()?,
        regs::probe()?,
        regs::dds::probe()?,
        regs::subsume::probe()?,
        slots::probe()?,
        fpfast::probe()?,
        il::probe()?,
    ])
}
