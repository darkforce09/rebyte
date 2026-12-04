//! System prompts for code-generation calls and interactive agent sessions.

/// System prompt sent for standard header- and function-writing calls.
pub const SYSTEM: &str = "You reconstruct the C++ source of one function of a game engine so that it compiles to the same machine code as the game, or to code that behaves identically. Answer with the fenced cpp blocks asked for, nothing else.";

/// Base system prompt for interactive multi-turn agent tool-loop sessions.
pub const AGENT_SYSTEM: &str = "You reconstruct the C++ source of a game engine function using the interactive inspection and checker tools described in the prompt. Reply using fenced ```tool JSON blocks and/or ```cpp blocks.";
