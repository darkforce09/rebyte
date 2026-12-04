//! Downloads a PDB from Microsoft's public symbol server and checks it matches its image.

use std::path::Path;
use std::process::Command;

use super::pdb_index::pdb_identity;
use super::pe::DebugIdentity;

/// Microsoft's public symbol server.
pub const SYMBOL_SERVER: &str = "https://msdl.microsoft.com/download/symbols";

/// Symbol-server URL of the PDB described by `identity`.
pub fn symbol_url(identity: &DebugIdentity, pdb_name: &str) -> String {
    format!("{SYMBOL_SERVER}/{pdb_name}/{}/{pdb_name}", identity.key())
}

/// Whether the PDB at `path` carries `identity`'s GUID and an age at least as high.
pub fn pdb_matches(path: &Path, identity: &DebugIdentity) -> Result<bool, String> {
    let (guid, age) = pdb_identity(path)?;
    Ok(guid == identity.guid && age >= identity.age)
}

/// Downloads `url` to `dest` with `curl`, keeping the file only if it matches `identity`.
pub fn download_pdb(url: &str, dest: &Path, identity: &DebugIdentity) -> Result<(), String> {
    let partial = dest.with_extension("pdb.part");
    let _ = std::fs::remove_file(&partial);
    let output = Command::new("curl")
        .args(["-fsSL", "--retry", "2", "--max-time", "300", "-o"])
        .arg(&partial)
        .arg(url)
        .output()
        .map_err(|error| format!("running curl: {error}"))?;
    if !output.status.success() {
        let _ = std::fs::remove_file(&partial);
        return Err(format!(
            "downloading {url} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    match pdb_matches(&partial, identity) {
        Ok(true) => std::fs::rename(&partial, dest)
            .map_err(|error| format!("moving {}: {error}", partial.display())),
        Ok(false) => {
            let _ = std::fs::remove_file(&partial);
            Err(format!("{url} does not match GUID {}", identity.key()))
        }
        Err(error) => {
            let _ = std::fs::remove_file(&partial);
            Err(error)
        }
    }
}
