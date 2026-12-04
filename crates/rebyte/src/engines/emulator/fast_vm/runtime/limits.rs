//! The limits of a run that a caller of the fast VM may change.

use super::run::FastVm;

impl FastVm {
    pub(in crate::engines::emulator) fn set_block_limit(&mut self, limit: u64) {
        self.block_limit = limit;
    }

    /// Sets how many executed instructions the traced runs from now on record.
    pub(in crate::engines::emulator) fn set_trace_step_limit(&mut self, limit: usize) {
        self.trace_step_limit = limit;
    }
}
