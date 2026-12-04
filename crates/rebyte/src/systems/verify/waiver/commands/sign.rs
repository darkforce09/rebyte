//! Implements `waive sign`: verifies unreached instructions, writes a signed waiver, and settles.

use std::collections::HashSet;

use super::super::ledger::{
    WaiverCheck, WaiverEntry, check_signed_waiver, format_addr_list, load_ledger, sanitize_field,
    save_ledger, unit_key, utc_today,
};
use super::{resolve_single_unit, row_compile_spec};
use crate::engines::binary::{disasm, orig_image::OrigImage};
use crate::systems::verify::{command as verify, library_check, unit_check};
use rebyte_core::number_text::parse_hex;
use rebyte_core::{CoreContext, FunctionState, workspace as paths};

/// Options for signing a waiver on one function.
pub struct SignOptions<'a> {
    pub name: &'a str,
    pub address: u64,
    pub reason: &'a str,
    pub signer: Option<&'a str>,
    pub instructions: &'a [u64],
    pub no_update: bool,
}

/// Checks unwaived coverage for the target function, records a signed waiver in the operation log
/// and the unit, and optionally settles `review -> equivalent`.
pub fn sign_cmd(opts: &SignOptions<'_>) -> Result<i32, crate::Error> {
    let reason = sanitize_field(opts.reason);
    if reason.len() < 5 {
        return Err(crate::Error::Service(
            "waiver --reason must be a descriptive explanation (at least 5 characters)".to_string(),
        ));
    }
    let signer = opts
        .signer
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(paths::owner);
    if signer.is_empty() {
        return Err(crate::Error::Service(
            "waiver signer unknown: pass --signer <NAME> or set owner in .rebyte/config/config.json"
                .to_string(),
        ));
    }

    let root = paths::root()?;
    let ctx = CoreContext::for_root(&root);
    let mut unit = resolve_single_unit(opts.name, opts.address)?;
    let row_snapshot = unit
        .row(opts.address)
        .ok_or_else(|| {
            crate::Error::Service(format!("{:#x} is not in {}", opts.address, unit_key(&unit)))
        })?
        .clone();
    if row_snapshot.source.is_empty() {
        return Err(crate::Error::Service(format!(
            "{:#x} in {} has no reconstructed source",
            opts.address,
            unit_key(&unit)
        )));
    }

    // Check against orig first, temporarily ignoring any prior row waiver so we inspect true
    // unwaived coverage after coverage search. Compile once and reuse the computed report below.
    let mut probe_unit = unit.clone();
    if let Some(r) = probe_unit.row_mut(opts.address) {
        r.waiver.clear();
    }
    let result = if row_snapshot
        .source
        .starts_with(library_check::MSVC_SOURCE_PREFIX)
    {
        let mut probe_row = row_snapshot.clone();
        probe_row.waiver.clear();
        library_check::verify_msvc_row(&probe_row)?
    } else {
        let (src_path, flags, obj_name) = row_compile_spec(
            &root,
            &probe_unit,
            &row_snapshot.source,
            &row_snapshot.flags,
        );
        let coff = match unit_check::compile_object_with_flags(
            &probe_unit,
            &src_path,
            &[],
            &flags,
            obj_name.as_deref(),
        )? {
            Ok(coff) => coff,
            Err(text) => {
                return Err(crate::Error::Service(format!(
                    "cannot waive {:#x} in {}: verdict is `no-build`\n{text}",
                    opts.address,
                    unit_key(&unit),
                )));
            }
        };
        let mut results =
            unit_check::judge_coff(&coff, &probe_unit, Some(&[opts.address]), unit_check::RUNS)?;
        results.remove(&opts.address).ok_or_else(|| {
            crate::Error::Service(format!(
                "the judge returned no verdict for {:#x}",
                opts.address
            ))
        })?
    };
    if result.timed_out() {
        return Err(crate::Error::Service(format!(
            "{:#x} timed out during verification; raise --seconds before waiving",
            opts.address
        )));
    }
    if matches!(result.verdict.as_str(), "identical" | "equivalent") {
        rebyte_core::job_context::emit_stdout(format!(
            "{:#x} in {} already passes as {} with full coverage — no waiver needed (run `rebyte verify {} --update`)",
            opts.address,
            unit_key(&unit),
            result.verdict,
            unit.stem
        ));
        return Ok(0);
    }
    if result.verdict != "not-covered" {
        return Err(crate::Error::Service(format!(
            "cannot waive {:#x} in {}: verdict is `{}` (must be `not-covered`)",
            opts.address,
            unit_key(&unit),
            result.verdict
        )));
    }
    let report = result.report.as_ref().ok_or_else(|| {
        crate::Error::Service(format!("missing emulator report for {:#x}", opts.address))
    })?;
    if report.missed.is_empty() {
        return Err(crate::Error::Service(format!(
            "cannot waive {:#x}: no missed instructions (verdict is `not-covered` due to insufficient Ok runs: {})",
            opts.address, report.runs
        )));
    }
    if report.missed_total > report.missed.len() {
        return Err(crate::Error::Service(format!(
            "cannot waive {:#x}: {} instructions missed (truncated at {}); improve seeding first",
            opts.address,
            report.missed_total,
            report.missed.len()
        )));
    }

    let missed: Vec<u64> = report.missed.iter().filter_map(|s| parse_hex(s)).collect();
    if missed.len() != report.missed.len() {
        return Err(crate::Error::Service(format!(
            "cannot waive {:#x}: report contains unparseable missed instruction addresses",
            opts.address
        )));
    }
    let missed_set: HashSet<u64> = missed.iter().copied().collect();

    let orig = OrigImage::load_cached(&paths::executable()?)?;
    let valid_starts: HashSet<u64> =
        disasm::starts(&orig, row_snapshot.address, row_snapshot.bytes as usize)?
            .into_iter()
            .map(|off| row_snapshot.address + off)
            .collect();

    let waived_addrs: Vec<u64> = if opts.instructions.is_empty() {
        missed.clone()
    } else {
        let mut custom = opts.instructions.to_vec();
        custom.sort_unstable();
        custom.dedup();
        for &a in &custom {
            if !valid_starts.contains(&a) {
                return Err(crate::Error::Service(format!(
                    "waiver instruction {a:#x} is not an instruction start in {:#x} ({} B)",
                    row_snapshot.address, row_snapshot.bytes
                )));
            }
        }
        let custom_set: HashSet<u64> = custom.iter().copied().collect();
        if !missed_set.is_subset(&custom_set) {
            let uncovered: Vec<String> = missed
                .iter()
                .filter(|a| !custom_set.contains(a))
                .map(|a| format!("{a:#x}"))
                .collect();
            return Err(crate::Error::Service(format!(
                "--instructions does not cover missed addresses: {}",
                uncovered.join(", ")
            )));
        }
        custom
    };

    let ukey = unit_key(&unit);
    let mut entries = load_ledger(&root)?;
    entries.retain(|e| !(e.address == opts.address && e.unit == ukey));
    entries.push(WaiverEntry {
        address: opts.address,
        unit: ukey.clone(),
        instructions: waived_addrs.clone(),
        signer: signer.clone(),
        date: utc_today(),
        reason: reason.clone(),
    });
    save_ledger(&root, &entries)?;

    let waiver_cell = format_addr_list(&waived_addrs);
    if let Some(row) = unit.row_mut(opts.address) {
        row.waiver = waived_addrs.clone();
    }
    rebyte_core::units::save_unit(&unit, &ctx)?;

    let mut settled = false;
    if !opts.no_update {
        let verified_verdict = match check_signed_waiver(
            &root,
            &ukey,
            row_snapshot.address,
            row_snapshot.bytes,
            &waived_addrs,
            report,
        )? {
            WaiverCheck::Signed { .. } => "equivalent",
            _ => result.verdict.as_str(),
        };
        if let Some(row) = unit.row_mut(opts.address)
            && verify::settle(
                row.state.as_str(),
                verified_verdict,
                result.timed_out(),
                false,
            ) == verify::Settle::Accept("equivalent")
        {
            row.state = FunctionState::Equivalent;
            rebyte_core::units::save_unit(&unit, &ctx)?;
            settled = true;
        }
    }
    rebyte_core::db_access::record_dirty_units(&root)?;

    rebyte_core::job_context::emit_stdout(format!(
        "signed waiver for {} {:#x}: {} instruction(s) ({waiver_cell}) by {signer}",
        ukey,
        opts.address,
        waived_addrs.len()
    ));
    rebyte_core::job_context::emit_stdout(format!("  reason: {reason}"));
    if settled {
        rebyte_core::job_context::emit_stdout("  state:  review -> equivalent (verified)");
    } else if opts.no_update {
        rebyte_core::job_context::emit_stdout(format!(
            "  next:   run `rebyte verify {} --update` to apply the signed waiver",
            unit.stem
        ));
    }
    Ok(0)
}
