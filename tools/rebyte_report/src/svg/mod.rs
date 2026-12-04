//! Draws the README's four status SVGs (`status-badges.svg`, `status-checklist.svg`,
//! `status-libraries.svg`, and `status-treemap.svg`).

mod badges;
mod checklist;
mod libraries;
mod primitives;
mod style;
mod treemap;

pub(crate) use badges::draw_badges;
pub(crate) use checklist::{ChecklistRow, draw_checklist};
pub(crate) use libraries::{LibraryRow, draw_libraries};
pub(crate) use primitives::{commas, percent};
pub(crate) use treemap::{TreemapArea, draw_treemap};

#[cfg(test)]
pub(crate) use primitives::{bar, escape};
#[cfg(test)]
pub(crate) use style::{ACCEPTED_COLOUR, OPEN_COLOUR};
#[cfg(test)]
pub(crate) use treemap::squarify;
