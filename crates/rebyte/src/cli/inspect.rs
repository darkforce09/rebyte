//! Thin CLI dispatch for `rebyte inspect <stats|unit|fn|verdict|calls|call|history|tuning|claims|waivers|worktrees|similar|insights>`.

use super::arguments::InspectAction;
use crate::Error;
use crate::systems::call_debug::{self, CallPart, Dim, TuningQuery};

pub(super) fn run(action: InspectAction) -> Result<i32, Error> {
    match action {
        InspectAction::Stats { json } => call_debug::inspect_stats(json),
        InspectAction::Unit { name, json } => call_debug::inspect_unit(&name, json),
        InspectAction::Fn { address, json } => call_debug::inspect_fn(address, json),
        InspectAction::Verdict { address, json } => call_debug::inspect_verdict(address, json),
        InspectAction::Calls {
            limit,
            address,
            provider,
            model,
            effort,
            outcome,
            job,
            ladder,
            json,
        } => call_debug::list_calls(
            &rebyte_storage::CallFilter {
                provider,
                model,
                effort,
                outcome,
                job_id: job,
                ladder,
                address,
                limit: Some(limit),
                ..rebyte_storage::CallFilter::default()
            },
            json,
        ),
        InspectAction::Call {
            id,
            prompt,
            reply,
            feedback,
            request,
            json,
        } => {
            let part = [
                (prompt, CallPart::Prompt),
                (reply, CallPart::Reply),
                (feedback, CallPart::Feedback),
                (request, CallPart::Request),
            ]
            .into_iter()
            .find_map(|(on, part)| on.then_some(part));
            call_debug::show_call(id, part, json)
        }
        InspectAction::History { address, json } => call_debug::history(address, json),
        InspectAction::Tuning {
            by,
            job,
            since,
            checker,
            json,
        } => {
            let dims = Dim::parse_list(&by).map_err(Error::Service)?;
            let query = TuningQuery {
                job_id: job,
                since,
                checker,
            };
            call_debug::tuning(&dims, &query, json)
        }
        InspectAction::Claims { json } => call_debug::inspect_claims(json),
        InspectAction::Waivers { json } => call_debug::inspect_waivers(json),
        InspectAction::Worktrees { json } => call_debug::inspect_worktrees(json),
        InspectAction::Similar {
            address,
            compare_ranking,
            json,
        } => call_debug::inspect_similar(address, compare_ranking, json),
        InspectAction::Insights { mine, limit, json } => {
            crate::systems::insights::inspect_insights(mine, limit, json)
        }
    }
}
