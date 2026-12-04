//! Shared tracing session for every `rebyte c2` report: opens the staged toolchain and symbols,
//! runs one traced compile carrying the hooks of one or more probes, checks it against a stock
//! compile, and caches traces in `cache.db` by source (with headers), flags, toolchain, function
//! filter and hook config.

mod cache;
mod sites;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use rebyte_core::db_access as store;
use rebyte_storage::{C2SymbolRecord, Database};

use crate::Error;
use crate::engines::c2trace::hooks::{HookRequest, PlannedHook, Radix, Spec, TraceConfig};
use crate::engines::c2trace::layout;
use crate::engines::c2trace::log::{Event, TraceLog, decode};
use crate::engines::c2trace::run::{
    ObjectIdentity, compare_objects, compile, hook_formats, traced_compile,
};
use crate::engines::c2trace::staging::{
    Staging, bin_is_staged, proxy_is_current, staging_for, toolchain_id,
};
use crate::engines::c2trace::symbols::pdb_index::read_symbols;
use crate::engines::c2trace::symbols::{C2Image, Symbol, SymbolIndex, SymbolKind};
use crate::engines::msvc;
use crate::systems::c2_tools::target::TraceTarget;

use cache::{Captured, cached_trace, record, store_trace, work_dir};
pub use cache::{source_hash, store_report, trace_key};

/// The staged toolchain, ready to trace.
#[derive(Debug, Clone)]
pub struct Toolchain {
    /// Repository root.
    pub root: PathBuf,
    /// Staged paths.
    pub staging: Staging,
    /// `c2_real.dll` with its symbols.
    pub image: C2Image,
}

impl Toolchain {
    /// Opens the staged toolchain, failing with a setup hint when it is missing or stale.
    pub fn open(root: &Path) -> Result<Toolchain, Error> {
        let staging = staging_for(root);
        if !bin_is_staged(&staging) || !proxy_is_current(root, &staging)? {
            return Err(Error::Service(
                "the c2 tracer is not set up for these sources; run `rebyte c2 setup`".into(),
            ));
        }
        let symbols = load_symbols(root, &staging)?;
        let image = C2Image::load(&staging.real_dll(), symbols)?;
        Ok(Toolchain {
            root: root.to_path_buf(),
            staging,
            image,
        })
    }

    /// Resolves and safety-checks `requests` into hooks.
    pub fn plan(&self, requests: &[HookRequest]) -> Result<Vec<PlannedHook>, Error> {
        requests
            .iter()
            .map(|request| {
                let (base, symbol) = self
                    .image
                    .symbols
                    .resolve(&request.site, self.image.image_base())
                    .map_err(Error::Service)?;
                let rva = base
                    .checked_add(request.offset)
                    .ok_or_else(|| Error::Service(format!("{}: offset overflows", request.site)))?;
                let name = symbol.map_or_else(|| format!("{base:x}"), |s| s.mangled.clone());
                let label = if request.offset == 0 {
                    name
                } else {
                    format!("{name}+0x{:x}", request.offset)
                };
                let steal = self
                    .image
                    .plan_steal(rva)
                    .map_err(|error| Error::Service(format!("hook {label}: {error}")))?;
                Ok(PlannedHook {
                    label,
                    steal,
                    log_exit: !request.exit.is_empty(),
                    entry: request.entry.clone(),
                    exit: request.exit.clone(),
                })
            })
            .collect()
    }
}

fn symbol_rows(symbols: &[Symbol]) -> Vec<C2SymbolRecord> {
    symbols
        .iter()
        .map(|symbol| C2SymbolRecord {
            rva: symbol.rva,
            size: symbol.size,
            kind: symbol.kind.as_str().to_string(),
            module: symbol.module.clone(),
            mangled: symbol.mangled.clone(),
        })
        .collect()
}

/// Reads `c2.pdb` and stores its public symbols in `cache.db`, returning how many.
pub fn index_symbols(root: &Path, staging: &Staging) -> Result<SymbolIndex, Error> {
    let symbols = read_symbols(&staging.pdb).map_err(Error::Service)?;
    let rows = symbol_rows(&symbols);
    store::write_db_at(&store::db_path_for(root), move |db| {
        db.c2_cache().replace_symbols(toolchain_id(), &rows)
    })?;
    Ok(SymbolIndex::new(symbols))
}

/// The symbol index from `cache.db`, rebuilt from `c2.pdb` when the cache has none.
pub fn load_symbols(root: &Path, staging: &Staging) -> Result<SymbolIndex, Error> {
    let cached = Database::open_ro(&store::db_path_for(root))
        .ok()
        .and_then(|db| db.c2_cache().symbols(toolchain_id()).ok())
        .unwrap_or_default();
    if cached.is_empty() {
        return index_symbols(root, staging);
    }
    Ok(SymbolIndex::new(
        cached
            .into_iter()
            .map(|row| Symbol {
                rva: row.rva,
                size: row.size,
                kind: SymbolKind::parse(&row.kind).unwrap_or(SymbolKind::Data),
                module: row.module,
                mangled: row.mangled,
            })
            .collect(),
    ))
}

/// A named set of hooks one report decodes.
#[derive(Debug, Clone)]
pub struct Probe {
    /// Report kind (`sched`, `regs`, …).
    pub kind: &'static str,
    /// Hooks in local id order.
    pub hooks: Vec<HookRequest>,
}

impl Probe {
    /// Builds a probe from `(rva, offset, specs)` entries, reading spec text like the proxy
    /// (bare numbers decimal) because probe specs are ported verbatim from proven traces.
    pub fn new(kind: &'static str, entries: &[(u32, u32, &str)]) -> Result<Probe, Error> {
        let hooks = entries
            .iter()
            .map(|(rva, offset, specs)| {
                let site = if *offset == 0 {
                    format!("{rva:x}")
                } else {
                    format!("{rva:x}+0x{offset:x}")
                };
                let text = if specs.is_empty() {
                    site
                } else {
                    format!("{site}={specs}")
                };
                HookRequest::parse(&text, Radix::Engine).map_err(Error::Service)
            })
            .collect::<Result<_, _>>()?;
        Ok(Probe { kind, hooks })
    }
}

/// Options for a traced run.
#[derive(Debug, Clone, Copy)]
pub struct RunOptions {
    /// Reuse a cached trace with the same key.
    pub use_cache: bool,
    /// Compile with the stock toolchain too and require identical objects.
    pub verify: bool,
}

impl Default for RunOptions {
    fn default() -> Self {
        RunOptions {
            use_cache: true,
            verify: true,
        }
    }
}

/// One traced compile carrying several probes.
#[derive(Debug, Clone)]
pub struct TraceRun {
    /// What was traced.
    pub target: TraceTarget,
    /// The proxy config.
    pub config: String,
    /// Planned hooks, all probes concatenated.
    pub hooks: Vec<PlannedHook>,
    /// Traced object file.
    pub obj: Vec<u8>,
    /// Raw log.
    pub log_text: String,
    /// Decoded log.
    pub log: TraceLog,
    /// Compile wall time of the trace.
    pub seconds: f64,
    /// Whether the trace came from `cache.db`.
    pub cached: bool,
    /// Identity check against the stock compile, when it ran.
    pub identity: Option<ObjectIdentity>,
    /// Cache key of the trace (`None` when the include set is not static).
    pub key: Option<String>,
    kinds: Vec<&'static str>,
    slots: Vec<sites::Slot>,
}

impl TraceRun {
    /// Events of probe `kind`, with hook ids and values as that probe defined them (probes that
    /// hook the same site share one merged hook in the config).
    pub fn probe_events(&self, kind: &str) -> Vec<Event> {
        match self.kinds.iter().position(|k| *k == kind) {
            Some(probe) => sites::events_of(&self.log.events, &self.slots, probe),
            None => Vec::new(),
        }
    }
}

/// Compiles `target` with the stock toolchain (cached like traces, under an empty config).
pub fn stock_object(
    tc: &Toolchain,
    target: &TraceTarget,
    use_cache: bool,
) -> Result<Vec<u8>, Error> {
    let hash = source_hash(&target.input);
    let key = hash
        .as_deref()
        .map(|h| trace_key(h, &target.input.flags, &target.functions, ""));
    if use_cache
        && let Some(key) = &key
        && let Some(hit) = cached_trace(&tc.root, key)
    {
        return Ok(hit.obj);
    }
    let work = work_dir(&tc.root, key.as_deref().unwrap_or("stock-uncached"));
    let output = compile(
        &msvc::compiler_bin_for(&tc.root),
        &target.input,
        &work,
        "stock",
        None,
    )?;
    let _ = std::fs::remove_dir_all(&work);
    if let (Some(key), Some(hash)) = (&key, &hash) {
        store_trace(
            &tc.root,
            record(
                key,
                target,
                hash,
                Captured {
                    probe_kind: "stock",
                    config: "",
                    log: "",
                    obj: &output.obj,
                    seconds: output.seconds,
                },
            ),
        )?;
    }
    Ok(output.obj)
}

/// Runs one traced compile of `target` carrying every probe in `probes`.
pub fn run_probes(
    tc: &Toolchain,
    target: &TraceTarget,
    probes: &[Probe],
    options: RunOptions,
) -> Result<TraceRun, Error> {
    let planned = probes
        .iter()
        .map(|probe| tc.plan(&probe.hooks))
        .collect::<Result<Vec<_>, _>>()?;
    let (hooks, slots) = sites::merge_sites(planned)?;
    let config = TraceConfig {
        tls_index_rva: layout::TLS_INDEX_RVA,
        current_function: Some(
            Spec::parse(layout::CURFUNC_SPEC, Radix::Strict).map_err(Error::Service)?,
        ),
        functions: target.functions.clone(),
        max_events: None,
        flush_each: false,
        hooks,
    };
    let config_text = config.render().map_err(Error::Service)?;
    let kinds: Vec<&'static str> = probes.iter().map(|p| p.kind).collect();
    let hash = source_hash(&target.input);
    let key = hash
        .as_deref()
        .map(|h| trace_key(h, &target.input.flags, &target.functions, &config_text));

    if options.use_cache
        && let Some(key) = &key
        && let Some(hit) = cached_trace(&tc.root, key)
    {
        let log_text = String::from_utf8_lossy(&hit.log).into_owned();
        let log = decode(&log_text, hook_formats(&config.hooks));
        return Ok(TraceRun {
            target: target.clone(),
            config: config_text,
            hooks: config.hooks,
            obj: hit.obj,
            log_text,
            log,
            seconds: hit.seconds,
            cached: true,
            identity: None,
            key: Some(key.clone()),
            kinds,
            slots,
        });
    }

    let work = work_dir(&tc.root, key.as_deref().unwrap_or("uncached"));
    let traced = traced_compile(&tc.staging.bin, &target.input, &config, &work, "trace")?;
    let _ = std::fs::remove_dir_all(&work);
    let identity = if options.verify {
        let stock = stock_object(tc, target, options.use_cache)?;
        Some(compare_objects(&stock, &traced.output.obj).map_err(|difference| {
            Error::Service(format!(
                "tracing changed the compiled object ({difference}); the hooks perturb the compiler"
            ))
        })?)
    } else {
        None
    };
    if let (Some(key), Some(hash)) = (&key, &hash) {
        store_trace(
            &tc.root,
            record(
                key,
                target,
                hash,
                Captured {
                    probe_kind: &kinds.join("+"),
                    config: &traced.config,
                    log: &traced.output.log,
                    obj: &traced.output.obj,
                    seconds: traced.output.seconds,
                },
            ),
        )?;
    }
    Ok(TraceRun {
        target: target.clone(),
        config: traced.config,
        hooks: config.hooks,
        obj: traced.output.obj,
        log_text: traced.output.log,
        log: traced.log,
        seconds: traced.output.seconds,
        cached: false,
        identity,
        key,
        kinds,
        slots,
    })
}

/// Decorated name and code of the traced function inside a compiled object: by recipe address
/// and symbol, else by symbol alone, else the first function whose name holds every filter.
pub fn traced_function(obj: &[u8], target: &TraceTarget) -> Option<(String, Vec<u8>)> {
    let coff = crate::engines::binary::object_file::ObjectFile::from_bytes(obj).ok()?;
    let by_filter = || {
        coff.all_functions().into_iter().find(|(symbol, _)| {
            coff.symbols[*symbol].as_ref().is_some_and(|s| {
                target
                    .functions
                    .iter()
                    .all(|filter| s.name.contains(filter.as_str()))
            })
        })
    };
    let found = target
        .address
        .and_then(|address| coff.function(address, target.symbol.as_deref().unwrap_or("")))
        .or_else(|| {
            target
                .symbol
                .as_deref()
                .and_then(|symbol| coff.function_by_symbol(symbol))
        })
        .or_else(by_filter)?;
    let name = coff.symbols[found.0].as_ref()?.name.clone();
    Some((name, coff.code_of_any(found.0, found.1)))
}

/// Code of the function named exactly `symbol` inside a compiled object.
pub fn function_code(obj: &[u8], symbol: &str) -> Option<Vec<u8>> {
    let coff = crate::engines::binary::object_file::ObjectFile::from_bytes(obj).ok()?;
    let (sym, section) = coff.function_by_symbol(symbol)?;
    Some(coff.code_of_any(sym, section))
}
