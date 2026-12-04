//! Snapshot of file sizes and modification times under `engine/` for source-hash caching.

use std::collections::HashMap;
use std::path::Path;
use std::time::UNIX_EPOCH;

use rebyte_storage::FileStat;
use sha2::{Digest, Sha256};

/// Size and modification time of every file under `engine/`, keyed by `engine/`-relative path.
pub(super) struct SourceTree {
    pub(super) files: HashMap<String, (u64, i64)>,
    /// Changes when a file is added or removed.
    pub(super) paths_digest: String,
    /// Changes when any file is added, removed or modified.
    pub(super) stats_digest: String,
}

impl SourceTree {
    pub(super) fn scan(engine_dir: &Path) -> Self {
        let mut entries: Vec<(String, u64, i64)> = Vec::new();
        let mut pending = vec![engine_dir.to_path_buf()];
        while let Some(dir) = pending.pop() {
            let Ok(read) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in read.flatten() {
                let path = entry.path();
                let Ok(meta) = std::fs::metadata(&path) else {
                    continue;
                };
                if meta.is_dir() {
                    pending.push(path);
                } else if let Ok(rel) = path.strip_prefix(engine_dir) {
                    let rel = rel
                        .components()
                        .map(|c| c.as_os_str().to_string_lossy().into_owned())
                        .collect::<Vec<_>>()
                        .join("/");
                    entries.push((rel, meta.len(), mtime_nanos(&meta)));
                }
            }
        }
        entries.sort();
        let mut paths = Sha256::new();
        let mut stats = Sha256::new();
        for (rel, size, mtime) in &entries {
            paths.update(rel.as_bytes());
            paths.update([0u8]);
            stats.update(rel.as_bytes());
            stats.update([0u8]);
            stats.update(size.to_le_bytes());
            stats.update(mtime.to_le_bytes());
        }
        Self {
            paths_digest: hex(&paths.finalize()),
            stats_digest: hex(&stats.finalize()),
            files: entries
                .into_iter()
                .map(|(rel, size, mtime)| (rel, (size, mtime)))
                .collect(),
        }
    }

    pub(super) fn stamp(&self) -> String {
        format!("{}:{}", self.paths_digest, self.stats_digest)
    }

    pub(super) fn unchanged(&self, deps: &[FileStat]) -> bool {
        deps.iter().all(|(rel, size, mtime)| {
            self.files
                .get(rel)
                .is_some_and(|(s, m)| s == size && m == mtime)
        })
    }
}

fn mtime_nanos(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as i64)
        .unwrap_or(0)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
