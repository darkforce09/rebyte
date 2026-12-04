//! Cross-platform SQLite path helpers, read-only URI builder, and `VACUUM INTO` snapshot helper.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, params};

use crate::error::{Result, io_err};

/// Returns the `telemetry.db` sibling path paired with `state_db`.
///
/// Standard names (`state.db` or legacy `rebyte.db`) map to `telemetry.db` in the same folder;
/// custom filenames (`foo.db`) map to `foo.telemetry.db` so isolated test databases in a shared
/// temp directory never collide.
pub fn telemetry_db_path_for_state(state_db: &Path) -> PathBuf {
    sibling_db_path(state_db, "telemetry")
}

/// Returns the `cache.db` sibling path paired with `state_db`.
///
/// Standard names (`state.db` or legacy `rebyte.db`) map to `cache.db` in the same folder;
/// custom filenames (`foo.db`) map to `foo.cache.db`.
pub fn cache_db_path_for_state(state_db: &Path) -> PathBuf {
    sibling_db_path(state_db, "cache")
}

fn sibling_db_path(state_db: &Path, role: &str) -> PathBuf {
    let file_name = state_db.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if file_name == "state.db" || file_name == "rebyte.db" {
        state_db.with_file_name(format!("{role}.db"))
    } else {
        let stem = state_db
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("state");
        state_db.with_file_name(format!("{stem}.{role}.db"))
    }
}

/// Converts a filesystem path into a plain SQLite path string, stripping any Windows `\\?\` prefix.
pub(crate) fn plain_sqlite_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string()
}

/// Builds a cross-platform SQLite `file:...?mode=ro` URI for `ATTACH DATABASE`.
pub(crate) fn build_readonly_sqlite_uri(path: &Path) -> Result<String> {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir()
                .map(|cwd| cwd.join(path))
                .unwrap_or_else(|_| path.to_path_buf())
        }
    });
    let raw = abs.to_string_lossy();
    // Strip Windows verbatim prefix `\\?\` if present.
    let plain = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    let slashed = plain.replace('\\', "/");
    let mut encoded = String::with_capacity(slashed.len() + 24);
    encoded.push_str("file:");
    if !slashed.starts_with('/') {
        // Windows drive letter path `C:/...` -> `file:///C:/...`
        encoded.push_str("///");
    }
    for ch in slashed.chars() {
        match ch {
            '%' => encoded.push_str("%25"),
            '?' => encoded.push_str("%3F"),
            '#' => encoded.push_str("%23"),
            other => encoded.push(other),
        }
    }
    encoded.push_str("?mode=ro");
    Ok(encoded)
}

/// Non-destructively snapshots an existing SQLite database (`src`, including any uncheckpointed
/// WAL frames) into a new self-contained database file at `dst` via `VACUUM INTO` + atomic rename.
///
/// Leaves `src` untouched on disk. No-ops if `dst` already exists.
pub fn snapshot_sqlite_file(src: &Path, dst: &Path) -> Result<()> {
    if dst.exists() {
        return Ok(());
    }
    if let Some(parent) = dst.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| io_err(parent, e))?;
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let stem = dst
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("state.db");
    let tmp = dst.with_file_name(format!("{stem}.migrating.{}.{nanos}", std::process::id()));
    let _ = std::fs::remove_file(&tmp);

    let rw_flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_URI;
    let conn = match Connection::open_with_flags(src, rw_flags) {
        Ok(c) => c,
        Err(_) => {
            let ro_flags = OpenFlags::SQLITE_OPEN_READ_ONLY
                | OpenFlags::SQLITE_OPEN_NO_MUTEX
                | OpenFlags::SQLITE_OPEN_URI;
            Connection::open_with_flags(src, ro_flags)?
        }
    };
    let res = (|| -> Result<()> {
        conn.execute_batch("PRAGMA busy_timeout = 5000;")?;
        let plain = plain_sqlite_path(&tmp);
        conn.execute("VACUUM INTO ?1", params![plain])?;
        Ok(())
    })();
    drop(conn);

    if let Err(err) = res {
        let _ = std::fs::remove_file(&tmp);
        return Err(err);
    }
    if dst.exists() {
        let _ = std::fs::remove_file(&tmp);
        return Ok(());
    }
    if let Err(err) = std::fs::rename(&tmp, dst) {
        let _ = std::fs::remove_file(&tmp);
        return Err(io_err(dst, err));
    }
    Ok(())
}

pub(super) fn migrating_temp_path(target: &Path, stamp: u128) -> PathBuf {
    let name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("db.sqlite");
    target.with_file_name(format!("{name}.migrating.{}.{stamp}", std::process::id()))
}

pub(super) fn remove_sqlite_and_sidecars(path: &Path) {
    let _ = std::fs::remove_file(path);
    for suffix in ["-wal", "-shm"] {
        let mut sidecar = path.as_os_str().to_os_string();
        sidecar.push(suffix);
        let _ = std::fs::remove_file(PathBuf::from(sidecar));
    }
}

pub(super) fn publish_file(tmp: &Path, dst: &Path) -> Result<()> {
    remove_sqlite_and_sidecars(dst);
    std::fs::rename(tmp, dst).map_err(|e| io_err(dst, e))
}
