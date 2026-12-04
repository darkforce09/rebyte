//! Typed value specs: what a hook reads from registers and memory, and how the proxy prints it.
//!
//! Text form (the proxy's config grammar):
//! - base: `rax..r15`, `xmm0..xmm15`, `sN` (stack qword N), `a0..a3` (entry `rcx, rdx, r8, r9`),
//!   `asN` (entry stack qword N), `gHEX` (`c2_base + HEX`), `tHEX` (TLS block + HEX);
//! - steps: `>OFF` (u64 load), `>4:OFF`/`>2:OFF`/`>1:OFF` (narrow loads), `+OFF` (add),
//!   `~HEX`/`~4:HEX` (table lookup at `c2_base + HEX + width * value`);
//! - format: hex (default), `:i`, `:u`, `:f`, `:F`, `$` (C string), `#N`/`#4:N` (array),
//!   `*N:NEXT:F1[:F2[:F3]]` (linked list; a field prefix `q` is 8 bytes, `b` is 1 byte, none is 4).
//!
//! The proxy reads offsets as decimal unless they start with `0x`. [`Radix::Engine`] keeps that
//! rule for spec text ported from proven probes; [`Radix::Strict`] (for typed-in specs) rejects
//! bare numbers of more than one digit, so `>24` can never be mistaken for `>0x24`. Rendering always
//! writes offsets as `0x…`, so the config the proxy reads is unambiguous either way.

use std::fmt::{self, Write as _};

/// Longest spec token the proxy accepts (`char tok[128]` in `c2_proxy.c`).
pub const MAX_SPEC_TEXT: usize = 127;
/// Most steps one spec may chain (`MAX_DEREF`).
pub const MAX_STEPS: usize = 16;

/// How bare numbers in spec text are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Radix {
    /// Bare numbers are decimal, `0x` is hex, exactly as the proxy parses them.
    Engine,
    /// Bare numbers above 9 are rejected; offsets must be written `0x…`.
    Strict,
}

/// Where a spec starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    /// General register by Win64 number order (`rax`=0 … `r15`=15).
    Gpr(u8),
    /// Low 64 bits of an XMM register.
    Xmm(u8),
    /// Stack qword `[rsp + 8 * n]` at the hook site.
    Stack(u32),
    /// Saved entry argument register `a0..a3`.
    Arg(u8),
    /// Saved entry stack qword `n`.
    ArgStack(u32),
    /// `c2_base + rva`.
    Global(u32),
    /// TLS block of `c2.dll` plus an offset.
    Tls(u32),
}

/// Load or table width in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Width {
    /// 1 byte.
    B1,
    /// 2 bytes.
    B2,
    /// 4 bytes.
    B4,
    /// 8 bytes.
    B8,
}

/// One step applied to the running value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Load `width` bytes from `value + offset`.
    Load {
        /// Bytes loaded.
        width: Width,
        /// Signed offset added before the load.
        offset: i64,
    },
    /// Add a signed offset without loading.
    Add(i64),
    /// Load `table[value]` from `c2_base + rva` with 8- or 4-byte entries.
    Table {
        /// Entry width (8 or 4 bytes).
        width: Width,
        /// Table RVA.
        rva: u32,
    },
}

/// One field of a linked-list node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListField {
    /// Field width (1, 4 or 8 bytes).
    pub width: Width,
    /// Offset inside the node.
    pub offset: i64,
}

/// How the final value is printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Format {
    /// Hex u64 (`1a2b`).
    Hex,
    /// Signed 32-bit decimal.
    I32,
    /// Hex of the low 32 bits.
    Hex32,
    /// `f32:XXXXXXXX`.
    F32,
    /// `f64:XXXXXXXXXXXXXXXX`.
    F64,
    /// Quoted C string (up to 127 bytes, unsafe characters as `.`).
    Str,
    /// `[a b c]` of `count` entries of `width` (8 or 4).
    Array {
        /// Entry width.
        width: Width,
        /// Entry count.
        count: u32,
    },
    /// Up to `count` nodes of a linked list.
    List {
        /// Maximum nodes printed.
        count: u32,
        /// Offset of the next pointer.
        next: i64,
        /// Fields printed per node (1 to 3).
        fields: Vec<ListField>,
    },
}

/// A parsed value spec.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    /// Starting value.
    pub base: Base,
    /// Steps in order.
    pub steps: Vec<Step>,
    /// Output format.
    pub format: Format,
}

const GPR_NAMES: [&str; 16] = [
    "rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12", "r13",
    "r14", "r15",
];

struct Cursor<'a> {
    text: &'a str,
    pos: usize,
    radix: Radix,
}

impl<'a> Cursor<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn eat(&mut self, prefix: &str) -> bool {
        if self.rest().starts_with(prefix) {
            self.pos += prefix.len();
            true
        } else {
            false
        }
    }

    fn take_while(&mut self, pred: impl Fn(char) -> bool) -> &'a str {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if !pred(c) {
                break;
            }
            self.pos += c.len_utf8();
        }
        &self.text[start..self.pos]
    }

    fn err(&self, what: &str) -> String {
        format!("spec `{}`: {what} at `{}`", self.text, self.rest())
    }

    /// Unsigned number: `0x…` hex, else decimal under the radix rule.
    fn number(&mut self) -> Result<u64, String> {
        if self.eat("0x") || self.eat("0X") {
            let digits = self.take_while(|c| c.is_ascii_hexdigit());
            return u64::from_str_radix(digits, 16).map_err(|_| self.err("expected hex digits"));
        }
        let digits = self.take_while(|c| c.is_ascii_digit());
        if digits.is_empty() {
            return Err(self.err("expected a number"));
        }
        if self.radix == Radix::Strict && digits.len() > 1 {
            return Err(self.err("bare number of more than one digit (write offsets as 0x…)"));
        }
        digits.parse().map_err(|_| self.err("number out of range"))
    }

    /// Count or index: always decimal.
    fn decimal(&mut self) -> Result<u64, String> {
        let digits = self.take_while(|c| c.is_ascii_digit());
        digits
            .parse()
            .map_err(|_| self.err("expected a decimal count"))
    }

    /// Hex with an optional `0x`, as the proxy reads RVAs and TLS offsets.
    fn hex(&mut self) -> Result<u64, String> {
        let _ = self.eat("0x") || self.eat("0X");
        let digits = self.take_while(|c| c.is_ascii_hexdigit());
        u64::from_str_radix(digits, 16).map_err(|_| self.err("expected hex digits"))
    }

    fn signed(&mut self) -> Result<i64, String> {
        let negative = if self.eat("-") {
            true
        } else {
            let _ = self.eat("+");
            false
        };
        let magnitude = self.number()?;
        let value = i64::try_from(magnitude).map_err(|_| self.err("offset out of range"))?;
        Ok(if negative { -value } else { value })
    }

    fn width_prefix(&mut self) -> Width {
        for (prefix, width) in [("4:", Width::B4), ("2:", Width::B2), ("1:", Width::B1)] {
            if self.eat(prefix) {
                return width;
            }
        }
        Width::B8
    }
}

fn u32_of(value: u64, cursor: &Cursor<'_>) -> Result<u32, String> {
    u32::try_from(value).map_err(|_| cursor.err("value does not fit 32 bits"))
}

impl Spec {
    /// Parses spec text under `radix`.
    pub fn parse(text: &str, radix: Radix) -> Result<Spec, String> {
        let mut c = Cursor {
            text,
            pos: 0,
            radix,
        };
        let base = parse_base(&mut c)?;
        let mut steps = Vec::new();
        loop {
            if c.eat(">") {
                let width = c.width_prefix();
                let offset = c.signed()?;
                steps.push(Step::Load { width, offset });
            } else if c.eat("+") {
                steps.push(Step::Add(c.signed()?));
            } else if c.eat("~") {
                let width = if c.eat("4:") { Width::B4 } else { Width::B8 };
                let rva = c.hex()?;
                steps.push(Step::Table {
                    width,
                    rva: u32_of(rva, &c)?,
                });
            } else {
                break;
            }
            if steps.len() > MAX_STEPS {
                return Err(c.err("more than 16 steps"));
            }
        }
        let format = parse_format(&mut c)?;
        if !c.rest().is_empty() {
            return Err(c.err("unexpected text"));
        }
        Ok(Spec {
            base,
            steps,
            format,
        })
    }

    /// Renders the canonical text the proxy reads, with every offset in `0x` form.
    pub fn render(&self) -> Result<String, String> {
        let text = self.to_string();
        if text.len() > MAX_SPEC_TEXT {
            return Err(format!(
                "spec `{text}` is {} characters; the proxy accepts {MAX_SPEC_TEXT}",
                text.len()
            ));
        }
        Ok(text)
    }
}

fn parse_base(c: &mut Cursor<'_>) -> Result<Base, String> {
    for (index, name) in GPR_NAMES.iter().enumerate().rev() {
        if c.rest().starts_with(name) {
            let next = c.rest()[name.len()..].chars().next();
            if next.is_none_or(|ch| ">+~:$#*".contains(ch)) {
                c.pos += name.len();
                return Ok(Base::Gpr(index as u8));
            }
        }
    }
    if c.eat("xmm") {
        let n = c.decimal()?;
        return if n < 16 {
            Ok(Base::Xmm(n as u8))
        } else {
            Err(c.err("xmm index above 15"))
        };
    }
    if c.eat("as") {
        return Ok(Base::ArgStack(u32_of(c.decimal()?, c)?));
    }
    if c.eat("a") {
        let n = c.decimal()?;
        return if n < 4 {
            Ok(Base::Arg(n as u8))
        } else {
            Err(c.err("argument index above 3"))
        };
    }
    if c.eat("s") {
        return Ok(Base::Stack(u32_of(c.decimal()?, c)?));
    }
    if c.eat("g") {
        return Ok(Base::Global(u32_of(c.hex()?, c)?));
    }
    if c.eat("t") {
        return Ok(Base::Tls(u32_of(c.hex()?, c)?));
    }
    Err(c.err("unknown base"))
}

fn parse_format(c: &mut Cursor<'_>) -> Result<Format, String> {
    if c.eat(":i") {
        return Ok(Format::I32);
    }
    if c.eat(":u") {
        return Ok(Format::Hex32);
    }
    if c.eat(":f") {
        return Ok(Format::F32);
    }
    if c.eat(":F") {
        return Ok(Format::F64);
    }
    if c.eat("$") {
        return Ok(Format::Str);
    }
    if c.eat("#") {
        let width = if c.eat("4:") { Width::B4 } else { Width::B8 };
        let count = u32_of(c.decimal()?, c)?;
        return Ok(Format::Array { width, count });
    }
    if c.eat("*") {
        let count = u32_of(c.decimal()?, c)?;
        let mut next = 0;
        let mut fields = Vec::new();
        if c.eat(":") {
            next = c.signed()?;
        }
        while fields.len() < 3 && c.eat(":") {
            let width = if c.eat("q") {
                Width::B8
            } else if c.eat("b") {
                Width::B1
            } else {
                Width::B4
            };
            fields.push(ListField {
                width,
                offset: c.signed()?,
            });
        }
        if fields.is_empty() {
            fields.push(ListField {
                width: Width::B8,
                offset: 8,
            });
        }
        return Ok(Format::List {
            count,
            next,
            fields,
        });
    }
    Ok(Format::Hex)
}

fn offset_text(out: &mut String, value: i64) {
    if value < 0 {
        let _ = write!(out, "-0x{:x}", value.unsigned_abs());
    } else if value == 0 {
        out.push('0');
    } else {
        let _ = write!(out, "0x{value:x}");
    }
}

impl fmt::Display for Spec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = String::new();
        match self.base {
            Base::Gpr(n) => out.push_str(GPR_NAMES[usize::from(n & 15)]),
            Base::Xmm(n) => {
                let _ = write!(out, "xmm{n}");
            }
            Base::Stack(n) => {
                let _ = write!(out, "s{n}");
            }
            Base::Arg(n) => {
                let _ = write!(out, "a{n}");
            }
            Base::ArgStack(n) => {
                let _ = write!(out, "as{n}");
            }
            Base::Global(rva) => {
                let _ = write!(out, "g{rva:x}");
            }
            Base::Tls(offset) => {
                let _ = write!(out, "t{offset:x}");
            }
        }
        for step in &self.steps {
            match *step {
                Step::Load { width, offset } => {
                    out.push('>');
                    out.push_str(match width {
                        Width::B8 => "",
                        Width::B4 => "4:",
                        Width::B2 => "2:",
                        Width::B1 => "1:",
                    });
                    offset_text(&mut out, offset);
                }
                Step::Add(offset) => {
                    out.push('+');
                    offset_text(&mut out, offset);
                }
                Step::Table { width, rva } => {
                    out.push('~');
                    if width == Width::B4 {
                        out.push_str("4:");
                    }
                    let _ = write!(out, "{rva:x}");
                }
            }
        }
        match &self.format {
            Format::Hex => {}
            Format::I32 => out.push_str(":i"),
            Format::Hex32 => out.push_str(":u"),
            Format::F32 => out.push_str(":f"),
            Format::F64 => out.push_str(":F"),
            Format::Str => out.push('$'),
            Format::Array { width, count } => {
                out.push('#');
                if *width == Width::B4 {
                    out.push_str("4:");
                }
                let _ = write!(out, "{count}");
            }
            Format::List {
                count,
                next,
                fields,
            } => {
                let _ = write!(out, "*{count}:");
                offset_text(&mut out, *next);
                for field in fields {
                    out.push(':');
                    out.push_str(match field.width {
                        Width::B8 => "q",
                        Width::B1 => "b",
                        Width::B2 | Width::B4 => "",
                    });
                    offset_text(&mut out, field.offset);
                }
            }
        }
        f.write_str(&out)
    }
}
