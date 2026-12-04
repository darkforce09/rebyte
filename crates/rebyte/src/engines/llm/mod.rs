//! LLM engine: model providers, prompt templates and compaction, reply parsing/fixups, header synthesis, few-shot retrieval, call logging, stop rules, and trial files.

pub mod call_log;
pub mod catalog;
pub mod example_retrieval;
pub mod header_synthesis;
pub mod model_reply;
pub mod prompts;
pub mod providers;
pub mod stop_rules;
pub mod work_files;

#[cfg(test)]
mod tests;
