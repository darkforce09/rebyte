//! Divergence tracing, structured diff building, and feedback formatting.

mod build;
mod call_lines;
mod checkpoints;
mod replay;
mod text;
mod value_format;

#[cfg(test)]
mod tests;

pub use build::build_divergence;
pub(in crate::systems::verify::emulation_check) use replay::diagnose_seed_with_overrides;
pub use replay::diagnose_single_seed;
pub use text::{format_divergence, format_divergence_with_options};
