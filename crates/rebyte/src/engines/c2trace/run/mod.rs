//! Compiles one unit with the stock or staged compiler, optionally traced, and proves that tracing
//! changed nothing in the object file.

mod identity;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub use identity::{ObjectIdentity, compare_objects};

use crate::Error;
use crate::engines::c2trace::hooks::{Format, PlannedHook, TraceConfig};
use crate::engines::c2trace::log::{EventKind, TraceLog, decode};
use crate::engines::msvc;

/// Longest a single traced compile may take.
pub const COMPILE_TIMEOUT: Duration = Duration::from_secs(600);

/// Environment variable naming the proxy's config file.
pub const CONFIG_ENV: &str = "C2TRACE_CFG";
/// Environment variable naming the proxy's log file.
pub const LOG_ENV: &str = "C2TRACE_LOG";

/// What to compile and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileInput {
    /// Source file.
    pub source: PathBuf,
    /// Include directories beyond the toolset's system includes.
    pub includes: Vec<PathBuf>,
    /// Compiler flags (`/O2 /GS- /fp:fast …`); `/cgthreads1` is always added.
    pub flags: String,
}

/// Result of one compile.
#[derive(Debug, Clone)]
pub struct CompileOutput {
    /// Object file bytes.
    pub obj: Vec<u8>,
    /// Raw trace log (empty for untraced compiles).
    pub log: String,
    /// Wall time of the compile.
    pub seconds: f64,
}

/// `cl.exe` arguments for `input`, writing `obj`.
pub fn compile_arguments(input: &CompileInput, obj: &Path, wine: bool) -> Vec<String> {
    let mut arguments = msvc::compile_arguments(
        &input.source,
        &input.includes,
        &input.flags,
        &msvc::native_with(obj, !wine),
        wine,
        !wine,
    );
    if !arguments.iter().any(|a| a == "/cgthreads1") {
        arguments.insert(2, "/cgthreads1".to_string());
    }
    arguments
}

/// Compiles `input` with the `cl.exe` in `bin_dir`, in `work` as `name`. With `config`, the
/// proxy in `bin_dir` reads it and writes its log beside the object.
pub fn compile(
    bin_dir: &Path,
    input: &CompileInput,
    work: &Path,
    name: &str,
    config: Option<&str>,
) -> Result<CompileOutput, Error> {
    std::fs::create_dir_all(work).map_err(|source| Error::Io {
        op: "creating",
        path: work.to_path_buf(),
        source,
    })?;
    let obj = work.join(format!("{name}.obj"));
    let cfg = work.join(format!("{name}.cfg"));
    let log = work.join(format!("{name}.log"));
    for stale in [&obj, &cfg, &log] {
        let _ = std::fs::remove_file(stale);
    }
    let mut launcher = msvc::launcher()?;
    launcher.env.remove(CONFIG_ENV);
    launcher.env.remove(LOG_ENV);
    if let Some(text) = config {
        std::fs::write(&cfg, text).map_err(|source| Error::Io {
            op: "writing",
            path: cfg.clone(),
            source,
        })?;
        launcher.set_env(CONFIG_ENV, &msvc::native_with(&cfg, !launcher.wine));
        launcher.set_env(LOG_ENV, &msvc::native_with(&log, !launcher.wine));
    }
    let arguments = compile_arguments(input, &obj, launcher.wine);
    let started = Instant::now();
    let output = msvc::run_tool_in(
        &launcher,
        bin_dir,
        "cl.exe",
        &arguments,
        work,
        COMPILE_TIMEOUT,
    )?;
    let seconds = started.elapsed().as_secs_f64();
    if !output.status.success() || !obj.is_file() {
        return Err(Error::Service(format!(
            "cl.exe failed on {} ({}):\n{}{}",
            input.source.display(),
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    let obj_bytes = std::fs::read(&obj).map_err(|source| Error::Read {
        path: obj.clone(),
        source,
    })?;
    let log_text = if config.is_some() {
        std::fs::read(&log)
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .map_err(|source| Error::Read {
                path: log.clone(),
                source,
            })?
    } else {
        String::new()
    };
    Ok(CompileOutput {
        obj: obj_bytes,
        log: log_text,
        seconds,
    })
}

/// Value formats of each hook's entry and exit specs, for log decoding.
pub fn hook_formats(hooks: &[PlannedHook]) -> impl Fn(usize, EventKind) -> Vec<Format> + '_ {
    move |hook, kind| {
        hooks
            .get(hook)
            .map(|planned| {
                let specs = match kind {
                    EventKind::Entry => &planned.entry,
                    EventKind::Exit => &planned.exit,
                };
                specs.iter().map(|spec| spec.format.clone()).collect()
            })
            .unwrap_or_default()
    }
}

/// A traced compile and its decoded log.
#[derive(Debug, Clone)]
pub struct TracedCompile {
    /// The config the proxy read.
    pub config: String,
    /// The compile itself (object, raw log, time).
    pub output: CompileOutput,
    /// The decoded log.
    pub log: TraceLog,
}

/// Runs a traced compile of `input` with `config` and decodes the log against its hooks.
pub fn traced_compile(
    staged_bin: &Path,
    input: &CompileInput,
    config: &TraceConfig,
    work: &Path,
    name: &str,
) -> Result<TracedCompile, Error> {
    let text = config.render().map_err(Error::Service)?;
    let output = compile(staged_bin, input, work, name, Some(&text))?;
    let log = decode(&output.log, hook_formats(&config.hooks));
    if let Some(errors) = Some(log.errors()).filter(|errors| !errors.is_empty()) {
        return Err(Error::Service(format!(
            "the tracer refused hooks: {}",
            errors.join("; ")
        )));
    }
    if !config.hooks.is_empty() && log.installed_hooks() != Some(config.hooks.len()) {
        return Err(Error::Service(format!(
            "the tracer installed {:?} of {} hooks (is the proxy staged? run `rebyte c2 setup`)",
            log.installed_hooks(),
            config.hooks.len()
        )));
    }
    Ok(TracedCompile {
        config: text,
        output,
        log,
    })
}
