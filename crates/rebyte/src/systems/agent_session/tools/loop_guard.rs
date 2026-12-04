//! Agent-session read-only tool key adapter and display labels backed by
//! [`crate::systems::session::InspectLoopGuard`].

use super::inspect_tools::disasm_target_address;
use super::tool_call::ToolCall;

#[cfg(test)]
pub(in crate::systems::agent_session) use crate::systems::session::MAX_CONSECUTIVE_READONLY_TURNS;
pub(in crate::systems::agent_session) use crate::systems::session::{
    InspectLoopGuard, InspectLoopVerdict, MAX_INSPECT_TURNS, ReadOnlyKey,
};

/// Maps a parsed agent [`ToolCall`] to its canonical [`ReadOnlyKey`], or `None` for action tools.
pub(in crate::systems::agent_session) fn read_only_key_from_call(
    fn_address: u64,
    call: &ToolCall,
) -> Option<ReadOnlyKey> {
    match call {
        ToolCall::Disasm {
            address,
            offset,
            bytes,
        } => Some(ReadOnlyKey::Disasm {
            target: disasm_target_address(fn_address, *address, *offset),
            bytes: *bytes,
        }),
        ToolCall::Pseudo { address } => Some(ReadOnlyKey::Pseudo { address: *address }),
        ToolCall::Data { address, bytes } => Some(ReadOnlyKey::Data {
            address: *address,
            bytes: *bytes,
        }),
        ToolCall::ReadFile {
            path,
            start_line,
            end_line,
        } => Some(ReadOnlyKey::ReadFile {
            path: path
                .trim()
                .replace('\\', "/")
                .trim_start_matches("./")
                .to_string(),
            start_line: *start_line,
            end_line: *end_line,
        }),
        ToolCall::Check { .. }
        | ToolCall::Audit { .. }
        | ToolCall::DiagnoseSeed { .. }
        | ToolCall::DataflowSlice { .. }
        | ToolCall::C2Why
        | ToolCall::FinishReview
        | ToolCall::GiveUp { .. }
        | ToolCall::Invalid(_) => None,
    }
}

pub(in crate::systems::agent_session) fn tool_call_label(call: &ToolCall) -> String {
    match call {
        ToolCall::Disasm { .. } => "disasm".to_string(),
        ToolCall::Pseudo { address } => format!("pseudo({address:#x})"),
        ToolCall::Data { address, .. } => format!("data({address:#x})"),
        ToolCall::ReadFile { path, .. } => format!("read_file({path})"),
        ToolCall::DiagnoseSeed { seed } => format!("diagnose_seed({seed})"),
        ToolCall::DataflowSlice { seed } => format!("dataflow_slice({seed})"),
        ToolCall::C2Why => "c2_why".to_string(),
        ToolCall::Audit {
            part,
            region: Some(r),
        } => format!("audit({part}, region {r})"),
        ToolCall::Audit { part, .. } => format!("audit({part})"),
        ToolCall::FinishReview => "finish_review".to_string(),
        ToolCall::GiveUp { .. } => "give_up".to_string(),
        ToolCall::Check { runs, .. } => format!("check(runs={runs})"),
        ToolCall::Invalid(_) => "invalid-tool".to_string(),
    }
}
