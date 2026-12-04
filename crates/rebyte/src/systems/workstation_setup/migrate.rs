//! One-time migration of legacy `.workstation/` toolchains and machine-local config files into
//! `.rebyte/` during `rebyte setup`.

use std::path::Path;

use rebyte_core::config::legacy;
use rebyte_core::job_context::emit_stdout;
use rebyte_core::workspace as paths;

/// Copies legacy `.workstation/rebyte/config/{pipeline.json,peer.key,peer.json}` into
/// `.rebyte/config/` when missing in `.rebyte/config/`, preserving `0600` permissions on `peer.key`.
pub(super) fn migrate_legacy_config_files(root: &Path) -> Result<(), crate::Error> {
    let legacy_ws = paths::legacy_workstation_for(root);
    let legacy_cfg_dir = legacy::legacy_nested_config_dir(&legacy_ws);
    if !legacy_cfg_dir.is_dir() {
        return Ok(());
    }
    let new_cfg_dir = paths::config_dir_for(root);
    for (name, secret) in [
        ("pipeline.json", false),
        ("peer.key", true),
        ("peer.json", false),
    ] {
        let src = legacy_cfg_dir.join(name);
        let dst = new_cfg_dir.join(name);
        if !src.is_file() || dst.exists() {
            continue;
        }
        std::fs::copy(&src, &dst).map_err(|source| crate::Error::Io {
            op: "migrating config file",
            path: dst.clone(),
            source,
        })?;
        #[cfg(unix)]
        if secret {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&dst, std::fs::Permissions::from_mode(0o600));
        }
        #[cfg(not(unix))]
        let _ = secret;
        emit_stdout(format!("migrated {} -> {}", src.display(), dst.display()));
    }
    Ok(())
}

/// Moves legacy `.workstation/{msvc,msvc-wine,wineprefix}` and `.workstation/rebyte/wine-shards`
/// into `.rebyte/tools/` when the target paths do not exist yet, avoiding redundant downloads.
pub(super) fn migrate_legacy_toolchains(root: &Path) {
    let legacy_ws = paths::legacy_workstation_for(root);
    #[cfg_attr(windows, allow(unused_mut))]
    let mut moves = vec![
        (legacy_ws.join("msvc"), paths::msvc_dir_for(root)),
        (legacy_ws.join("msvc-wine"), paths::msvc_wine_dir_for(root)),
    ];
    #[cfg(not(windows))]
    {
        moves.push((
            legacy_ws.join("wineprefix"),
            paths::wine_default_prefix_for(root),
        ));
        moves.push((
            legacy_ws.join("rebyte").join("wine-shards"),
            paths::wine_shards_dir_for(root),
        ));
    }
    for (src, dst) in moves {
        if !src.is_dir() || dst.exists() {
            continue;
        }
        if let Some(parent) = dst.parent()
            && std::fs::create_dir_all(parent).is_err()
        {
            continue;
        }
        if std::fs::rename(&src, &dst).is_ok() {
            emit_stdout(format!("migrated {} -> {}", src.display(), dst.display()));
        }
    }
}
