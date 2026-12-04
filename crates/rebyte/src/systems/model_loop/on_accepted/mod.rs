//! Shared persistence helper for functions accepted by serial and parallel model-loop workers.

use std::collections::HashMap;

use crate::engines::binary::orig_image::OrigImage;
use crate::engines::llm::work_files::AcceptedCommit;
use crate::systems::pattern_generator;
use rebyte_core::units as recipe;

/// Persists an accepted model-loop candidate and, when `clone_image` is `Some`,
/// registers it in the live clone propagation index.
pub(super) fn commit_model_loop_accept(
    unit: &mut recipe::UnitFile,
    commit: AcceptedCommit<'_>,
    baseline_identities: &mut HashMap<u64, String>,
    clone_image: Option<&OrigImage>,
) -> Result<(), crate::Error> {
    pattern_generator::commit_accepted_with_clone(unit, commit, baseline_identities, clone_image)
}
