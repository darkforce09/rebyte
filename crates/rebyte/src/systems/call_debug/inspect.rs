//! Read-only SQLite inspection queries (`stats`, `unit`, `fn`, `verdict`, `claims`, `waivers`,
//! `worktrees`, `similar`) powering `rebyte inspect`.

use rebyte_core::job_context::emit_stdout;
use rebyte_core::{db_access as store, number_text::commas, units as recipe, workspace as paths};
use rebyte_storage::format_hex_addr;

use crate::Error;
use crate::engines::llm::example_retrieval as embeddings;

fn emit_json(value: &impl serde::Serialize) {
    emit_stdout(serde_json::to_string_pretty(value).unwrap_or_default());
}

/// `rebyte inspect stats`: summary counts of units, functions, calls, verdicts, and embeddings.
pub fn inspect_stats(json: bool) -> Result<i32, Error> {
    let root = paths::root()?;
    let (db, wt) = store::open_ro_fresh(&root)?;
    let (units, functions) = db.units().count_units_and_functions(&wt)?;
    let states = db.units().function_state_summary(&wt)?;
    let calls = db.calls().count()?;
    let verdicts = db.verdicts().count()?;
    let claims = db.claims().list(&wt)?.len();
    let waivers = db.waivers().list(&wt)?.len();
    let worktrees = db.worktrees().list()?.len();
    let emb_model = db
        .meta()
        .get(embeddings::META_EMBEDDING_MODEL)?
        .unwrap_or_default();
    let emb_dim = db.embeddings().dim()?;
    let embeddings_count = if emb_model.is_empty() {
        0
    } else {
        db.embeddings().count(Some(&emb_model), Some(emb_dim))?
    };

    if json {
        let payload = serde_json::json!({
            "worktree": wt,
            "units": units,
            "functions": functions,
            "states": states,
            "calls": calls,
            "verdicts": verdicts,
            "claims": claims,
            "waivers": waivers,
            "worktrees": worktrees,
            "embedding_model": emb_model,
            "embedding_dim": emb_dim,
            "embeddings": embeddings_count,
        });
        emit_json(&payload);
        return Ok(0);
    }

    emit_stdout(format!("worktree:   {wt}"));
    emit_stdout(format!("units:      {}", commas(units)));
    emit_stdout(format!("functions:  {}", commas(functions)));
    for s in &states {
        emit_stdout(format!(
            "  {:12} {:>8} fns  {:>10} B",
            s.state,
            commas(s.functions),
            commas(s.bytes)
        ));
    }
    emit_stdout(format!("calls:      {}", commas(calls)));
    emit_stdout(format!("verdicts:   {}", commas(verdicts)));
    emit_stdout(format!("claims:     {claims}"));
    emit_stdout(format!("waivers:    {waivers}"));
    emit_stdout(format!("worktrees:  {worktrees}"));
    emit_stdout(format!(
        "embeddings: {} (model={}, dim={emb_dim})",
        commas(embeddings_count),
        if emb_model.is_empty() {
            "-"
        } else {
            &emb_model
        }
    ));
    Ok(0)
}

/// `rebyte inspect unit`: prints one unit or area's rows from `rebyte.db`.
pub fn inspect_unit(name: &str, json: bool) -> Result<i32, Error> {
    let units = recipe::find(name)?;
    if units.is_empty() {
        return Err(Error::Service(format!("no area or class named `{name}`")));
    }
    if json {
        let items: Vec<_> = units
            .iter()
            .map(|u| {
                serde_json::json!({
                    "area": u.area,
                    "stem": u.stem,
                    "class": u.name,
                    "functions": u.rows.iter().map(|r| serde_json::json!({
                        "address": format_hex_addr(r.address),
                        "bytes": r.bytes,
                        "state": r.state.as_str(),
                        "source": r.source,
                        "symbol": r.symbol,
                        "flags": r.flags,
                        "waiver": r.waiver.iter().map(|a| format_hex_addr(*a)).collect::<Vec<_>>(),
                    })).collect::<Vec<_>>(),
                })
            })
            .collect();
        emit_json(&items);
        return Ok(0);
    }
    for u in &units {
        emit_stdout(format!(
            "=== {}/{} (class: {}, {} functions) ===",
            u.area,
            u.stem,
            u.name,
            u.rows.len()
        ));
        for r in &u.rows {
            emit_stdout(format!(
                "  {:#x}  {:>6} B  {:11}  {} {}",
                r.address,
                r.bytes,
                r.state.as_str(),
                r.source,
                r.symbol
            ));
        }
    }
    Ok(0)
}

/// `rebyte inspect fn`: inspects one function across `rebyte.db` and `ghidra.db`.
pub fn inspect_fn(address: u64, json: bool) -> Result<i32, Error> {
    let root = paths::root()?;
    let (db, wt) = store::open_ro_fresh(&root)?;
    let found = db.units().find_function(&wt, address)?;
    let calls = db.calls().list(None, Some(address), Some(10))?;
    let verdicts = db.verdicts().list_by_address(address)?;
    let (export_info, callees) = match store::open_ghidra_ro(&root) {
        Ok(edb) => (
            edb.ghidra().function(address).ok().flatten(),
            edb.ghidra().callees(address).ok().unwrap_or_default(),
        ),
        Err(_) => (None, Vec::new()),
    };

    if json {
        let payload = serde_json::json!({
            "address": format_hex_addr(address),
            "worktree": wt,
            "recipe": found.as_ref().map(|(area, stem, row)| serde_json::json!({
                "area": area,
                "stem": stem,
                "bytes": row.bytes,
                "state": row.state.as_str(),
                "source": row.source,
                "symbol": row.symbol,
                "flags": row.flags,
                "waiver": row.waiver.iter().map(|a| format_hex_addr(*a)).collect::<Vec<_>>(),
            })),
            "export": export_info.as_ref().map(|e| serde_json::json!({
                "name": e.name,
                "bytes": e.bytes,
                "owner": e.owner,
                "attribution": e.attribution,
                "file": e.file,
                "callers_count": e.callers_count,
                "callees": callees.iter().map(|a| format_hex_addr(*a)).collect::<Vec<_>>(),
            })),
            "verdicts_cached": verdicts.len(),
            "recent_calls": calls.len(),
        });
        emit_json(&payload);
        return Ok(0);
    }

    emit_stdout(format!("address:  {address:#x}"));
    match found {
        Some((area, stem, row)) => {
            emit_stdout(format!("unit:     {area}/{stem}"));
            emit_stdout(format!(
                "state:    {} ({} B)",
                row.state.as_str(),
                row.bytes
            ));
            if !row.source.is_empty() {
                emit_stdout(format!("source:   {}", row.source));
            }
            if !row.symbol.is_empty() {
                emit_stdout(format!("symbol:   {}", row.symbol));
            }
            if !row.flags.is_empty() {
                emit_stdout(format!("flags:    {}", row.flags));
            }
            if !row.waiver.is_empty() {
                let ws: Vec<String> = row.waiver.iter().map(|a| format_hex_addr(*a)).collect();
                emit_stdout(format!("waiver:   {}", ws.join(", ")));
            }
        }
        None => emit_stdout(format!("unit:     (not in worktree `{wt}`)")),
    }
    if let Some(exp) = export_info {
        emit_stdout(format!(
            "export:   {} (owner={}, file={}, callers={}, callees={})",
            exp.name,
            exp.owner,
            exp.file,
            exp.callers_count,
            callees.len()
        ));
    }
    emit_stdout(format!(
        "cached verdicts: {} | recent calls: {}",
        verdicts.len(),
        calls.len()
    ));
    Ok(0)
}

/// `rebyte inspect verdict`: lists cached emulator verdicts for `address`.
pub fn inspect_verdict(address: u64, json: bool) -> Result<i32, Error> {
    let root = paths::root()?;
    let (db, _) = store::open_ro_fresh(&root)?;
    let rows = db.verdicts().list_by_address(address)?;
    if json {
        let items: Vec<_> = rows
            .iter()
            .map(|v| {
                serde_json::json!({
                    "fingerprint": v.fingerprint,
                    "address": format_hex_addr(v.address),
                    "verdict": v.verdict,
                    "runs": v.runs,
                    "skipped": v.skipped,
                    "coverage": v.coverage,
                    "missed_total": v.missed_total,
                    "stopped": v.stopped,
                    "seconds": v.seconds,
                    "detail": v.detail,
                })
            })
            .collect();
        emit_json(&items);
        return Ok(0);
    }
    if rows.is_empty() {
        emit_stdout(format!("no cached verdicts for {address:#x}"));
        return Ok(0);
    }
    for v in &rows {
        emit_stdout(format!(
            "{}  {:11}  runs={} skipped={} cov={:.3} missed={} ({:.2}s) {}",
            &v.fingerprint[..12.min(v.fingerprint.len())],
            v.verdict,
            v.runs,
            v.skipped,
            v.coverage,
            v.missed_total,
            v.seconds,
            v.stopped,
        ));
    }
    Ok(0)
}

/// `rebyte inspect claims`: lists contributor claims from `rebyte.db`.
pub fn inspect_claims(json: bool) -> Result<i32, Error> {
    let root = paths::root()?;
    let (db, wt) = store::open_ro_fresh(&root)?;
    let claims = db.claims().list(&wt)?;
    if json {
        let payload = serde_json::json!({
            "worktree": wt,
            "claims": claims,
        });
        emit_json(&payload);
        return Ok(0);
    }
    emit_stdout(format!("claims ({} rows in `{wt}`):", claims.len()));
    for c in &claims {
        emit_stdout(format!(
            "  {:10} {:18} [{}, {}) {:9} {}",
            c.owner, c.area, c.min_bytes, c.max_bytes, c.status, c.note
        ));
    }
    Ok(0)
}

/// `rebyte inspect waivers`: lists signed waivers from `rebyte.db`.
pub fn inspect_waivers(json: bool) -> Result<i32, Error> {
    let root = paths::root()?;
    let (db, wt) = store::open_ro_fresh(&root)?;
    let waivers = db.waivers().list(&wt)?;
    if json {
        let items: Vec<_> = waivers
            .iter()
            .map(|w| {
                serde_json::json!({
                    "address": format_hex_addr(w.address),
                    "unit": w.unit,
                    "instructions": w.instructions.iter().map(|a| format_hex_addr(*a)).collect::<Vec<_>>(),
                    "signer": w.signer,
                    "date": w.date,
                    "reason": w.reason,
                })
            })
            .collect();
        emit_json(&items);
        return Ok(0);
    }
    if waivers.is_empty() {
        emit_stdout(format!("no signed waivers in `{wt}`"));
        return Ok(0);
    }
    for w in &waivers {
        let insns: Vec<String> = w.instructions.iter().map(|a| format_hex_addr(*a)).collect();
        emit_stdout(format!(
            "  {:#x}  {:28}  {}  [{} {}]  {}",
            w.address,
            w.unit,
            insns.join(","),
            w.signer,
            w.date,
            w.reason
        ));
    }
    Ok(0)
}

/// `rebyte inspect worktrees`: lists registered worktrees in `rebyte.db`.
pub fn inspect_worktrees(json: bool) -> Result<i32, Error> {
    let root = paths::root()?;
    let (db, _) = store::open_ro_fresh(&root)?;
    let rows = db.worktrees().list()?;
    if json {
        emit_json(&rows);
        return Ok(0);
    }
    for w in &rows {
        emit_stdout(format!("  {:16} {}", w.worktree, w.checkout_path));
    }
    Ok(0)
}

/// `rebyte inspect similar`: prints top similar verified functions for `address`.
pub fn inspect_similar(address: u64, compare_ranking: bool, json: bool) -> Result<i32, Error> {
    let root = paths::root()?;
    embeddings::inspect_similar_cmd(&root, address, compare_ranking, json)?;
    Ok(0)
}
