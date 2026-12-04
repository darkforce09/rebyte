//! `rebyte c2 fpfast`: the `/fp:fast` compare-negation fold in `SSAOptimizer::SimplifyFloatCmp`.
//!
//! Every `-x CMP const` the pass matched, whether `IsProfitableReplacement` and
//! `IsSafeReplacement` accepted it, whether the fold committed (`x CMP' -const`), and each
//! `SimplifyMultiUserInstruction` on a negation. `--repro` compiles eight small cases that show
//! the rule: only a right-hand constant folds, and a negation with several users folds only when
//! every user can.

mod repro;

#[cfg(test)]
mod tests;

use std::fmt::Write as _;

use serde::Serialize;

pub use repro::{REPRO_CASES, REPRO_SOURCE, emitted_code, repro_target};

use crate::Error;
use crate::engines::c2trace::layout::{fpfast, tables};
use crate::engines::c2trace::log::{Event, EventKind, Value};
use crate::systems::c2_tools::trace::format_g;
use crate::systems::c2_tools::tracer::Probe;

/// The float-fold probe (six hooks; spec text as proven by the original trace session).
pub fn probe() -> Result<Probe, Error> {
    let op = format!("~{:x}$", tables::OPCODE_NAME);
    let first = format!(
        "rax,rax>4:8{op},r8,r12,r12>1:32,rbp>4784>4:16,rbp>4784>56,rbp>4784>56:F,rbp>4784>4:56:f,\
         rdi>1:66720,rdi>4:66712:i,tfb20>0>0>24$"
    );
    let multi = format!("rdx,rdx>4:8{op},rdx>4:8/xa1,a1>4:8{op},rax:i");
    let cold = fpfast::SIMPLIFY_FLOAT_CMP_COLD;
    Probe::new(
        "fpfast",
        &[
            (cold, fpfast::SIMPLIFY_FLOAT_CMP_NEG_CHECK - cold, &first),
            (
                cold,
                fpfast::SIMPLIFY_FLOAT_CMP_PROFITABLE_RET - cold,
                "rbp>136,rax:i,rdi>1:66720",
            ),
            (
                cold,
                fpfast::SIMPLIFY_FLOAT_CMP_SAFE_RET - cold,
                "rbp>136,rax:i",
            ),
            (
                cold,
                fpfast::SIMPLIFY_FLOAT_CMP_NEG_FOLD - cold,
                "rbp>136,r12,r12>1:32,rbp>4784>56:F,rbp>4784>4:56:f,rbp>4784>56,rdi>1:66720",
            ),
            (fpfast::SIMPLIFY_MULTI_USER, 0, &multi),
            (fpfast::SIMPLIFY_FLOAT_MATH_CMP, 0, "rdx/xa1,rax"),
        ],
    )
}

/// One matched `-x CMP const`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Attempt {
    /// Match order.
    pub seq: usize,
    /// Function being compiled.
    pub function: String,
    /// Negation tuple (address text, stable within one trace).
    pub negation: String,
    /// Compare tuple.
    pub compare: String,
    /// Condition code.
    pub condition: i64,
    /// Right-hand constant, decoded.
    pub constant: String,
    /// Inside `SimplifyMultiUserInstruction`.
    pub multi_user: u64,
    /// Multi-user count.
    pub multi_count: i64,
    /// `IsProfitableReplacement`.
    pub profitable: Option<i64>,
    /// `IsSafeReplacement`.
    pub safe: Option<i64>,
    /// Whether the fold committed.
    pub folded: bool,
}

/// One `SimplifyMultiUserInstruction` on a negation.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct MultiUser {
    /// Instruction tuple.
    pub instruction: String,
    /// Opcode name.
    pub opcode: String,
    /// Whether every user was rewritten.
    pub committed: i64,
}

/// The decoded fold trace.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct FloatFolds {
    /// Matched compares.
    pub attempts: Vec<Attempt>,
    /// Multi-user commits on negations.
    pub multi_user: Vec<MultiUser>,
    /// `SimplifyFloatMathCmp` rewrites.
    pub math_compare_rewrites: usize,
}

/// A float constant's raw bits shown the way the original report did: as a double when that is
/// plausible, else as the low 32 bits read as a float, else raw.
pub fn constant_text(raw: &Value) -> String {
    let Some(bits) = raw.as_u64() else {
        return "?".to_string();
    };
    let low = (bits & 0xffff_ffff) as u32;
    let double = f64::from_bits(bits);
    let single = f64::from(f32::from_bits(low));
    let plausible = |v: f64| v.abs() > 1e-12 && v.abs() < 1e12;
    if plausible(double) {
        format!("{} (f64=0x{bits:016x})", format_g(double, 6))
    } else if plausible(single) {
        format!(
            "{} (f32=0x{low:08x}, raw=0x{bits:016x})",
            format_g(single, 6)
        )
    } else {
        format!(
            "raw=0x{bits:016x} (lo=0x{low:08x}, hi=0x{:08x})",
            bits >> 32
        )
    }
}

/// Decodes the probe's events.
pub fn parse(events: &[Event]) -> FloatFolds {
    let mut out = FloatFolds::default();
    for event in events {
        let v = |i: usize| event.value(i);
        let attempt = |out: &mut FloatFolds| {
            let key = v(0).raw_text();
            out.attempts.iter().rposition(|a| a.negation == key)
        };
        match (event.kind, event.hook) {
            (EventKind::Entry, 0) => {
                let seq = out.attempts.len();
                out.attempts.push(Attempt {
                    seq,
                    function: v(11).as_str().unwrap_or("").to_string(),
                    negation: v(0).raw_text(),
                    compare: v(3).raw_text(),
                    condition: v(4).as_u64().map_or(-1, |c| c as i64),
                    constant: constant_text(v(6)),
                    multi_user: v(9).as_u64().unwrap_or(0),
                    multi_count: v(10).as_i64().unwrap_or(0),
                    profitable: None,
                    safe: None,
                    folded: false,
                });
            }
            (EventKind::Entry, 1) => {
                if let Some(i) = attempt(&mut out)
                    && out.attempts[i].profitable.is_none()
                {
                    out.attempts[i].profitable = Some(v(1).as_i64().unwrap_or(0) & 0xff);
                }
            }
            (EventKind::Entry, 2) => {
                if let Some(i) = attempt(&mut out)
                    && out.attempts[i].safe.is_none()
                {
                    out.attempts[i].safe = Some(v(1).as_i64().unwrap_or(0) & 0xff);
                }
            }
            (EventKind::Entry, 3) => {
                if let Some(i) = attempt(&mut out) {
                    out.attempts[i].folded = true;
                }
            }
            (EventKind::Exit, 4) => {
                let opcode = v(1).as_str().unwrap_or("").to_string();
                if opcode.to_ascii_uppercase().contains("NEG") {
                    out.multi_user.push(MultiUser {
                        instruction: v(0).raw_text(),
                        opcode,
                        committed: v(2).as_i64().unwrap_or(0) & 0xff,
                    });
                }
            }
            (EventKind::Exit, 5) if !matches!(v(1), Value::Missing) && v(1).as_u64() != Some(0) => {
                out.math_compare_rewrites += 1;
            }
            _ => {}
        }
    }
    out
}

fn option_text(value: Option<i64>) -> String {
    value.map_or_else(|| "None".to_string(), |v| v.to_string())
}

/// The report for `label`.
pub fn render(f: &FloatFolds, label: &str) -> String {
    let folded = f.attempts.iter().filter(|a| a.folded).count();
    let mut out = format!(
        "\n=== SimplifyFloatCmp (OPNEG + FCONST) Trace: {label} ===\n  Attempts matched: {} | Folded: {folded} | SimplifyFloatMathCmp rewrites: {}\n",
        f.attempts.len(),
        f.math_compare_rewrites
    );
    for a in &f.attempts {
        let status = if a.folded {
            "FOLDED"
        } else if a.profitable == Some(0) {
            "REJECT(not-profitable)"
        } else if a.safe == Some(0) {
            "REJECT(not-safe)"
        } else {
            "OTHER"
        };
        let function = if a.function.is_empty() {
            String::new()
        } else {
            let plain = a.function.split("@@").next().unwrap_or("");
            format!(" fn={}", plain.trim_start_matches('?'))
        };
        let _ = writeln!(
            out,
            "  #{:2}{function} neg={} cmp={} cc=0x{:02x} rhs={:34} multi={}(n={}) prof={} safe={} -> {status}",
            a.seq,
            a.negation,
            a.compare,
            a.condition,
            a.constant,
            a.multi_user,
            a.multi_count,
            option_text(a.profitable),
            option_text(a.safe)
        );
    }
    if !f.multi_user.is_empty() {
        let _ = writeln!(
            out,
            "  SimplifyMultiUserInstruction on OPNEG ({} calls):",
            f.multi_user.len()
        );
        for m in &f.multi_user {
            let _ = writeln!(
                out,
                "    insn={} op={} -> committed={}",
                m.instruction, m.opcode, m.committed
            );
        }
    }
    out
}
