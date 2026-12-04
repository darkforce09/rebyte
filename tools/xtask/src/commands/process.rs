//! Child process execution helpers for `xtask`.

use std::path::Path;
use std::process::Command;

pub(crate) fn run_cmd(root: &Path, program: &str, args: &[&str]) -> Result<i32, String> {
    let mut command = Command::new(program);
    command.args(args).current_dir(root);
    if program == "cargo" {
        if std::env::var_os("CARGO_BUILD_JOBS").is_none() {
            command.env("CARGO_BUILD_JOBS", "4");
        }
        if args.first().copied() == Some("test") {
            if std::env::var_os("RUST_TEST_THREADS").is_none() {
                command.env("RUST_TEST_THREADS", "4");
            }
            if std::env::var_os("REBYTE_EMU_CONCURRENCY").is_none() {
                command.env("REBYTE_EMU_CONCURRENCY", "2");
            }
        }
    }
    let status = command
        .status()
        .map_err(|e| format!("running `{program} {}`: {e}", args.join(" ")))?;
    Ok(status.code().unwrap_or(1))
}
