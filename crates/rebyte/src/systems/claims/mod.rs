//! Area + byte-size claims (`claim.add`/`claim.drop` operations, cached in `rebyte.db`),
//! overlap checks, free-batch inventory, and `rebyte claim` CLI orchestration.

mod command;
mod inventory;
mod inventory_text;
mod rules;
mod saved_claims;

pub use command::run;
pub use inventory::{
    AreaEntry, ClaimOptions, Inventory, InventoryInputs, inventory, inventory_at, inventory_with,
};
pub use inventory_text::{inventory_json, render_inventory};
pub use rebyte_storage::ClaimRecord as ClaimRow;
pub use rules::{
    blocker_for, blocker_for_rows, blocker_for_with, claim_owner_of, claim_owner_of_rows,
    conflicts_for, conflicts_for_rows, engine_set, same_area_other_bands_rows,
};
pub use saved_claims::{load, save};

#[cfg(test)]
mod tests;
