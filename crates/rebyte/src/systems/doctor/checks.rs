//! Individual diagnostic probes for `rebyte doctor` and Law 2 stale-review reconciliation.

use std::collections::BTreeSet;
use std::path::Path;

use rebyte_core::config::load_workstation;
use rebyte_core::daemon_ipc::daemon_files::current_exe_build_id;
use rebyte_core::daemon_ipc::{ClientMsg, ServerMsg, client};
use rebyte_core::{db_access as store, workspace as paths};
use rebyte_storage::Database;
use serde::Serialize;

use crate::engines::kuna;
use crate::systems::verify::command::{VerifyOptions, run as run_verify};

/// Outcome severity of one `rebyte doctor` probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckStatus {
    Ok,
    Warn,
    Fail,
}

/// Result of one named diagnostic probe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckResult {
    pub name: String,
    pub status: CheckStatus,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

/// Aggregated result of `rebyte doctor`.
#[derive(Debug, Clone, Serialize)]
pub struct DoctorReport {
    pub repo_root: String,
    pub ok: bool,
    pub checks: Vec<CheckResult>,
    pub stale_review_count: usize,
    pub stale_review_units: Vec<String>,
    pub low_run_review_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix_stale_summary: Option<String>,
}

/// Runs all diagnostic checks against `root` without mutating any repository or database files.
pub fn run_checks(root: &Path) -> Result<DoctorReport, crate::Error> {
    let mut checks = Vec::with_capacity(6);
    checks.push(check_kuna(root));
    checks.push(check_msvc(root));
    checks.push(check_databases(root));
    checks.push(check_daemon(root));
    checks.push(check_workspace(root));
    let (stale_check, stale_count, stale_units, low_run_count) = check_stale_reviews(root);
    checks.push(stale_check);

    let ok = checks.iter().all(|c| c.status != CheckStatus::Fail);
    Ok(DoctorReport {
        repo_root: root.display().to_string(),
        ok,
        checks,
        stale_review_count: stale_count,
        stale_review_units: stale_units,
        low_run_review_count: low_run_count,
        fix_stale_summary: None,
    })
}

fn check_kuna(root: &Path) -> CheckResult {
    match kuna::require_kuna_for(root) {
        Ok(install) => CheckResult {
            name: "kuna".to_string(),
            status: CheckStatus::Ok,
            detail: format!(
                "mandatory Kuna {} staged at {}",
                install.commit,
                install.bin.display()
            ),
            hint: None,
        },
        Err(err) => CheckResult {
            name: "kuna".to_string(),
            status: CheckStatus::Fail,
            detail: err.to_string(),
            hint: Some(format!(
                "run `rebyte setup` (or `rebyte setup --kuna-src <PATH>`) to build and stage Kuna {}",
                kuna::KUNA_COMMIT
            )),
        },
    }
}

fn check_msvc(root: &Path) -> CheckResult {
    let toolset = crate::engines::msvc::toolset_for(root);
    let cl_path = crate::engines::msvc::compiler_bin_for(root).join("cl.exe");
    if cl_path.is_file() {
        let extra = if cfg!(windows) {
            "native Windows".to_string()
        } else {
            let wine_dir = paths::wine_dir_for(root);
            let shards = crate::engines::msvc::wine_shard_count();
            if wine_dir.is_dir() {
                format!("Wine managed ({shards} shards)")
            } else {
                format!("system Wine ({shards} shards)")
            }
        };
        CheckResult {
            name: "msvc".to_string(),
            status: CheckStatus::Ok,
            detail: format!(
                "pinned MSVC {toolset} cl.exe at {} ({extra})",
                cl_path.display()
            ),
            hint: None,
        }
    } else {
        CheckResult {
            name: "msvc".to_string(),
            status: CheckStatus::Fail,
            detail: format!(
                "pinned MSVC {toolset} cl.exe not found at {}",
                cl_path.display()
            ),
            hint: Some("run `rebyte setup --accept-msvc-license`".to_string()),
        }
    }
}

fn check_databases(root: &Path) -> CheckResult {
    let state_path = paths::state_db_path_for(root);
    let analysis_path = paths::analysis_db_path_for(root);
    let legacy_ghidra = paths::export_db_path_for(root);
    let telem_path = paths::telemetry_db_path_for(root);
    let cache_path = paths::cache_db_path_for(root);

    let has_analysis = analysis_path.is_file() || legacy_ghidra.is_file();
    if !state_path.is_file() {
        return CheckResult {
            name: "databases".to_string(),
            status: CheckStatus::Fail,
            detail: format!("missing state database at {}", state_path.display()),
            hint: Some("run `rebyte status` or `rebyte setup` to initialize state.db".to_string()),
        };
    }
    if !has_analysis {
        return CheckResult {
            name: "databases".to_string(),
            status: CheckStatus::Fail,
            detail: format!("missing analysis database at {}", analysis_path.display()),
            hint: Some("run `rebyte setup` to build analysis.db".to_string()),
        };
    }

    match Database::open_ro(&state_path) {
        Ok(db) => {
            let hist_v = db.meta().history_schema_version().unwrap_or(0);
            let reb_v = db.meta().rebuildable_schema_version().unwrap_or(0);
            let kuna_cached = db.kuna_cache().count().unwrap_or(0);
            let canon_sigs = db.canonical_signatures().count().unwrap_or(0);
            let calls = db.calls().count().unwrap_or(0);
            let detail = format!(
                "4-DB split ok (state={}, analysis={}, telemetry=v{hist_v} [{calls} calls], cache=v{reb_v} [{kuna_cached} kuna, {canon_sigs} sigs])",
                state_path.is_file(),
                has_analysis,
            );
            let status = if telem_path.is_file() && cache_path.is_file() {
                CheckStatus::Ok
            } else {
                CheckStatus::Warn
            };
            CheckResult {
                name: "databases".to_string(),
                status,
                detail,
                hint: None,
            }
        }
        Err(err) => CheckResult {
            name: "databases".to_string(),
            status: CheckStatus::Fail,
            detail: format!("failed to open 4-DB split: {err}"),
            hint: Some("check binary version matches telemetry/state schema".to_string()),
        },
    }
}

fn check_daemon(root: &Path) -> CheckResult {
    let wt = store::worktree_for(root);
    let root_owned = root.to_path_buf();
    let local_build = current_exe_build_id().unwrap_or_default();
    let ping = client::block_on_client(async move {
        let Some(mut conn) = client::connect_existing(&root_owned, &wt).await? else {
            return Ok(None);
        };
        conn.writer.write_msg(&ClientMsg::Ping).await?;
        let pong = conn.reader.read_msg::<ServerMsg>().await?;
        Ok(Some((conn.welcome.build_id, pong)))
    });
    match ping {
        Ok(Some((
            daemon_build,
            Some(ServerMsg::Pong {
                app_pid,
                running,
                queued,
                ..
            }),
        ))) => {
            let short_d = &daemon_build[..12.min(daemon_build.len())];
            if !local_build.is_empty() && daemon_build != local_build {
                let short_l = &local_build[..12.min(local_build.len())];
                CheckResult {
                    name: "daemon".to_string(),
                    status: CheckStatus::Warn,
                    detail: format!(
                        "running pid={app_pid} build={short_d} differs from current binary {short_l} (running={running}, queued={queued})"
                    ),
                    hint: Some(
                        "run `rebyte daemon stop` so the next command starts the new build"
                            .to_string(),
                    ),
                }
            } else {
                CheckResult {
                    name: "daemon".to_string(),
                    status: CheckStatus::Ok,
                    detail: format!(
                        "running pid={app_pid} build={short_d} (running={running}, queued={queued})"
                    ),
                    hint: None,
                }
            }
        }
        Ok(_) => CheckResult {
            name: "daemon".to_string(),
            status: CheckStatus::Ok,
            detail: "not running (will auto-start on demand)".to_string(),
            hint: None,
        },
        Err(err) => CheckResult {
            name: "daemon".to_string(),
            status: CheckStatus::Warn,
            detail: format!("IPC probe error: {err}"),
            hint: Some("run `rebyte daemon stop` if a stale socket/lock exists".to_string()),
        },
    }
}

fn check_workspace(root: &Path) -> CheckResult {
    let cfg = match load_workstation(root) {
        Ok(c) => c,
        Err(err) => {
            return CheckResult {
                name: "workspace".to_string(),
                status: CheckStatus::Fail,
                detail: format!("invalid workstation config: {err}"),
                hint: Some("run `rebyte setup` to repair .rebyte/config/config.json".to_string()),
            };
        }
    };
    let owner = cfg.owner.as_deref().unwrap_or("(unset)");
    let exe_ok = cfg
        .executable
        .as_deref()
        .is_some_and(|p| Path::new(p).is_file());
    let exp_ok = cfg.export.as_deref().is_some_and(|p| Path::new(p).is_dir());
    let kuna_cache = paths::kuna_cache_dir_for(root);
    let status = if exe_ok && exp_ok {
        CheckStatus::Ok
    } else {
        CheckStatus::Warn
    };
    let hint = if status == CheckStatus::Warn {
        Some("run `rebyte setup` to configure executable and Ghidra export paths".to_string())
    } else {
        None
    };
    CheckResult {
        name: "workspace".to_string(),
        status,
        detail: format!(
            "owner={owner}, exe_ok={exe_ok}, export_ok={exp_ok}, kuna_cache={}",
            kuna_cache.display()
        ),
        hint,
    }
}

fn check_stale_reviews(root: &Path) -> (CheckResult, usize, Vec<String>, usize) {
    let state_path = paths::state_db_path_for(root);
    let wt = store::worktree_for(root);
    let Ok(db) = Database::open_ro(&state_path) else {
        return (
            CheckResult {
                name: "stale_reviews".to_string(),
                status: CheckStatus::Warn,
                detail: "skipped (state/cache db unavailable)".to_string(),
                hint: None,
            },
            0,
            Vec::new(),
            0,
        );
    };
    let rows = match db.verdicts().list_stale_reviews(&wt) {
        Ok(r) => r,
        Err(err) => {
            return (
                CheckResult {
                    name: "stale_reviews".to_string(),
                    status: CheckStatus::Warn,
                    detail: format!("query error: {err}"),
                    hint: None,
                },
                0,
                Vec::new(),
                0,
            );
        }
    };
    let low_runs = db
        .verdicts()
        .list_low_run_reviews(&wt, rebyte_storage::MIN_PROMOTABLE_RUNS)
        .unwrap_or_default();
    let low_run_count = low_runs.len();
    let low_run_note = if low_run_count == 0 {
        String::new()
    } else {
        format!(
            " ({low_run_count} low-run review row(s) at coverage=1.0 with <{} valid runs)",
            rebyte_storage::MIN_PROMOTABLE_RUNS
        )
    };
    if rows.is_empty() {
        return (
            CheckResult {
                name: "stale_reviews".to_string(),
                status: CheckStatus::Ok,
                detail: format!("0 stale review rows eligible for promotion{low_run_note}"),
                hint: None,
            },
            0,
            Vec::new(),
            low_run_count,
        );
    }
    let unit_names: BTreeSet<String> = rows.iter().map(|r| r.stem.clone()).collect();
    let sample: Vec<String> = rows
        .iter()
        .take(5)
        .map(|r| {
            format!(
                "{:#x} ({}/{}: {}, {} runs)",
                r.address, r.area, r.stem, r.verdict, r.runs
            )
        })
        .collect();
    let units: Vec<String> = unit_names.into_iter().collect();
    let count = rows.len();
    (
        CheckResult {
            name: "stale_reviews".to_string(),
            status: CheckStatus::Warn,
            detail: format!(
                "{count} stale review row(s) across {} unit(s): {}{low_run_note}",
                units.len(),
                sample.join(", ")
            ),
            hint: Some(
                "run `rebyte doctor --fix-stale` to re-verify and promote via signed verdicts"
                    .to_string(),
            ),
        },
        count,
        units,
        low_run_count,
    )
}

/// Re-verifies units with stale `review` rows via `rebyte verify --update` (Law 2: only the
/// checker transitions states in the signed operation log).
pub(super) fn reconcile_stale_reviews(units: &[String]) -> Result<String, crate::Error> {
    let opts = VerifyOptions {
        jobs: 4,
        update: true,
        ..VerifyOptions::default()
    };
    let exit_code = run_verify(units, &opts)?;
    Ok(format!(
        "re-verified {} unit(s) with `--update` (exit={exit_code})",
        units.len()
    ))
}
