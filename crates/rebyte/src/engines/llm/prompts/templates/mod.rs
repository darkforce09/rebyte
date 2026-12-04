//! Prompt page templates, small-model checklist, placeholder rendering, and system-cache splitting.

mod agent_page;
mod function_page;
mod header_page;
mod render;
mod reply_guards;
mod small_model_guide;
mod system_prompts;

pub use agent_page::AGENT_PAGE;
pub use function_page::PAGE;
pub use header_page::HEADER_PAGE;
pub use render::{render, split_for_system_cache};
pub use reply_guards::{
    AGY_AGENT_GUARD, AGY_CODE_BLOCKS_GUARD, MUSE_AGENT_GUARD, MUSE_CODE_BLOCKS_GUARD,
};
pub use small_model_guide::GEMMA_GUIDE;
pub use system_prompts::{AGENT_SYSTEM, SYSTEM};
