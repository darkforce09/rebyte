//! `cargo xtask package [ui]`: sequentially builds and stages `rebyte`, `rebyte-report`,
//! and (on Linux with `appimagetool`) the `rebyte-ui` AppImage into `.rebyte/bin/`.

use std::path::Path;
#[cfg(target_os = "linux")]
use std::process::Command;

use super::process::run_cmd;
use super::repo_paths;

/// Copies `src` to a sibling temp file and renames it onto `dst`.
///
/// Using atomic rename avoids `ETXTBSY` (`Text file busy`) on Linux when
/// `rebyte ui` or `rebyte daemon` is currently executing from `dst`.
fn copy_replace(src: &Path, dst: &Path) -> Result<(), String> {
    let name = dst.file_name().and_then(|n| n.to_str()).unwrap_or("binary");
    let tmp = dst.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    std::fs::copy(src, &tmp)
        .map_err(|e| format!("copying {} to {}: {e}", src.display(), tmp.display()))?;
    if let Err(e) = std::fs::rename(&tmp, dst) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!(
            "installing {} to {}: {e}",
            src.display(),
            dst.display()
        ));
    }
    Ok(())
}

fn stage_release_binary(
    root: &Path,
    bin_dir: &Path,
    package: &str,
    bin: &str,
) -> Result<i32, String> {
    let rc = run_cmd(
        root,
        "cargo",
        &["build", "--locked", "--release", "-p", package],
    )?;
    if rc != 0 {
        return Ok(rc);
    }
    let suffix = if cfg!(windows) { ".exe" } else { "" };
    let filename = format!("{bin}{suffix}");
    let src = root.join("target/release").join(&filename);
    let dst = bin_dir.join(&filename);
    copy_replace(&src, &dst)?;
    println!("installed {}", dst.display());
    Ok(0)
}

pub(crate) fn package_ui(root: &Path) -> Result<i32, String> {
    let bin_dir = repo_paths::bin_dir_for(root);
    std::fs::create_dir_all(&bin_dir)
        .map_err(|e| format!("creating {}: {e}", bin_dir.display()))?;

    for (pkg, bin) in [("rebyte", "rebyte"), ("rebyte_report", "rebyte-report")] {
        let rc = stage_release_binary(root, &bin_dir, pkg, bin)?;
        if rc != 0 {
            return Ok(rc);
        }
    }

    #[cfg(target_os = "linux")]
    if let Some(tool) = repo_paths::which("appimagetool") {
        let stage = root.join("target/appimage/rebyte-ui.AppDir");
        let _ = std::fs::remove_dir_all(&stage);
        let app_bin = stage.join("usr/bin");
        std::fs::create_dir_all(&app_bin)
            .map_err(|e| format!("creating {}: {e}", app_bin.display()))?;
        std::fs::copy(bin_dir.join("rebyte"), app_bin.join("rebyte"))
            .map_err(|e| format!("staging binary: {e}"))?;
        let icon_src = root.join("crates/rebyte_ui/icon.png");
        if icon_src.is_file() {
            let _ = std::fs::copy(&icon_src, stage.join("rebyte-ui.png"));
        }
        std::fs::write(
            stage.join("rebyte-ui.desktop"),
            "[Desktop Entry]\nType=Application\nName=rebyte-ui\nExec=rebyte ui\nIcon=rebyte-ui\nCategories=Development;\n",
        )
        .map_err(|e| format!("writing desktop entry: {e}"))?;
        let apprun = stage.join("AppRun");
        std::fs::write(
            &apprun,
            "#!/bin/sh\nexec \"$(dirname \"$0\")/usr/bin/rebyte\" ui \"$@\"\n",
        )
        .map_err(|e| format!("writing AppRun: {e}"))?;
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&apprun, std::fs::Permissions::from_mode(0o755));
        }
        let img_name = "rebyte-ui-x86_64.AppImage";
        let out_img = root.join("target/appimage").join(img_name);
        let app_rc = Command::new(&tool)
            .arg(&stage)
            .arg(&out_img)
            .env("ARCH", "x86_64")
            .current_dir(root)
            .status()
            .map_err(|e| format!("running appimagetool: {e}"))?;
        if !app_rc.success() {
            return Ok(app_rc.code().unwrap_or(1));
        }
        let staged_img = bin_dir.join(img_name);
        copy_replace(&out_img, &staged_img)?;
        println!("packaged {}", staged_img.display());
    }

    Ok(0)
}
