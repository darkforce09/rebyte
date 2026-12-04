//! Structural consistency checks between the unit classes and the project configuration.

use std::collections::{BTreeMap, BTreeSet};

use rebyte_core::project::{ProjectConfig, area_claim_label};
use rebyte_storage::ClaimRecord;

use super::counts::Counts;

/// One engine area or library row derived from the project configuration and the claims.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ListedItem {
    pub(crate) name: String,
    pub(crate) claim: String,
    /// Layer name for an engine area; empty for a library.
    pub(crate) layer: String,
    /// Library method (`compiler objects`, `public source`, or `no source`); empty for an engine area.
    pub(crate) method: String,
}

/// Builds ordered engine-area and library lists from `project` and active `claims`.
pub(crate) fn build_lists(
    project: &ProjectConfig,
    claims: &[ClaimRecord],
) -> (Vec<ListedItem>, Vec<ListedItem>) {
    let mut areas = Vec::new();
    for layer in &project.areas.layers {
        for area in &layer.areas {
            areas.push(ListedItem {
                name: area.clone(),
                claim: area_claim_label(claims, area),
                layer: layer.id.clone(),
                method: String::new(),
            });
        }
    }
    let libraries = project
        .areas
        .libraries
        .iter()
        .map(|lib| ListedItem {
            name: lib.name.clone(),
            claim: area_claim_label(claims, &lib.name),
            layer: String::new(),
            method: lib.method.as_str().to_string(),
        })
        .collect();
    (areas, libraries)
}

/// Validates the configured areas & libraries against unit counts: every area listed once, on the right list.
pub(crate) fn check_lists(
    counts: &BTreeMap<String, Counts>,
    project: &ProjectConfig,
    problems: &mut Vec<String>,
) {
    let library: BTreeSet<&str> = project
        .areas
        .libraries
        .iter()
        .map(|lib| lib.name.as_str())
        .collect();
    let mut seen: BTreeSet<&str> = BTreeSet::new();

    for layer in &project.areas.layers {
        for area in &layer.areas {
            if !seen.insert(area.as_str()) {
                problems.push(format!("config: `{area}` is listed more than once"));
            }
            if library.contains(area.as_str()) {
                problems.push(format!(
                    "config: `{area}` is in both areas.layers (`{}`) and areas.libraries",
                    layer.id
                ));
            }
            if !counts.contains_key(area.as_str()) {
                problems.push(format!("config: `{area}` has no unit classes"));
            }
        }
    }

    for lib in &project.areas.libraries {
        if !seen.insert(lib.name.as_str())
            && !project
                .areas
                .layers
                .iter()
                .any(|l| l.areas.contains(&lib.name))
        {
            problems.push(format!(
                "config: library `{}` is listed more than once",
                lib.name
            ));
        }
        if !counts.contains_key(lib.name.as_str()) {
            problems.push(format!(
                "config: library `{}` has no unit classes",
                lib.name
            ));
        }
    }

    for name in counts.keys() {
        if !seen.contains(name.as_str()) {
            problems.push(format!(
                "config: area `{name}` is missing from areas.layers / areas.libraries"
            ));
        }
    }
}
