//! Conversion between in-memory [`Report`] summaries and database [`rebyte_storage::VerdictRecord`] rows.

use std::collections::{BTreeMap, HashMap};

use sha2::{Digest, Sha256};

use super::cache_key::{checker_digest, digest_signature};
use super::report::{Divergence, Report};
use crate::engines::binary::call_sites::CallSites;
use crate::engines::binary::recomp_link::LinkedRecomp;
use crate::engines::binary::signature::Signature;

/// A verdict's cache key: the checker, the address, the parameters, the linked code,
/// any recovered indirect call-site signatures, and resolved function/callee signatures.
#[allow(clippy::too_many_arguments)]
pub fn fingerprint(
    linked: &LinkedRecomp,
    call_sites: &CallSites,
    own: Option<&Signature>,
    signatures: &HashMap<u64, Signature>,
    address: u64,
    size: usize,
    runs: u64,
    min_runs: u64,
    min_coverage: f64,
) -> String {
    fingerprint_with_strict(
        linked,
        call_sites,
        own,
        signatures,
        address,
        size,
        runs,
        min_runs,
        min_coverage,
        false,
    )
}

/// Like [`fingerprint`], incorporating a strict-float domain separator when `strict_float` is
/// `true` so bit-exact IEEE-754 audit verdicts never collide with standard cached verdicts.
#[allow(clippy::too_many_arguments)]
pub fn fingerprint_with_strict(
    linked: &LinkedRecomp,
    call_sites: &CallSites,
    own: Option<&Signature>,
    signatures: &HashMap<u64, Signature>,
    address: u64,
    size: usize,
    runs: u64,
    min_runs: u64,
    min_coverage: f64,
    strict_float: bool,
) -> String {
    let mut digest = Sha256::new();
    digest.update(checker_digest());
    digest.update(format!(
        "{address:#x} {size} {runs} {min_runs} {min_coverage} {:#x}",
        linked.entry
    ));
    let mut blobs: Vec<&(u64, Vec<u8>)> = linked.blobs.iter().collect();
    blobs.sort_by_key(|(base, _)| *base);
    for (base, blob) in blobs {
        digest.update(format!("{base:#x}"));
        digest.update(blob);
    }
    call_sites.digest_into(&mut digest);
    match own {
        Some(sig) => {
            digest.update([1u8]);
            digest_signature(&mut digest, sig);
        }
        None => digest.update([0u8]),
    }
    let mut sorted_sigs: Vec<(u64, &Signature)> =
        signatures.iter().map(|(&va, sig)| (va, sig)).collect();
    sorted_sigs.sort_unstable_by_key(|(va, _)| *va);
    digest.update((sorted_sigs.len() as u64).to_le_bytes());
    for (va, sig) in sorted_sigs {
        digest.update(va.to_le_bytes());
        digest_signature(&mut digest, sig);
    }
    if strict_float {
        digest.update(b"strict-float-v1");
    }
    digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(super) fn report_from_verdict_record(rec: rebyte_storage::VerdictRecord) -> Report {
    let divergence = rec
        .divergence_json
        .as_deref()
        .and_then(|raw| serde_json::from_str::<Divergence>(raw).ok());
    Report {
        verdict: rec.verdict,
        seed: rec.seed,
        detail: rec.detail,
        runs: rec.runs as usize,
        skipped: rec.skipped as usize,
        coverage: rec.coverage,
        missed: rec.missed,
        missed_total: rec.missed_total as usize,
        statuses: rec
            .statuses
            .into_iter()
            .map(|(k, v)| (k, v as usize))
            .collect(),
        stopped: rec.stopped,
        seconds: rec.seconds,
        signature: rec.signature,
        cached: true,
        divergence,
    }
}

pub(super) fn verdict_record_from_report(
    fp: &str,
    address: u64,
    report: &Report,
) -> rebyte_storage::VerdictRecord {
    let statuses: BTreeMap<String, u64> = report
        .statuses
        .iter()
        .map(|(k, &v)| (k.clone(), v as u64))
        .collect();
    let divergence_json = report
        .divergence
        .as_ref()
        .and_then(|d| serde_json::to_string(d).ok());
    rebyte_storage::VerdictRecord {
        fingerprint: fp.to_string(),
        address,
        checker_digest: rebyte_core::workspace::hex_bytes(checker_digest()),
        verdict: report.verdict.clone(),
        seed: report.seed,
        runs: report.runs as u64,
        skipped: report.skipped as u64,
        coverage: report.coverage,
        missed_total: report.missed_total as u64,
        stopped: report.stopped.clone(),
        seconds: report.seconds,
        signature: report.signature.clone(),
        detail: report.detail.clone(),
        missed: report.missed.clone(),
        statuses,
        divergence_json,
        created_at: rebyte_core::db_access::unix_now(),
    }
}
