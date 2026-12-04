//! Tool parsing, read-only inspection tools, check/review execution, and read-only loop guard.

mod audit_tool;
mod check_tool;
mod inspect_tools;
mod loop_guard;
mod tool_call;

pub(super) use audit_tool::tool_audit;
pub(super) use check_tool::{execute_check, execute_finish_review};
pub(super) use inspect_tools::tool_pseudo;
pub use inspect_tools::{tool_data, tool_disasm, tool_read_file};
#[cfg(test)]
pub(super) use loop_guard::MAX_CONSECUTIVE_READONLY_TURNS;
pub(super) use loop_guard::{
    InspectLoopGuard, InspectLoopVerdict, MAX_INSPECT_TURNS, ReadOnlyKey, read_only_key_from_call,
    tool_call_label,
};
pub(super) use tool_call::MAX_PSEUDO_CHARS;
pub use tool_call::{ToolCall, parse_tool_calls};
