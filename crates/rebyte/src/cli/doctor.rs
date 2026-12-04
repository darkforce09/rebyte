//! CLI dispatch for `rebyte doctor` (workstation health checks and `--fix-stale` reconciliation).

use crate::systems::doctor::{self, DoctorArgs};

pub(super) fn run(args: DoctorArgs) -> Result<i32, crate::Error> {
    doctor::run(&args)
}
