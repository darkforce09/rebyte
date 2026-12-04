//! `rebyte c2 trace`: an ad-hoc trace with hooks given on the command line, printed one event per
//! line (`seq  > site  rcx=… rdx=… r8=… r9=…  spec=value …`, returns as `<`).

#[cfg(test)]
mod tests;

use std::fmt::Write as _;

use crate::engines::c2trace::hooks::{HookRequest, PlannedHook};
use crate::engines::c2trace::log::{Event, EventKind, Value};

/// C `%.<precision>g` formatting of `value`.
pub fn format_g(value: f64, precision: usize) -> String {
    if value == 0.0 {
        return if value.is_sign_negative() { "-0" } else { "0" }.to_string();
    }
    if !value.is_finite() {
        return if value.is_nan() {
            "nan".to_string()
        } else if value > 0.0 {
            "inf".to_string()
        } else {
            "-inf".to_string()
        };
    }
    let precision = precision.max(1);
    let scientific = format!("{:.*e}", precision - 1, value);
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let trim = |text: &str| -> String {
        if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            text.to_string()
        }
    };
    if exponent < -4 || exponent >= precision as i32 {
        let sign = if exponent < 0 { '-' } else { '+' };
        format!("{}e{sign}{:02}", trim(mantissa), exponent.unsigned_abs())
    } else {
        let decimals = (precision as i32 - 1 - exponent).max(0) as usize;
        trim(&format!("{value:.decimals$}"))
    }
}

/// A value as the trace listing shows it (floats decoded beside their raw bits).
pub fn show_value(value: &Value) -> String {
    match value {
        Value::F32(bits) => format!(
            "{}f({bits:08x})",
            format_g(f64::from(f32::from_bits(*bits)), 7)
        ),
        Value::F64(bits) => format!("{}({bits:016x})", format_g(f64::from_bits(*bits), 15)),
        other => other.raw_text(),
    }
}

/// One listing line for `event`.
pub fn event_line(event: &Event, hook: &PlannedHook) -> String {
    let indent = "  ".repeat(event.depth.clamp(0, 16) as usize);
    let specs = match event.kind {
        EventKind::Entry => &hook.entry,
        EventKind::Exit => &hook.exit,
    };
    let values: Vec<String> = specs
        .iter()
        .zip(&event.values)
        .map(|(spec, value)| format!("{spec}={}", show_value(value)))
        .collect();
    let mut line = match event.kind {
        EventKind::Entry => {
            let r = &event.registers;
            format!(
                "{:>6} {indent}> {}  rcx={:x} rdx={:x} r8={:x} r9={:x}",
                event.seq, hook.label, r[0], r[1], r[2], r[3]
            )
        }
        EventKind::Exit => format!(
            "{:>6} {indent}< {}  rax={:x}",
            event.seq, hook.label, event.rax
        ),
    };
    if !values.is_empty() {
        let _ = write!(line, "  {}", values.join(" "));
    }
    line
}

/// The listing of a whole run: proxy notes as `# …`, a `# thread N` line when the thread
/// changes, then one line per event.
pub fn listing(events: &[Event], notes: &[String], hooks: &[PlannedHook]) -> String {
    let mut out = String::new();
    for note in notes {
        let _ = writeln!(out, "# {note}");
    }
    let mut thread = 0;
    for event in events {
        if event.thread != thread {
            thread = event.thread;
            let _ = writeln!(out, "# thread {thread}");
        }
        if let Some(hook) = hooks.get(event.hook) {
            out.push_str(&event_line(event, hook));
            out.push('\n');
        }
    }
    out
}

/// Parses command-line hook texts (offsets must be `0x…`).
pub fn parse_hooks(texts: &[String]) -> Result<Vec<HookRequest>, String> {
    texts
        .iter()
        .map(|text| HookRequest::parse(text, crate::engines::c2trace::hooks::Radix::Strict))
        .collect()
}
