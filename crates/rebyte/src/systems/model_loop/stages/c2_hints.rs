//! Retry-prompt compiler-decision hints from a traced compile of the attempt (`rebyte c2 why`).

use std::path::Path;

use rebyte_core::config::ContextSpec;

use super::context_providers::{BuiltinProvider, ContextProvider};
use crate::systems::c2_tools::why;
use crate::systems::verify::unit_check as judge;

/// Instruction match a `differs` attempt needs before a compiler-decision hint is worth its cost.
const C2_HINT_MIN_MATCH_PCT: f32 = 85.0;

/// Appends traced compiler decisions (`rebyte c2 why`) to retry feedback when `context.c2_hints`
/// is on and the attempt is a near miss: `differs` with no call or target differences and at
/// least [`C2_HINT_MIN_MATCH_PCT`] instruction match. `source` and `include` are the attempt's
/// trial source and include folder. Any tracing failure leaves the feedback unchanged.
pub(crate) fn maybe_append_c2_hints(
    feedback: &mut String,
    outcome: &str,
    result: &judge::FunctionCheck,
    address: u64,
    source: &Path,
    include: &Path,
    context: &ContextSpec,
) {
    if !BuiltinProvider::C2Hints.enabled(context) || outcome != "differs" {
        return;
    }
    let Some(metrics) = result.diff_metrics else {
        return;
    };
    if !why::is_near_miss(&metrics, C2_HINT_MIN_MATCH_PCT) {
        return;
    }
    let Ok(root) = rebyte_core::workspace::root() else {
        return;
    };
    let traced = why::candidate_target(&root, address, source, &[include.to_path_buf()])
        .and_then(|target| why::findings_for(&root, &target));
    if let Ok((_, findings)) = traced {
        feedback.push_str("\n\n");
        feedback.push_str(&why::hint_text(&findings, address, why::MAX_HINT_CHARS));
    }
}
