//! Source hash of a reconstructed function: the key its verdicts are recorded under in the
//! operation log.
//!
//! The hash is SHA-256 over the function's `.cpp` and every project header it includes,
//! directly or through other headers. A quoted `#include "x"` resolves against the including
//! file's folder, then `engine/include/`; an angle `#include <x>` resolves against
//! `engine/include/` only. Includes that resolve to no file under `engine/` (system and MSVC
//! headers) are left out. The files are hashed in order of their `engine/`-relative path, each as
//! the path, a zero byte, the content length as little-endian `u64`, then the content. A function
//! with no source hashes zero files. A function taken from a pinned MSVC library (source
//! `msvc:<lib>#<member>`) hashes the source string itself.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};

/// Prefix of sources that name a member of a pinned MSVC library instead of a file.
const LIBRARY_PREFIX: &str = "msvc:";

/// Hash of `source` (relative to `engine_dir`, as stored in a unit row) and the project headers
/// it includes. `None` when the `.cpp` itself is missing.
pub fn source_hash(engine_dir: &Path, source: &str) -> Option<[u8; 32]> {
    hash_with_files(engine_dir, source).map(|(hash, _)| hash)
}

/// [`source_hash`] and the `engine/`-relative paths of the files it read.
pub fn hash_with_files(engine_dir: &Path, source: &str) -> Option<([u8; 32], Vec<String>)> {
    if source.starts_with(LIBRARY_PREFIX) {
        return Some((Sha256::digest(source.as_bytes()).into(), Vec::new()));
    }
    let engine_dir = normalize(engine_dir);
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    if !source.is_empty() {
        let cpp = normalize(&engine_dir.join(source));
        let text = std::fs::read(&cpp).ok()?;
        let mut pending = vec![(cpp, text)];
        while let Some((path, text)) = pending.pop() {
            let Some(rel) = engine_relative(&engine_dir, &path) else {
                continue;
            };
            if files.contains_key(&rel) {
                continue;
            }
            for include in includes(&text) {
                let Some(found) = resolve(&engine_dir, &path, &include) else {
                    continue;
                };
                let seen =
                    engine_relative(&engine_dir, &found).is_none_or(|r| files.contains_key(&r));
                if !seen && let Ok(bytes) = std::fs::read(&found) {
                    pending.push((found, bytes));
                }
            }
            files.insert(rel, text);
        }
    }
    let mut hasher = Sha256::new();
    for (rel, text) in &files {
        hasher.update(rel.as_bytes());
        hasher.update([0u8]);
        hasher.update((text.len() as u64).to_le_bytes());
        hasher.update(text);
    }
    Some((hasher.finalize().into(), files.into_keys().collect()))
}

/// An `#include` target and whether it was quoted.
struct Include {
    name: String,
    quoted: bool,
}

fn includes(text: &[u8]) -> Vec<Include> {
    let text = String::from_utf8_lossy(text);
    let mut out = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.trim_start().strip_prefix('#') else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix("include") else {
            continue;
        };
        let rest = rest.trim_start();
        let (quoted, close) = match rest.chars().next() {
            Some('"') => (true, '"'),
            Some('<') => (false, '>'),
            _ => continue,
        };
        if let Some(end) = rest[1..].find(close) {
            out.push(Include {
                name: rest[1..1 + end].to_string(),
                quoted,
            });
        }
    }
    out
}

fn resolve(engine_dir: &Path, from: &Path, include: &Include) -> Option<PathBuf> {
    let local = from.parent().map(|dir| dir.join(&include.name));
    let shared = Some(engine_dir.join("include").join(&include.name));
    let candidates = if include.quoted {
        [local, shared]
    } else {
        [shared, None]
    };
    candidates
        .into_iter()
        .flatten()
        .map(|path| normalize(&path))
        .find(|path| path.starts_with(engine_dir) && path.is_file())
}

/// Removes `.` and `..` components without touching the file system.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

fn engine_relative(engine_dir: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(engine_dir).ok()?;
    Some(
        rel.components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/"),
    )
}

#[cfg(test)]
mod tests {
    use super::source_hash;

    fn write(root: &std::path::Path, rel: &str, text: &str) {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn hash_follows_project_headers_and_ignores_others() {
        let dir = tempfile::tempdir().unwrap();
        let engine = dir.path().join("engine");
        write(
            &engine,
            "src/a/Foo.cpp",
            "#include \"a/Foo.h\"\n#include <windows.h>\nint f() { return 1; }\n",
        );
        write(&engine, "include/a/Foo.h", "#include \"engine/engine.h\"\n");
        write(&engine, "include/engine/engine.h", "// shared\n");
        write(&engine, "include/a/Unused.h", "// not included\n");

        let base = source_hash(&engine, "src/a/Foo.cpp").unwrap();
        assert_eq!(source_hash(&engine, "src/a/Foo.cpp"), Some(base));

        write(
            &engine,
            "include/a/Unused.h",
            "// changed, still not included\n",
        );
        assert_eq!(source_hash(&engine, "src/a/Foo.cpp"), Some(base));

        write(&engine, "include/engine/engine.h", "// shared, edited\n");
        assert_ne!(source_hash(&engine, "src/a/Foo.cpp"), Some(base));

        write(&engine, "include/engine/engine.h", "// shared\n");
        assert_eq!(source_hash(&engine, "src/a/Foo.cpp"), Some(base));

        assert_eq!(source_hash(&engine, "src/a/Missing.cpp"), None);
        assert!(source_hash(&engine, "").is_some_and(|empty| empty != base));
        let library = source_hash(&engine, "msvc:libcmt.lib#3");
        assert!(library.is_some_and(|hash| hash != base));
        assert_ne!(library, source_hash(&engine, "msvc:libcmt.lib#4"));
    }
}
