//! Fixed-width CLI status table (`rebyte status`).

mod table;

pub use table::{status_main, status_render};

#[cfg(test)]
mod tests;
