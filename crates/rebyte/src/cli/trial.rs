//! CLI dispatch for `rebyte trial` (read-only fixed-dataset A/B benchmark harness).

use crate::systems::trial::{self, TrialArgs};

pub(super) fn run(args: TrialArgs) -> Result<i32, crate::Error> {
    trial::run(&args)
}
