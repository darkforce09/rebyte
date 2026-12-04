//! CodeView `.debug$S` / `.debug$T` call-site & procedure signature extraction.

mod call_site_map;
mod codeview;
mod extract;
mod type_table;

pub use call_site_map::CallSites;
pub(crate) use extract::ParsedCodeView;
pub use extract::{calls_through, extract_call_sites, extract_proc_signatures, object_sizes};

#[cfg(test)]
mod tests;
