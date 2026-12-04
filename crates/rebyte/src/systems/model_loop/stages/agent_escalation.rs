//! Escalates an unresolved function from the model loop to the interactive agent session.

use std::collections::HashMap;

use super::super::state::JobOptions;
use crate::systems::agent_session;
use crate::systems::session::{StopBudget, WarmCarry, check_stopped};
use rebyte_core::number_text::{head, tail};
use rebyte_core::units as recipe;

/// Hands off a function to the ladder's agent stage when the run escalates to it
/// and the model loop was not halted by a stop rule or call error.
///
/// When `warm_carry` carries a live provider session matching the configured agent model,
/// [`agent_session::run_agent_session_with_warm`] resumes it directly with zero cold-start resend.
#[allow(clippy::too_many_arguments)]
pub(in crate::systems::model_loop) fn maybe_escalate_to_agent(
    unit: &mut recipe::UnitFile,
    address: u64,
    size: u64,
    options: &JobOptions,
    outcome: &str,
    last_step_draft: Option<&str>,
    last_step_feedback: Option<&str>,
    warm_carry: Option<WarmCarry>,
    baseline_identities: &mut HashMap<u64, String>,
) -> Result<Option<String>, crate::Error> {
    let agent = &options.ladder.agent;
    let unit_pool = agent.model.quota_group();
    if !options.agent
        || matches!(outcome, "stopped" | "call-error")
        || check_stopped(&StopBudget {
            pool: Some(&unit_pool),
            deadline: options.deadline,
            token_budget: options.token_budget,
            calls_offset: options.calls_offset,
        })?
    {
        return Ok(None);
    }
    let mut prior = String::new();
    if let Some(draft) = last_step_draft {
        prior.push_str(&format!(
            "L2 exhausted without acceptance (last outcome: `{outcome}`). Last L2 draft:\n```cpp\n{}\n```",
            tail(draft.trim(), 4000)
        ));
    }
    if let Some(fb) = last_step_feedback {
        if !prior.is_empty() {
            prior.push_str("\n\n");
        }
        prior.push_str(&format!("Last L2 checker feedback:\n\n{}", head(fb, 3000)));
    }
    let agent_opts = agent_session::AgentOptions {
        budget: agent.budget,
        park_on_exhaust: agent.park_on_exhaust,
        model: agent.model,
        deadline: options.deadline,
        token_budget: options.token_budget,
        calls_offset: options.calls_offset,
    };
    let agent_outcome = agent_session::run_agent_session_with_warm(
        unit,
        address,
        size,
        &prior,
        &agent_opts,
        baseline_identities,
        warm_carry,
    )?;
    Ok(Some(agent_outcome))
}
