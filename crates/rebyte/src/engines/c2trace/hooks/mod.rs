//! Hook requests, planned hooks and the proxy config text that installs them.
//!
//! A request names a site (`NAME[+0xOFF]`) and the values to log on entry (`=e1,e2`) and, for
//! function-entry sites, on return (`/xx1,x2`). Planning resolves the site, checks it with
//! [`steal::plan_steal`], and the config writer turns the plans into the proxy's text config.

pub mod spec;
pub mod steal;

#[cfg(test)]
mod tests;

use std::fmt::Write as _;

pub use spec::{Base, Format, ListField, Radix, Spec, Step, Width};
pub use steal::{Displaced, FunctionCode, Relocation, StealPlan, plan_steal};

/// Most hooks one config may install (`MAX_HOOKS`).
pub const MAX_HOOKS: usize = 128;
/// Most entry or exit specs per hook (`MAX_SPECS`).
pub const MAX_SPECS: usize = 64;
/// Most `func` filters (`MAX_FUNC_FILT`).
pub const MAX_FUNC_FILTERS: usize = 4;
/// Longest `func` filter the proxy stores.
pub const MAX_FUNC_FILTER_LEN: usize = 255;

/// A hook as written in a probe or on the command line, before its site is resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookRequest {
    /// Symbol name, mangled name or hex RVA of the containing function.
    pub site: String,
    /// Byte offset of the hook inside that function (0 = function entry).
    pub offset: u32,
    /// Values logged when the hook fires.
    pub entry: Vec<Spec>,
    /// Values logged when the hooked function returns (entry hooks only).
    pub exit: Vec<Spec>,
}

impl HookRequest {
    /// Parses `NAME[+0xOFF][=e1,e2,...][/xx1,x2,...]`, reading specs under `radix`.
    pub fn parse(text: &str, radix: Radix) -> Result<HookRequest, String> {
        let (main, exit_part) = match text.split_once("/x") {
            Some((main, exit)) => (main, Some(exit)),
            None => (text, None),
        };
        let (location, entry_part) = match main.split_once('=') {
            Some((location, entry)) => (location, Some(entry)),
            None => (main, None),
        };
        let (site, offset) = match location.split_once('+') {
            Some((site, offset)) => {
                let offset = offset.trim();
                let digits = offset
                    .strip_prefix("0x")
                    .or_else(|| offset.strip_prefix("0X"))
                    .ok_or_else(|| format!("hook `{text}`: write the offset as 0x…"))?;
                let value = u32::from_str_radix(digits, 16)
                    .map_err(|_| format!("hook `{text}`: bad offset `{offset}`"))?;
                (site.trim(), value)
            }
            None => (location.trim(), 0),
        };
        if site.is_empty() {
            return Err(format!("hook `{text}`: missing site"));
        }
        let specs = |part: Option<&str>| -> Result<Vec<Spec>, String> {
            part.unwrap_or("")
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| Spec::parse(s, radix))
                .collect()
        };
        let request = HookRequest {
            site: site.to_string(),
            offset,
            entry: specs(entry_part)?,
            exit: specs(exit_part)?,
        };
        if request.offset != 0 && !request.exit.is_empty() {
            return Err(format!(
                "hook `{text}`: exit values need a function-entry hook (offset 0)"
            ));
        }
        if request.entry.len() > MAX_SPECS || request.exit.len() > MAX_SPECS {
            return Err(format!("hook `{text}`: more than {MAX_SPECS} values"));
        }
        Ok(request)
    }
}

/// A resolved, safety-checked hook ready for the config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedHook {
    /// Display label: the resolved symbol plus `+0xOFF` for mid-function sites.
    pub label: String,
    /// Displaced bytes and relocation descriptors.
    pub steal: StealPlan,
    /// Whether the hook also logs on return.
    pub log_exit: bool,
    /// Entry values.
    pub entry: Vec<Spec>,
    /// Exit values.
    pub exit: Vec<Spec>,
}

/// Everything the proxy config holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceConfig {
    /// RVA of `c2.dll`'s `_tls_index`.
    pub tls_index_rva: u32,
    /// Spec yielding the current function's decorated name, required when `functions` is set.
    pub current_function: Option<Spec>,
    /// Substrings every logged event's function name must contain.
    pub functions: Vec<String>,
    /// Stop logging after this many events.
    pub max_events: Option<u64>,
    /// Flush the log after every event.
    pub flush_each: bool,
    /// Hooks in id order.
    pub hooks: Vec<PlannedHook>,
}

impl TraceConfig {
    /// Renders the config text the proxy reads from `C2TRACE_CFG`.
    pub fn render(&self) -> Result<String, String> {
        if self.hooks.len() > MAX_HOOKS {
            return Err(format!(
                "{} hooks exceed the proxy's {MAX_HOOKS}",
                self.hooks.len()
            ));
        }
        if self.functions.len() > MAX_FUNC_FILTERS {
            return Err(format!("more than {MAX_FUNC_FILTERS} function filters"));
        }
        let mut out = String::new();
        let _ = writeln!(out, "set tlsidx {:x}", self.tls_index_rva);
        if let Some(max) = self.max_events {
            let _ = writeln!(out, "max {max}");
        }
        if self.flush_each {
            out.push_str("flush\n");
        }
        if let Some(current) = &self.current_function {
            let _ = writeln!(out, "curfunc {}", current.render()?);
        } else if !self.functions.is_empty() {
            return Err("function filters need a current-function spec".to_string());
        }
        for filter in &self.functions {
            if filter.is_empty()
                || filter.len() > MAX_FUNC_FILTER_LEN
                || filter.chars().any(char::is_whitespace)
            {
                return Err(format!(
                    "function filter `{filter}` must be 1..={MAX_FUNC_FILTER_LEN} characters without spaces"
                ));
            }
            let _ = writeln!(out, "func {filter}");
        }
        for (id, hook) in self.hooks.iter().enumerate() {
            let label: String = hook.label.chars().take(160).collect();
            let _ = writeln!(out, "# {label}");
            let _ = writeln!(
                out,
                "hook {id} {:x} {} {}",
                hook.steal.hook_rva,
                hook.steal.steal,
                u8::from(hook.log_exit)
            );
            for displaced in &hook.steal.instructions {
                out.push_str(&displaced.descriptor());
                out.push('\n');
            }
            for spec in &hook.entry {
                let _ = writeln!(out, "e {}", spec.render()?);
            }
            for spec in &hook.exit {
                let _ = writeln!(out, "x {}", spec.render()?);
            }
        }
        Ok(out)
    }
}
