//! Manifest consistency checks, bucket counting, and status SVG generation orchestration.

mod checks;
mod counts;
mod generate;

pub(crate) use generate::run;

#[cfg(test)]
pub(crate) use checks::{ListedItem, build_lists, check_lists};
#[cfg(test)]
pub(crate) use counts::count;
#[cfg(test)]
pub(crate) use generate::write_pictures;
