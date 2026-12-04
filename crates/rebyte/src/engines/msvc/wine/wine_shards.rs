//! Sharded Linux Wine prefix pool for eliminating single-`wineserver` IPC lock contention.
//!
//! Creates `P` isolated Wine prefixes under `.rebyte/tools/wine/shards/shard-{0..P-1}`
//! (Law 8 compliant), keeps each shard's `wineserver -p1800` warm, and routes concurrent
//! `cl.exe` invocations to the least-loaded shard. No-op pass-through on native Windows.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock, RwLock};

use super::wine_launcher::{Launcher, cached_launcher, ensure_wineserver_warm_with};
use rebyte_core::config::env as env_cfg;
use rebyte_core::workspace as paths;

/// Returns the configured Wine shard count (`1` on Windows; `REBYTE_WINE_SHARDS` or
/// `config.json` `toolchain.wine_shards`, else `(cpus / 4).clamp(2, 6)` on Linux).
pub fn wine_shard_count() -> usize {
    if cfg!(windows) {
        return 1;
    }
    if let Some(n) = env_cfg().wine_shards {
        return n.clamp(1, 8);
    }
    if let Ok(root) = paths::root()
        && let Some(n) = rebyte_core::config::effective_wine_shards(&root)
    {
        return n.clamp(1, 8);
    }
    let cpus = std::thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(8);
    (cpus / 4).clamp(2, 6)
}

struct ShardEntry {
    launcher: Arc<Launcher>,
    in_flight: AtomicUsize,
}

struct ShardPool {
    shards: Vec<Arc<ShardEntry>>,
    rr: AtomicUsize,
}

/// RAII lease releasing a shard's in-flight counter when the compile finishes.
pub(in crate::engines::msvc) struct WineShardLease {
    entry: Option<Arc<ShardEntry>>,
    fallback: Option<Arc<Launcher>>,
}

impl WineShardLease {
    pub(in crate::engines::msvc) fn launcher(&self) -> &Launcher {
        if let Some(ref e) = self.entry {
            &e.launcher
        } else if let Some(ref f) = self.fallback {
            f
        } else {
            unreachable!("WineShardLease always holds either a shard entry or fallback launcher")
        }
    }
}

impl Drop for WineShardLease {
    fn drop(&mut self) {
        if let Some(ref e) = self.entry {
            e.in_flight.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

/// Rewrites `WINEPREFIX` in both `env` and any `distrobox-host-exec` `WINEPREFIX=...` arg.
pub(in crate::engines::msvc) fn launcher_with_wineprefix(
    base: &Launcher,
    prefix_dir: &std::path::Path,
) -> Launcher {
    let mut cloned = base.clone();
    let prefix_str = prefix_dir.to_string_lossy().into_owned();
    cloned
        .env
        .insert("WINEPREFIX".to_string(), prefix_str.clone());
    for arg in &mut cloned.prefix {
        if arg.starts_with("WINEPREFIX=") {
            *arg = format!("WINEPREFIX={prefix_str}");
        }
    }
    cloned
}

fn shard_pool() -> Result<Option<Arc<ShardPool>>, crate::Error> {
    let count = wine_shard_count();
    if cfg!(windows) || count <= 1 {
        return Ok(None);
    }
    let base = cached_launcher()?;
    if !base.wine {
        return Ok(None);
    }
    let rebyte_dir = paths::rebyte_dir()?;
    let cache_key = (rebyte_dir.clone(), count);

    type ShardPoolCache = RwLock<HashMap<(PathBuf, usize), Arc<ShardPool>>>;
    static POOLS: OnceLock<ShardPoolCache> = OnceLock::new();
    let map = POOLS.get_or_init(|| RwLock::new(HashMap::new()));
    if let Some(hit) = map
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .get(&cache_key)
    {
        return Ok(Some(Arc::clone(hit)));
    }

    let shards_root = rebyte_dir.join("tools").join("wine").join("shards");
    let _ = std::fs::create_dir_all(&shards_root);
    let mut shards = Vec::with_capacity(count);
    for idx in 0..count {
        let dir = shards_root.join(format!("shard-{idx}"));
        let _ = std::fs::create_dir_all(&dir);
        let launcher = launcher_with_wineprefix(&base, &dir);
        shards.push(Arc::new(ShardEntry {
            launcher: Arc::new(launcher),
            in_flight: AtomicUsize::new(0),
        }));
    }
    let pool = Arc::new(ShardPool {
        shards,
        rr: AtomicUsize::new(0),
    });
    let mut guard = map.write().unwrap_or_else(|e| e.into_inner());
    let entry = guard.entry(cache_key).or_insert_with(|| Arc::clone(&pool));
    Ok(Some(Arc::clone(entry)))
}

/// Acquires the least-loaded Wine shard launcher (or the default launcher on Windows / 1-shard)
/// and ensures its `wineserver` is warm.
pub(in crate::engines::msvc) fn acquire_sharded_launcher() -> Result<WineShardLease, crate::Error> {
    if let Some(pool) = shard_pool()? {
        let n = pool.shards.len();
        let start = pool.rr.fetch_add(1, Ordering::Relaxed) % n;
        let mut best_idx = start;
        let mut best_load = usize::MAX;
        for offset in 0..n {
            let idx = (start + offset) % n;
            let load = pool.shards[idx].in_flight.load(Ordering::Acquire);
            if load < best_load {
                best_load = load;
                best_idx = idx;
                if load == 0 {
                    break;
                }
            }
        }
        let chosen = Arc::clone(&pool.shards[best_idx]);
        chosen.in_flight.fetch_add(1, Ordering::AcqRel);
        ensure_wineserver_warm_with(&chosen.launcher);
        return Ok(WineShardLease {
            entry: Some(chosen),
            fallback: None,
        });
    }
    let base = cached_launcher()?;
    ensure_wineserver_warm_with(&base);
    Ok(WineShardLease {
        entry: None,
        fallback: Some(base),
    })
}

/// Warms all configured Wine shards in parallel before heavy compiler workloads begin.
pub fn warm_all_wine_shards() -> Result<(), crate::Error> {
    if let Some(pool) = shard_pool()? {
        let handles: Vec<_> = pool
            .shards
            .iter()
            .map(|entry| {
                let launcher = Arc::clone(&entry.launcher);
                std::thread::spawn(move || ensure_wineserver_warm_with(&launcher))
            })
            .collect();
        for h in handles {
            let _ = h.join();
        }
        return Ok(());
    }
    let base = cached_launcher()?;
    ensure_wineserver_warm_with(&base);
    Ok(())
}
