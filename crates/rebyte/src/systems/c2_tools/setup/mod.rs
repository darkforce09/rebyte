//! `rebyte c2 setup` and `rebyte c2 doctor`: install and check the traced toolchain.
//!
//! Setup stages the toolchain copy, fetches and verifies `c2.pdb`, indexes its symbols into
//! `cache.db`, builds the proxy when the native sources changed, then runs the self-test. Doctor
//! runs the same checks without changing anything.

mod self_test;

use std::path::Path;

use serde::Serialize;

pub use self_test::{DEFAULT_SELF_TEST_TARGET, SelfTestReport, all_probes, self_test, smoke_probe};

use crate::Error;
use crate::engines::c2trace::layout;
use crate::engines::c2trace::staging::{
    Staging, bin_is_staged, build_proxy, pinned_c2, proxy_is_current, stage_bin, staging_for,
    toolchain_id,
};
use crate::engines::c2trace::symbols::{C2Image, fetch, pe, qualified_name};
use crate::systems::c2_tools::target::TargetArgs;
use crate::systems::c2_tools::tracer::{Toolchain, index_symbols, load_symbols};
use rebyte_core::workspace as paths;

/// One setup step or doctor check.
#[derive(Debug, Clone, Serialize)]
pub struct Check {
    /// What was checked.
    pub name: String,
    /// Whether it passed.
    pub ok: bool,
    /// Result detail.
    pub detail: String,
}

impl Check {
    fn pass(name: &str, detail: impl Into<String>) -> Check {
        Check {
            name: name.to_string(),
            ok: true,
            detail: detail.into(),
        }
    }

    fn fail(name: &str, detail: impl Into<String>) -> Check {
        Check {
            name: name.to_string(),
            ok: false,
            detail: detail.into(),
        }
    }

    /// `ok   name: detail` or `FAIL name: detail`.
    pub fn line(&self) -> String {
        format!(
            "{} {}: {}",
            if self.ok { "ok  " } else { "FAIL" },
            self.name,
            self.detail
        )
    }
}

fn real_identity(staging: &Staging) -> Result<pe::DebugIdentity, String> {
    let data = std::fs::read(staging.real_dll())
        .map_err(|error| format!("reading {}: {error}", staging.real_dll().display()))?;
    let identity = pe::debug_identity(&data).ok_or("c2_real.dll has no CodeView record")?;
    if identity.guid != layout::PDB_GUID || identity.age != layout::PDB_AGE {
        return Err(format!(
            "c2_real.dll names PDB {} but the layout expects {}{:X}",
            identity.key(),
            layout::PDB_GUID,
            layout::PDB_AGE
        ));
    }
    Ok(identity)
}

/// Checks that every named layout entry point carries its `c2.pdb` public name and every unnamed
/// one starts a `.pdata` function.
pub fn entry_point_check(image: &C2Image) -> Check {
    let mut wrong = Vec::new();
    for (name, rva) in layout::ENTRY_POINTS {
        let actual = image
            .symbols
            .at(*rva)
            .map(|s| qualified_name(&s.mangled).unwrap_or_else(|| s.mangled.clone()));
        if actual.as_deref() != Some(*name) {
            wrong.push(format!(
                "{rva:x} is {} (expected {name})",
                actual.as_deref().unwrap_or("no symbol")
            ));
        }
    }
    for (name, rva) in layout::UNNAMED_ENTRY_POINTS {
        let (start, _, _) = image.containing_function(*rva);
        if start != *rva {
            wrong.push(format!("{rva:x} ({name}) is not a function start"));
        }
    }
    if wrong.is_empty() {
        Check::pass(
            "entry points",
            format!(
                "{} named RVAs match c2.pdb, {} unnamed ones start functions",
                layout::ENTRY_POINTS.len(),
                layout::UNNAMED_ENTRY_POINTS.len()
            ),
        )
    } else {
        Check::fail("entry points", wrong.join("; "))
    }
}

fn file_checks(root: &Path, staging: &Staging, checks: &mut Vec<Check>) -> Option<C2Image> {
    match paths::sha256_file(&pinned_c2(root)) {
        Ok(sha) if sha == layout::C2_SHA256 => {
            checks.push(Check::pass("pinned c2.dll", "SHA-256 matches the layout"))
        }
        Ok(sha) => checks.push(Check::fail("pinned c2.dll", format!("SHA-256 {sha}"))),
        Err(error) => checks.push(Check::fail("pinned c2.dll", error.to_string())),
    }
    if bin_is_staged(staging) {
        checks.push(Check::pass(
            "staged toolchain",
            staging.bin.display().to_string(),
        ));
    } else {
        checks.push(Check::fail(
            "staged toolchain",
            "missing; run `rebyte c2 setup`",
        ));
        return None;
    }
    match real_identity(staging) {
        Ok(identity) => match fetch::pdb_matches(&staging.pdb, &identity) {
            Ok(true) => checks.push(Check::pass("c2.pdb", format!("GUID {}", identity.key()))),
            Ok(false) => checks.push(Check::fail("c2.pdb", "does not match c2_real.dll")),
            Err(error) => checks.push(Check::fail("c2.pdb", error)),
        },
        Err(error) => checks.push(Check::fail("c2.pdb", error)),
    }
    let tls = std::fs::read(staging.real_dll())
        .ok()
        .and_then(|data| pe::tls_index_rva(&data));
    if tls == Some(layout::TLS_INDEX_RVA) {
        checks.push(Check::pass(
            "TLS index",
            format!("{:x}", layout::TLS_INDEX_RVA),
        ));
    } else {
        checks.push(Check::fail("TLS index", format!("PE says {tls:x?}")));
    }
    match proxy_is_current(root, staging) {
        Ok(true) => {
            let exports = std::fs::read(staging.proxy_dll())
                .ok()
                .and_then(|data| pe::export_names(&data))
                .unwrap_or_default();
            if exports == layout::EXPORTS {
                checks.push(Check::pass(
                    "proxy",
                    "current, forwards the 5 c2.dll exports",
                ));
            } else {
                checks.push(Check::fail("proxy", format!("exports {exports:?}")));
            }
        }
        Ok(false) => checks.push(Check::fail(
            "proxy",
            "built from older native sources; run `rebyte c2 setup`",
        )),
        Err(error) => checks.push(Check::fail("proxy", error.to_string())),
    }
    match load_symbols(root, staging) {
        Ok(index) if !index.is_empty() => {
            checks.push(Check::pass(
                "symbols",
                format!("{} public symbols in cache.db", index.symbols().len()),
            ));
            match C2Image::load(&staging.real_dll(), index) {
                Ok(image) => {
                    checks.push(entry_point_check(&image));
                    Some(image)
                }
                Err(error) => {
                    checks.push(Check::fail("entry points", error.to_string()));
                    None
                }
            }
        }
        Ok(_) => {
            checks.push(Check::fail("symbols", "c2.pdb has no public symbols"));
            None
        }
        Err(error) => {
            checks.push(Check::fail("symbols", error.to_string()));
            None
        }
    }
}

/// Installs whatever is missing, then runs the doctor checks and the self-test.
pub fn setup(root: &Path, self_test_target: &TargetArgs) -> Result<Vec<Check>, Error> {
    let staging = staging_for(root);
    let mut checks = Vec::new();
    let copied = stage_bin(root, &staging)?;
    checks.push(Check::pass(
        "stage",
        if copied {
            format!("copied the pinned toolset to {}", staging.bin.display())
        } else {
            "already staged".to_string()
        },
    ));
    let identity = real_identity(&staging).map_err(Error::Service)?;
    if staging.pdb.is_file() && fetch::pdb_matches(&staging.pdb, &identity).unwrap_or(false) {
        checks.push(Check::pass("fetch c2.pdb", "already present"));
    } else {
        let url = fetch::symbol_url(&identity, layout::PDB_NAME);
        fetch::download_pdb(&url, &staging.pdb, &identity).map_err(Error::Service)?;
        checks.push(Check::pass("fetch c2.pdb", url));
        let symbols = index_symbols(root, &staging)?;
        checks.push(Check::pass(
            "index symbols",
            format!("{} public symbols", symbols.symbols().len()),
        ));
    }
    if !proxy_is_current(root, &staging)? {
        let dll = build_proxy(root, &staging)?;
        checks.push(Check::pass("build proxy", dll.display().to_string()));
    }
    let mut doctor_checks = doctor_files(root);
    let healthy = doctor_checks.iter().all(|check| check.ok);
    checks.append(&mut doctor_checks);
    if healthy {
        checks.push(run_self_test(root, self_test_target));
    }
    Ok(checks)
}

fn doctor_files(root: &Path) -> Vec<Check> {
    let staging = staging_for(root);
    let mut checks = Vec::new();
    let _ = file_checks(root, &staging, &mut checks);
    checks
}

fn run_self_test(root: &Path, target: &TargetArgs) -> Check {
    match Toolchain::open(root).and_then(|tc| self_test(&tc, target)) {
        Ok(report) => Check::pass("self-test", report.summary()),
        Err(error) => Check::fail("self-test", error.to_string()),
    }
}

/// Runs every check (and the self-test unless `quick`) without changing anything.
pub fn doctor(root: &Path, self_test_target: &TargetArgs, quick: bool) -> Vec<Check> {
    let mut checks = doctor_files(root);
    if !quick && checks.iter().all(|check| check.ok) {
        checks.push(run_self_test(root, self_test_target));
    }
    checks.push(Check::pass("toolchain id", toolchain_id()));
    checks
}
