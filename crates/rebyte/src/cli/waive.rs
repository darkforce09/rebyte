//! CLI `waive` command dispatch (`list`, `inspect`, `sign`, and `revoke`).

use serde_json::json;

use super::RunContext;
use super::arguments::WaiveAction;
use super::submit_job::submit_client_job;
use crate::Error;

/// Dispatches `waive <list|inspect|sign|revoke>` subcommands.
pub(super) fn run(action: WaiveAction, ctx: &RunContext) -> Result<i32, Error> {
    match action {
        WaiveAction::List { json } => crate::systems::verify::waiver::list_cmd(json),
        WaiveAction::Inspect { names, only } => {
            if !ctx.standalone {
                submit_client_job(
                    "waive",
                    json!({ "action": "inspect", "names": names, "only": only }),
                    ctx.detach,
                )
            } else {
                crate::systems::verify::waiver::inspect_cmd(&names, &only)
            }
        }
        WaiveAction::Sign {
            unit,
            address,
            reason,
            signer,
            instructions,
            no_update,
        } => {
            if !ctx.standalone {
                submit_client_job(
                    "waive",
                    json!({
                        "action": "sign",
                        "unit": unit,
                        "address": address,
                        "reason": reason,
                        "signer": signer,
                        "instructions": instructions,
                        "no_update": no_update,
                    }),
                    ctx.detach,
                )
            } else {
                crate::systems::verify::waiver::sign_cmd(
                    &crate::systems::verify::waiver::SignOptions {
                        name: &unit,
                        address,
                        reason: &reason,
                        signer: signer.as_deref(),
                        instructions: &instructions,
                        no_update,
                    },
                )
            }
        }
        WaiveAction::Revoke { unit, address } => {
            if !ctx.standalone {
                submit_client_job(
                    "waive",
                    json!({ "action": "revoke", "unit": unit, "address": address }),
                    ctx.detach,
                )
            } else {
                crate::systems::verify::waiver::revoke_cmd(&unit, address)
            }
        }
    }
}
