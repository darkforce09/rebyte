//! Disables MSVC's `vctip.exe` telemetry helper under Wine so `cl.exe` does not spawn crash dialogs.

use std::path::Path;

#[cfg(not(windows))]
use rebyte_core::workspace as paths;

/// Neutralizes MSVC's `vctip.exe` telemetry daemon on Linux/Wine by renaming it to
/// `vctip.exe.disabled`. `vctip.exe` is not pinned in the operation log, and disabling it
/// prevents `cl.exe` under Wine from spawning crashing `vctip.exe` / `winedbg` dialogs.
///
/// Idempotent and safe under concurrent calls; no-op on Windows.
pub fn neutralize_vctip(root: &Path) -> usize {
    #[cfg(windows)]
    {
        let _ = root;
        0
    }
    #[cfg(not(windows))]
    {
        let mut candidates = Vec::new();
        let bin = super::super::toolset::compiler_bin_for(root);
        candidates.push(bin.join("vctip.exe"));
        let msvc_root = paths::msvc_dir_for(root)
            .join("VC")
            .join("Tools")
            .join("MSVC");
        if let Ok(versions) = std::fs::read_dir(&msvc_root) {
            for ver in versions.flatten() {
                let bin_dir = ver.path().join("bin");
                if let Ok(hosts) = std::fs::read_dir(&bin_dir) {
                    for host in hosts.flatten() {
                        if let Ok(targets) = std::fs::read_dir(host.path()) {
                            for target in targets.flatten() {
                                let p = target.path().join("vctip.exe");
                                if !candidates.contains(&p) {
                                    candidates.push(p);
                                }
                            }
                        }
                    }
                }
            }
        }
        let mut renamed = 0usize;
        for path in candidates {
            if !path.is_file() {
                continue;
            }
            let disabled = path.with_file_name("vctip.exe.disabled");
            if std::fs::rename(&path, &disabled).is_ok() {
                renamed += 1;
            }
        }
        renamed
    }
}
