//! Persists an accepted serial candidate (with Law 2 placeholder guard and header coordination).

use std::collections::HashMap;

use super::super::on_accepted::commit_model_loop_accept;
use super::super::state::{LoopEvent, global_header_coordinator, publish_event};
use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::orig_image::OrigImage;
use crate::engines::llm::work_files::AcceptedCommit;
use crate::systems::verify::unit_check as judge;
use rebyte_core::units as recipe;

/// Commits an accepted serial candidate (`identical`, `equivalent`, or `not-covered`), updating
/// sibling identities and emitting `HeaderUpdated` / `FunctionAccepted` loop events.
#[allow(clippy::too_many_arguments)]
pub(super) fn commit_serial_accepted(
    unit: &mut recipe::UnitFile,
    address: u64,
    size: u64,
    relative: &str,
    outcome: &str,
    result: &judge::FunctionCheck,
    source_text: &str,
    active_header_buf: Option<&str>,
    code: &str,
    compiled_coff: Option<&ObjectFile>,
    trial_settled_ids: HashMap<u64, String>,
    baseline_identities: &mut HashMap<u64, String>,
    image: &OrigImage,
) -> Result<(), crate::Error> {
    let ctx = rebyte_core::CoreContext::discover()?;
    let _header_guard = active_header_buf
        .is_some()
        .then(|| global_header_coordinator().mutex_for(&unit.area, &unit.stem));
    let _header_lock = _header_guard
        .as_ref()
        .map(|m| m.lock().unwrap_or_else(|e| e.into_inner()));
    let new_state = match judge::state_for(outcome, result.timed_out()) {
        Some(state) => recipe::FunctionState::parse(state)?,
        None => unit
            .row(address)
            .map(|r| r.state)
            .unwrap_or(recipe::FunctionState::Open),
    };
    let own_identity = compiled_coff
        .and_then(|coff| judge::function_identities(coff, unit, &[address]).ok())
        .and_then(|mut ids| ids.remove(&address));
    let fully_accepted = matches!(outcome, "identical" | "equivalent") && !result.timed_out();
    let header_changed = active_header_buf.is_some();
    commit_model_loop_accept(
        unit,
        AcceptedCommit {
            ctx: &ctx,
            address,
            size,
            new_state,
            relative_source: relative,
            source_text,
            header_text: active_header_buf,
            code,
            trial_settled_ids,
            own_identity,
            record_embedding: fully_accepted,
        },
        baseline_identities,
        fully_accepted.then_some(image),
    )?;
    if header_changed {
        publish_event(LoopEvent::HeaderUpdated {
            area: unit.area.clone(),
            stem: unit.stem.clone(),
            path: unit.header_path(ctx.root()),
            changed_by: address,
        });
    }
    publish_event(LoopEvent::FunctionAccepted {
        area: unit.area.clone(),
        stem: unit.stem.clone(),
        address,
        outcome: outcome.to_string(),
        header_changed,
    });
    Ok(())
}
