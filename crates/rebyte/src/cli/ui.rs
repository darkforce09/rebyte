//! CLI `ui` command launching the native desktop window.

use std::path::Path;

use crate::Error;

/// Launches the native Iced UI window connected via `subscribe` to headless `rebyte daemon`
/// (requires the default `ui` Cargo feature).
pub fn launch_ui(repo: Option<&Path>, worktree: Option<String>) -> Result<i32, Error> {
    #[cfg(feature = "ui")]
    {
        let root = match repo {
            Some(path) => path.to_path_buf(),
            None => rebyte_core::workspace::root()?,
        };
        rebyte_ui::run(root, worktree)?;
        Ok(0)
    }
    #[cfg(not(feature = "ui"))]
    {
        let _ = (repo, worktree);
        Err(Error::Service(
            "this `rebyte` binary was built without the `ui` feature; rebuild with default features (`cargo build --release -p rebyte`)"
                .to_string(),
        ))
    }
}
