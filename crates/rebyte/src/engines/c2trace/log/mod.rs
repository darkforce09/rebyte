//! Decodes the proxy's trace log into typed events.
//!
//! Line forms written by `c2_proxy.c`:
//! - `E seq depth hook rax rcx rdx r8 r9 rsp | v1 v2 …` on entry;
//! - `X seq depth hook rax xmm0 | v1 v2 …` on return;
//! - `# thread N` before the first event of a different compiler thread;
//! - other `# …` lines are proxy notes (install report, errors, `# end seq N`).
//!
//! Values print by spec format, so decoding needs the hooks' formats: hex, signed decimal,
//! `f32:XXXXXXXX`, `f64:XXXXXXXXXXXXXXXX`, a quoted string, a `[…]` array or list, or `?` when a
//! read faulted.

#[cfg(test)]
mod tests;

use crate::engines::c2trace::hooks::Format;

/// One decoded value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// The read faulted or the pointer was invalid (`?`).
    Missing,
    /// Hex number.
    Hex(u64),
    /// Signed 32-bit decimal.
    Int(i64),
    /// Raw `f32` bits.
    F32(u32),
    /// Raw `f64` bits.
    F64(u64),
    /// String read from compiler memory.
    Str(String),
    /// Array entries or list fields (`None` for an unreadable entry).
    Items(Vec<Option<u64>>),
}

impl Value {
    /// The value as an unsigned number, when it is one.
    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Value::Hex(v) | Value::F64(v) => Some(*v),
            Value::F32(v) => Some(u64::from(*v)),
            Value::Int(v) => Some(*v as u64),
            _ => None,
        }
    }

    /// The value as a signed number, when it is one.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Int(v) => Some(*v),
            Value::Hex(v) => Some(*v as i64),
            _ => None,
        }
    }

    /// The value as a string, when it is one.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    /// The value as an `f32`, when it is one.
    pub fn as_f32(&self) -> Option<f32> {
        match self {
            Value::F32(bits) => Some(f32::from_bits(*bits)),
            _ => None,
        }
    }

    /// The value as an `f64`, when it is one.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::F64(bits) => Some(f64::from_bits(*bits)),
            _ => None,
        }
    }

    /// Array or list entries, when the value has them.
    pub fn items(&self) -> &[Option<u64>] {
        match self {
            Value::Items(items) => items,
            _ => &[],
        }
    }

    /// The text the proxy printed for this value.
    pub fn raw_text(&self) -> String {
        match self {
            Value::Missing => "?".to_string(),
            Value::Hex(v) => format!("{v:x}"),
            Value::Int(v) => v.to_string(),
            Value::F32(bits) => format!("f32:{bits:08x}"),
            Value::F64(bits) => format!("f64:{bits:016x}"),
            Value::Str(s) => format!("\"{s}\""),
            Value::Items(items) => {
                let parts: Vec<String> = items
                    .iter()
                    .map(|item| item.map_or_else(|| "?".to_string(), |v| format!("{v:x}")))
                    .collect();
                format!("[{}]", parts.join(" "))
            }
        }
    }
}

/// Whether an event is a hook entry or a return.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    /// `E`: the hook fired.
    Entry,
    /// `X`: the hooked function returned.
    Exit,
}

/// One logged event.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// Entry or return.
    pub kind: EventKind,
    /// Global event sequence number.
    pub seq: u64,
    /// Nesting depth of hooked calls on this thread.
    pub depth: i64,
    /// Hook id (index into the config's hooks).
    pub hook: usize,
    /// Compiler thread ordinal (0 for the first thread seen).
    pub thread: u32,
    /// `rax` at the event.
    pub rax: u64,
    /// Entry only: `rcx, rdx, r8, r9, rsp`; exit: `xmm0` low 64 bits in `registers[0]`.
    pub registers: Vec<u64>,
    /// Decoded spec values.
    pub values: Vec<Value>,
}

impl Event {
    /// The value at `index`, or [`Value::Missing`] when absent.
    pub fn value(&self, index: usize) -> &Value {
        self.values.get(index).unwrap_or(&Value::Missing)
    }
}

/// A decoded log.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TraceLog {
    /// Events in log order.
    pub events: Vec<Event>,
    /// Proxy notes (`# …` lines other than thread markers).
    pub notes: Vec<String>,
}

impl TraceLog {
    /// Events of one hook id, in order.
    pub fn of_hook(&self, hook: usize) -> impl Iterator<Item = &Event> {
        self.events.iter().filter(move |event| event.hook == hook)
    }

    /// The proxy's `# installed N` count, when the log has one.
    pub fn installed_hooks(&self) -> Option<usize> {
        self.notes.iter().find_map(|note| {
            note.strip_prefix("installed ")
                .and_then(|rest| rest.split_whitespace().next())
                .and_then(|n| n.parse().ok())
        })
    }

    /// Proxy error notes (`# error …`).
    pub fn errors(&self) -> Vec<&str> {
        self.notes
            .iter()
            .filter(|note| note.starts_with("error"))
            .map(String::as_str)
            .collect()
    }
}

/// Splits the value part of a line on spaces outside quotes and brackets.
pub fn split_values(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut quoted = false;
    let mut start: Option<usize> = None;
    for (index, ch) in text.char_indices() {
        match ch {
            '"' => quoted = !quoted,
            '[' if !quoted => depth += 1,
            ']' if !quoted => depth -= 1,
            _ => {}
        }
        if ch == ' ' && depth == 0 && !quoted {
            if let Some(s) = start.take() {
                out.push(&text[s..index]);
            }
        } else if start.is_none() {
            start = Some(index);
        }
    }
    if let Some(s) = start {
        out.push(&text[s..]);
    }
    out
}

fn hex(token: &str) -> Option<u64> {
    u64::from_str_radix(token, 16).ok()
}

/// Decodes one printed value under its spec format.
pub fn decode_value(token: &str, format: &Format) -> Value {
    if token == "?" {
        return Value::Missing;
    }
    let decoded = match format {
        Format::Hex | Format::Hex32 => hex(token).map(Value::Hex),
        Format::I32 => token.parse().ok().map(Value::Int),
        Format::F32 => token
            .strip_prefix("f32:")
            .and_then(|h| u32::from_str_radix(h, 16).ok())
            .map(Value::F32),
        Format::F64 => token.strip_prefix("f64:").and_then(hex).map(Value::F64),
        Format::Str => token
            .strip_prefix('"')
            .and_then(|t| t.strip_suffix('"'))
            .map(|s| Value::Str(s.to_string())),
        Format::Array { .. } | Format::List { .. } => token
            .strip_prefix('[')
            .and_then(|t| t.strip_suffix(']'))
            .map(|inner| {
                Value::Items(
                    inner
                        .split_whitespace()
                        .map(|item| if item == "?" { None } else { hex(item) })
                        .collect(),
                )
            }),
    };
    decoded.unwrap_or(Value::Missing)
}

/// Decodes a whole log. `formats(hook, kind)` returns the value formats of a hook's entry or exit
/// specs; events of unknown hooks keep their values as hex where possible.
pub fn decode(text: &str, formats: impl Fn(usize, EventKind) -> Vec<Format>) -> TraceLog {
    let mut log = TraceLog::default();
    let mut thread = 0u32;
    for line in text.lines() {
        if let Some(note) = line.strip_prefix('#') {
            let note = note.trim();
            if let Some(n) = note.strip_prefix("thread ") {
                thread = n.trim().parse().unwrap_or(thread);
            } else {
                log.notes.push(note.to_string());
            }
            continue;
        }
        let Some((head, rest)) = line.split_once('|') else {
            continue;
        };
        let fields: Vec<&str> = head.split_whitespace().collect();
        let kind = match fields.first() {
            Some(&"E") => EventKind::Entry,
            Some(&"X") => EventKind::Exit,
            _ => continue,
        };
        let need = if kind == EventKind::Entry { 10 } else { 6 };
        if fields.len() < need {
            continue;
        }
        let (Ok(seq), Ok(depth), Ok(hook)) = (
            fields[1].parse::<u64>(),
            fields[2].parse::<i64>(),
            fields[3].parse::<usize>(),
        ) else {
            continue;
        };
        let rax = hex(fields[4]).unwrap_or(0);
        let registers = fields[5..need]
            .iter()
            .map(|f| hex(f).unwrap_or(0))
            .collect();
        let hook_formats = formats(hook, kind);
        let values = split_values(rest.trim_start())
            .into_iter()
            .enumerate()
            .map(|(index, token)| match hook_formats.get(index) {
                Some(format) => decode_value(token, format),
                None => decode_value(token, &Format::Hex),
            })
            .collect();
        log.events.push(Event {
            kind,
            seq,
            depth,
            hook,
            thread,
            rax,
            registers,
            values,
        });
    }
    log
}
