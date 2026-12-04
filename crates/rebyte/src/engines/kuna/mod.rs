//! Mandatory managed Kuna decompiler engine (`.rebyte/tools/kuna/`):
//! - PE64 decompilation with live pure-C `--assert @FILE` type & prototype propagation
//!   (cached in `cache.kuna_cache` keyed by `(va, assertion_hash, KUNA_COMMIT)`).
//! - Native COFF `.obj` decompilation & structural diff against original PE64 Kuna pseudo-C.
//!
//! Kuna is integrated strictly as an external managed binary (identical to MSVC/Wine) so the
//! `a3-cpp` workspace preserves `#![forbid(unsafe_code)]`.

pub mod assertions;
pub mod obj_diff;
pub mod runner;
pub mod semantic_diff;

#[cfg(test)]
mod tests;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use rebyte_core::{db_access as store, workspace as paths};
use rebyte_storage::KunaCacheRecord;

use crate::engines::ghidra_data::{
    callees, format_name_comment, ghidra_functions, lookup_verified_callee,
};
pub use assertions::{KunaAssertionInput, KunaAssertions, KunaCalleeProto, build_assertions};
pub use obj_diff::{diff_trial_obj, format_kuna_obj_diff};
pub use runner::{KunaFunctionOutput, KunaRunner, SubprocessKunaRunner};

/// Upstream repository URL for Kuna (`rebyte setup` fallback when `--kuna-src` is omitted).
pub const KUNA_URL: &str = "https://github.com/Noelo-Lab/kuna.git";
/// Pinned Kuna commit verified by `require_kuna()`, `rebyte setup`, and `rebyte doctor`.
pub const KUNA_COMMIT: &str = "f512b4210";

/// Verified managed Kuna toolchain installation under `<main>/.rebyte/tools/kuna/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KunaInstall {
    pub bin: PathBuf,
    pub specs: PathBuf,
    pub cache: PathBuf,
    pub commit: String,
}

/// Returns `true` if `specs_dir/Ghidra/Processors/x86/data/languages` contains at least one
/// compiled `.sla` file.
pub fn has_compiled_x86_sla(specs_dir: &Path) -> bool {
    let x86_dir = specs_dir
        .join("Ghidra")
        .join("Processors")
        .join("x86")
        .join("data")
        .join("languages");
    let Ok(entries) = std::fs::read_dir(x86_dir) else {
        return false;
    };
    entries
        .flatten()
        .any(|e| e.path().extension().is_some_and(|ext| ext == "sla"))
}

/// Validates that the mandatory managed Kuna binary, pre-compiled x86 `.sla` specs, and pinned
/// `.commit` stamp are installed under `<main>/.rebyte/tools/kuna/` for `root`.
pub fn require_kuna_for(root: &Path) -> Result<KunaInstall, crate::Error> {
    let bin = paths::kuna_bin_for(root);
    let specs = paths::kuna_specs_dir_for(root);
    let commit_path = paths::kuna_commit_path_for(root);
    let cache = paths::kuna_cache_dir_for(root);

    if !bin.is_file() {
        return Err(crate::Error::Service(format!(
            "mandatory Kuna decompiler binary is missing at {} — run `rebyte setup` to build and stage Kuna {KUNA_COMMIT}",
            bin.display()
        )));
    }
    if !has_compiled_x86_sla(&specs) {
        return Err(crate::Error::Service(format!(
            "Kuna x86 SLEIGH `.sla` specs are missing under {} — run `rebyte setup` to stage Kuna {KUNA_COMMIT}",
            specs.display()
        )));
    }
    let commit = std::fs::read_to_string(&commit_path)
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    if !commit.starts_with(KUNA_COMMIT) {
        return Err(crate::Error::Service(format!(
            "Kuna commit stamp at {} is `{commit}` (expected `{KUNA_COMMIT}`) — run `rebyte setup` to rebuild Kuna",
            commit_path.display()
        )));
    }
    Ok(KunaInstall {
        bin,
        specs,
        cache,
        commit: KUNA_COMMIT.to_string(),
    })
}

/// Validates the active repository checkout's mandatory Kuna installation.
pub fn require_kuna() -> Result<KunaInstall, crate::Error> {
    require_kuna_for(&paths::root()?)
}

/// Cached Kuna PE64 decompilation result for one function.
#[derive(Debug, Clone)]
pub struct KunaDecompiledFn {
    pub address: u64,
    pub pseudo_c: String,
    pub assertions_applied: u64,
    pub assertions_rejected: u64,
    pub from_cache: bool,
}

/// Decompiles one or more target addresses in `arma3_x64.exe` via Kuna with live pure-C
/// `--assert` propagation (class fields from `analysis.db` + verified callees from
/// `canonical_signatures`), serving cache hits from `cache.kuna_cache`.
pub fn decompile_targets_cached(
    root: &Path,
    class_name: Option<&str>,
    target_addrs: &[u64],
) -> Result<HashMap<u64, KunaDecompiledFn>, crate::Error> {
    if target_addrs.is_empty() {
        return Ok(HashMap::new());
    }
    let install = require_kuna_for(root)?;
    let exe_path = paths::executable_for(root)?;
    let assertions = build_unit_assertions(root, class_name, target_addrs);

    let db_path = store::db_path_for(root);
    let mut results: HashMap<u64, KunaDecompiledFn> = HashMap::new();
    let mut missing: Vec<u64> = Vec::new();
    if let Ok(db) = rebyte_storage::Database::open_ro(&db_path) {
        for &va in target_addrs {
            if let Ok(Some(hit)) = db.kuna_cache().get(va, &assertions.sha256, &install.commit) {
                results.insert(
                    va,
                    KunaDecompiledFn {
                        address: va,
                        pseudo_c: hit.pseudo_c,
                        assertions_applied: hit.assertions_applied,
                        assertions_rejected: hit.assertions_rejected,
                        from_cache: true,
                    },
                );
            } else {
                missing.push(va);
            }
        }
    } else {
        missing.extend_from_slice(target_addrs);
    }

    if missing.is_empty() {
        return Ok(results);
    }

    let runner = SubprocessKunaRunner::new(install.clone(), paths::compile_tmp_dir_for(root));
    let batch = runner.decompile_pe64(&exe_path, &missing, Some(&assertions))?;
    let now = store::unix_now();
    let mut to_cache: Vec<KunaCacheRecord> = Vec::new();
    for out in batch.functions {
        if let Some(code) = out.code
            && !code.trim().is_empty()
        {
            let rec = KunaCacheRecord {
                address: out.address,
                assertion_hash: assertions.sha256.clone(),
                kuna_commit: install.commit.clone(),
                pseudo_c: code.clone(),
                assertions_applied: batch.assertions_applied,
                assertions_rejected: batch.assertions_rejected,
                updated_at: now,
            };
            to_cache.push(rec);
            results.insert(
                out.address,
                KunaDecompiledFn {
                    address: out.address,
                    pseudo_c: code,
                    assertions_applied: batch.assertions_applied,
                    assertions_rejected: batch.assertions_rejected,
                    from_cache: false,
                },
            );
        }
    }
    if !to_cache.is_empty() {
        let _ = store::write_db_at(&db_path, move |db| db.kuna_cache().upsert_batch(&to_cache));
    }
    Ok(results)
}

fn build_unit_assertions(
    root: &Path,
    class_name: Option<&str>,
    target_addrs: &[u64],
) -> KunaAssertions {
    let target_set: BTreeSet<u64> = target_addrs.iter().copied().collect();
    let mut fields = Vec::new();
    if let Some(cls) = class_name.filter(|c| !c.is_empty() && !c.starts_with("free_")) {
        let export_db = store::export_db_path_for(root);
        if let Ok(db) = rebyte_storage::Database::open_ro(&export_db)
            && let Ok(rows) = db.ghidra().extracted_fields_for_class(cls)
        {
            fields = rows;
        }
    }
    let mut callee_vas = BTreeSet::new();
    if let Ok(graph) = callees() {
        for &va in target_addrs {
            if let Some(next) = graph.get(&va) {
                for &c in next {
                    if !target_set.contains(&c) {
                        callee_vas.insert(c);
                    }
                }
            }
        }
    }
    let fn_meta = ghidra_functions().ok();
    let mut callee_protos = Vec::new();
    for va in callee_vas.into_iter().take(48) {
        let Some(vc) = lookup_verified_callee(va) else {
            continue;
        };
        let exact_bytes = fn_meta
            .as_ref()
            .and_then(|m| m.get(&va))
            .map(|r| r.bytes)
            .unwrap_or(vc.size);
        if exact_bytes == 0 {
            continue;
        }
        callee_protos.push(KunaCalleeProto {
            address: va,
            bytes: exact_bytes,
            cpp_signature: vc.cpp_signature,
            comment_hint: format_name_comment(va),
        });
    }
    build_assertions(&KunaAssertionInput {
        class_name: class_name.map(str::to_string),
        target_addrs: target_addrs.to_vec(),
        fields,
        callee_protos,
    })
}
