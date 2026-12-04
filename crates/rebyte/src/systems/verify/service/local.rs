//! Local [`Verifier`] implementation delegating directly to MSVC compilation and local
//! differential emulation in [`crate::systems::verify::unit_check`].

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::{Verifier, VerifyCacheHit, VerifyRequest, VerifyResponse};
use crate::engines::binary::object_file::ObjectFile;
use crate::systems::verify::emulation_check;
use crate::systems::verify::unit_check::{
    self as judge, FunctionCheck, RetainedObj, SiblingCheckResult,
};
use rebyte_core::units as recipe;

/// Direct local MSVC + emulation verifier with zero network or portable-cache overhead.
#[derive(Debug, Default, Clone, Copy)]
pub struct LocalVerifier;

impl Verifier for LocalVerifier {
    fn compile_and_check(&self, req: &VerifyRequest<'_>) -> Result<VerifyResponse, crate::Error> {
        match self.compile_only(req.unit, req.source, req.includes, req.flags, req.name)? {
            Err(err_text) => {
                let relative = format!("src/{}/{}.cpp", req.unit.area, req.unit.stem);
                let checks = req
                    .unit
                    .rows
                    .iter()
                    .filter(|row| match req.addresses {
                        Some(wanted) => wanted.contains(&row.address),
                        None => row.source == relative,
                    })
                    .map(|row| {
                        (
                            row.address,
                            FunctionCheck {
                                verdict: "no-build".to_string(),
                                text: Some(err_text.clone()),
                                ..FunctionCheck::default()
                            },
                        )
                    })
                    .collect();
                Ok(VerifyResponse {
                    retained: None,
                    build_error: Some(err_text),
                    checks,
                    cache_hit: VerifyCacheHit::LocalCompile,
                    portable_key: None,
                })
            }
            Ok(retained) => {
                let checks = self.check_object(
                    &retained.coff,
                    req.unit,
                    req.addresses,
                    req.runs,
                    req.seconds,
                )?;
                Ok(VerifyResponse {
                    retained: Some(retained),
                    build_error: None,
                    checks,
                    cache_hit: VerifyCacheHit::LocalCompile,
                    portable_key: None,
                })
            }
        }
    }

    fn compile_only(
        &self,
        unit: &recipe::UnitFile,
        source: &Path,
        includes: &[PathBuf],
        flags: &str,
        name: Option<&str>,
    ) -> Result<Result<RetainedObj, String>, crate::Error> {
        judge::compile_object_retained_with_flags(unit, source, includes, flags, name)
    }

    fn check_object(
        &self,
        coff: &ObjectFile,
        unit: &recipe::UnitFile,
        addresses: Option<&[u64]>,
        runs: u64,
        seconds: Option<u64>,
    ) -> Result<HashMap<u64, FunctionCheck>, crate::Error> {
        judge::judge_coff_with_seconds(coff, unit, addresses, runs, seconds)
    }

    fn check_siblings(
        &self,
        coff: &ObjectFile,
        unit: &recipe::UnitFile,
        source_path: &Path,
        settled: &[u64],
        baseline_identities: &mut HashMap<u64, String>,
        target: Option<(u64, &str)>,
    ) -> Result<SiblingCheckResult, crate::Error> {
        match target {
            Some((target_address, source_text)) => judge::check_settled_siblings_for_target(
                coff,
                unit,
                source_path,
                settled,
                baseline_identities,
                target_address,
                source_text,
            ),
            None => {
                judge::check_settled_siblings(coff, unit, source_path, settled, baseline_identities)
            }
        }
    }

    fn diagnose_seed(
        &self,
        coff: &ObjectFile,
        unit: &recipe::UnitFile,
        address: u64,
        seed: u64,
    ) -> Result<(bool, emulation_check::Divergence), crate::Error> {
        judge::diagnose_coff_seed(coff, unit, address, seed)
    }
}
