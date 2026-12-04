//! CLI `status` command dispatch (fixed-width text table).

use crate::Error;

/// Runs `rebyte status [name]`.
pub(super) fn run(name: Option<String>) -> Result<i32, Error> {
    crate::systems::status::status_main(name.as_deref())
}
