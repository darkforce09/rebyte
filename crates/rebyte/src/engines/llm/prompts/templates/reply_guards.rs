//! Reply-format guards appended after the prompt by the providers whose backends would
//! otherwise reach for their own tools.

/// `agy` guard on code-block calls.
pub const AGY_CODE_BLOCKS_GUARD: &str = "\n\nReply in this chat with ONLY the fenced code blocks asked for. Do not call any tool, do not read or write files, do not explore.";

/// `agy` guard on tool-using agent calls.
pub const AGY_AGENT_GUARD: &str = "\n\nDo not call CLI, filesystem, or shell tools. Reply ONLY with the fenced ```tool JSON and/or ```cpp blocks described above.";

/// `muse` guard on code-block calls.
pub const MUSE_CODE_BLOCKS_GUARD: &str =
    "\n\nReply with ONLY the fenced code blocks asked for, nothing else.";

/// `muse` guard on tool-using agent calls.
pub const MUSE_AGENT_GUARD: &str =
    "\n\nReply ONLY with the fenced ```tool JSON and/or ```cpp blocks described above.";
