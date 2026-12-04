//! Clone propagation: matches open functions against structurally identical accepted exemplars
//! and mechanically instantiates C++ without calling a model.

mod index;
mod instantiate;
mod literal_rewrite;
mod ranking;
mod rewrite;
mod skeleton;
mod skeleton_match;

pub use index::{compute_open_cluster_sizes, record_accepted_clone, warm_clone_index, warm_index};
pub(super) use ranking::match_clones_decoded;

#[cfg(test)]
mod tests;
