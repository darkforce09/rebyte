//! Deterministic MSVC 14.43 compiler-insight miner over `telemetry.db::calls`.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rebyte_storage::{CallRecord, CompilerInsightRecord, Database, TraceKind};
use serde::Deserialize;

/// Minimum number of distinct `(failed -> accepted)` transitions required before a mined rule
/// is stored in `cache.compiler_insights`.
pub const DEFAULT_MIN_SUPPORT: u64 = 2;

/// Maximum representative example addresses retained per mined insight.
const MAX_EXAMPLE_ADDRS: usize = 8;

#[derive(Debug, Clone, Copy)]
struct PatternSpec {
    key: &'static str,
    default_divergence: &'static str,
    msvc_pattern: &'static str,
    fix_hint: &'static str,
}

const PATTERN_CATALOG: [PatternSpec; 8] = [
    PatternSpec {
        key: "signed_vs_unsigned_cmp",
        default_divergence: "differs",
        msvc_pattern: "Signed vs unsigned comparison or shift emits jl/jge/sar instead of jb/jae/shr",
        fix_hint: "Match loop counter and comparison signedness (int vs unsigned int/size_t) and unsigned literal suffixes (0u) to the assembly jump/shift opcodes.",
    },
    PatternSpec {
        key: "pointer_aliasing_hoist",
        default_divergence: "write",
        msvc_pattern: "MSVC /O2 hoists or caches a member load across an aliasing store",
        fix_hint: "Break alias/hoist mismatches by pinning reloaded fields with `(&p->field)[0]` or splitting intermediate loads into an explicit local temporary.",
    },
    PatternSpec {
        key: "noinline_tail_call",
        default_divergence: "breaks-accepted",
        msvc_pattern: "MSVC /O2 inlines a newly added helper into settled siblings or folds a call into a tail-jump",
        fix_hint: "Mark functions called by same-TU settled siblings with `__declspec(noinline)` and avoid unintended tail-call shapes when assembly uses `call` + `ret`.",
    },
    PatternSpec {
        key: "float_fp_fast_order",
        default_divergence: "return",
        msvc_pattern: "SSE scalar /fp:fast reassociation, operand order, or -0.0/NaN branch polarity differs",
        fix_hint: "Preserve exact float/double operand order in `addss`/`mulss`/`ucomiss`, keep `f` suffixes on float literals, and match `min`/`max` ternary branch polarity.",
    },
    PatternSpec {
        key: "struct_field_offset",
        default_divergence: "write",
        msvc_pattern: "Struct member displacement or padding offset drifts from the binary layout",
        fix_hint: "Declare class fields at exact byte offsets matching `[reg+disp]` displacements (with explicit byte padding where needed) rather than guessing field sizes.",
    },
    PatternSpec {
        key: "calling_conv_arity",
        default_divergence: "call",
        msvc_pattern: "Callee parameter count, Win64 register signature, or same-TU extern overload clashes",
        fix_hint: "Match every callee's exact arity and Win64 argument register types (`rcx`/`rdx`/`r8`/`r9`, `xmm0`..`xmm3`) and keep same-TU `extern` declarations identical.",
    },
    PatternSpec {
        key: "switch_vs_if_chain",
        default_divergence: "not-covered",
        msvc_pattern: "Dense `switch` jump-table vs cascading `if`/`else if` alters branch targets or coverage",
        fix_hint: "Use `switch` when assembly indexes a jump table and cascading `if`/`else if` (with matching branch polarity) when assembly chains `cmp`/`je` checks.",
    },
    PatternSpec {
        key: "interlocked_atomic_order",
        default_divergence: "call",
        msvc_pattern: "Atomic reference-count or lock sequence emits `lock dec` vs `lock xadd`",
        fix_hint: "Choose `_InterlockedDecrement`/`_InterlockedIncrement` for `lock dec`/`inc` and `_InterlockedExchangeAdd(ptr, -1/1)` when assembly uses `lock xadd`.",
    },
];

#[derive(Debug, Default, Deserialize)]
struct DiffSummaryPeek {
    #[serde(default)]
    offset_imm: usize,
    #[serde(default)]
    target: usize,
    #[serde(default)]
    missing: usize,
    #[serde(default)]
    extra: usize,
}

fn spec_for(key: &str) -> Option<&'static PatternSpec> {
    PATTERN_CATALOG.iter().find(|spec| spec.key == key)
}

fn is_accepted_call(call: &CallRecord) -> bool {
    call.accepted == Some(true) || matches!(call.outcome.as_str(), "identical" | "equivalent")
}

fn is_mineable_failure(call: &CallRecord) -> bool {
    if is_accepted_call(call) {
        return false;
    }
    !matches!(
        call.outcome.as_str(),
        "call-error" | "truncated" | "not-scored" | "timeout" | ""
    )
}

pub(super) fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| haystack.contains(needle))
}

fn contains_word(haystack: &str, word: &str) -> bool {
    if word.is_empty() {
        return false;
    }
    let bytes = haystack.as_bytes();
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut start = 0;
    while let Some(rel) = haystack[start..].find(word) {
        let at = start + rel;
        let end = at + word.len();
        let before_ok = at == 0 || !is_word(bytes[at - 1]);
        let after_ok = end == bytes.len() || !is_word(bytes[end]);
        if before_ok && after_ok {
            return true;
        }
        start = at + word.len();
    }
    false
}

fn contains_any_word(haystack: &str, words: &[&str]) -> bool {
    words.iter().any(|w| contains_word(haystack, w))
}

fn parse_diff_summary(raw: Option<&str>) -> DiffSummaryPeek {
    raw.and_then(|json| serde_json::from_str::<DiffSummaryPeek>(json).ok())
        .unwrap_or_default()
}

/// Classifies one failing telemetry call (with optional feedback text) into a canonical MSVC 14.43
/// pattern key, or `None` when the failure carries no actionable compiler signal.
pub(crate) fn classify_failed_call(
    call: &CallRecord,
    feedback_text: Option<&str>,
) -> Option<&'static str> {
    let outcome = call.outcome.to_ascii_lowercase();
    let div = call
        .divergence_kind
        .as_deref()
        .unwrap_or("")
        .to_ascii_lowercase();
    let err = call
        .error_text
        .as_deref()
        .unwrap_or("")
        .to_ascii_lowercase();
    let fb = feedback_text.unwrap_or("").to_ascii_lowercase();
    let combined = format!("{outcome} {div} {err} {fb}");
    let diff = parse_diff_summary(call.diff_summary_json.as_deref());

    if outcome == "breaks-accepted"
        || contains_any(
            &combined,
            &["noinline", "tail-call", "tail call", "inlined into"],
        )
    {
        return Some("noinline_tail_call");
    }

    if outcome == "extern-signature-clash"
        || contains_any_word(&combined, &["arity", "c2660", "c2664", "c2661"])
        || contains_any(
            &combined,
            &[
                "extern-signature-clash",
                "overload",
                "calling convention",
                "too many arguments",
                "too few arguments",
            ],
        )
    {
        return Some("calling_conv_arity");
    }

    if contains_any_word(&combined, &["atomic"])
        || contains_any(
            &combined,
            &[
                "interlocked",
                "lock xadd",
                "lock dec",
                "lock inc",
                "lock cmpxchg",
            ],
        )
    {
        return Some("interlocked_atomic_order");
    }

    if contains_any_word(&combined, &["float", "double", "ieee", "nan"])
        || contains_any(
            &combined,
            &[
                "xmm", "fp:fast", "addss", "subss", "mulss", "divss", "sqrtss", "minss", "maxss",
                "ucomiss", "comiss", "ucomisd", "comisd", "cvtsi2ss",
            ],
        )
    {
        return Some("float_fp_fast_order");
    }

    if contains_any_word(
        &combined,
        &[
            "unsigned",
            "signedness",
            "movsxd",
            "cdq",
            "jl",
            "jge",
            "jb",
            "jae",
            "jg",
            "jle",
            "ja",
            "jbe",
            "sar",
            "shr",
        ],
    ) || contains_any(&combined, &["sign-ext", "sign extend", "zero-ext"])
    {
        return Some("signed_vs_unsigned_cmp");
    }

    if contains_any(
        &combined,
        &[
            "alias",
            "hoist",
            "reloaded",
            "reload",
            "(&",
            "volatile",
            "register pressure",
        ],
    ) {
        return Some("pointer_aliasing_hoist");
    }

    if contains_any_word(&combined, &["switch", "branch"])
        || contains_any(&combined, &["jump table", "if-chain", "if/else"])
        || outcome == "not-covered"
    {
        return Some("switch_vs_if_chain");
    }

    if contains_any(
        &combined,
        &["offset", "padding", "struct layout", "field layout"],
    ) || diff.offset_imm > 0
    {
        return Some("struct_field_offset");
    }

    if diff.target > 0 || (diff.missing > 0 && diff.extra > 0 && outcome.starts_with("differs")) {
        return Some("switch_vs_if_chain");
    }

    match div.as_str() {
        "call" => Some("calling_conv_arity"),
        "write" | "fault" => Some("struct_field_offset"),
        "stack" => Some("noinline_tail_call"),
        "return" | "register" | "flags" => Some("signed_vs_unsigned_cmp"),
        "hang" => Some("pointer_aliasing_hoist"),
        _ if outcome == "no-build" => Some("calling_conv_arity"),
        _ => None,
    }
}

#[derive(Default)]
struct PatternBucket {
    recovered: u64,
    total_episodes: u64,
    example_addrs: BTreeSet<u64>,
    div_counts: BTreeMap<String, u64>,
}

/// Mines recurring `(failed_call -> later_accepted_call)` recovery patterns on the same address
/// from `calls` and optional per-call `feedbacks` text (`call_id -> feedback`).
///
/// Only patterns with `support_count >= min_support` are returned, ordered deterministically by
/// `support_count DESC, confidence DESC, pattern_key ASC`.
pub fn mine_from_calls(
    calls: &[CallRecord],
    feedbacks: &HashMap<i64, String>,
    min_support: u64,
    now: i64,
) -> Vec<CompilerInsightRecord> {
    let mut by_addr: BTreeMap<u64, Vec<&CallRecord>> = BTreeMap::new();
    for call in calls {
        if let Some(addr) = call.address {
            by_addr.entry(addr).or_default().push(call);
        }
    }

    let mut buckets: BTreeMap<&'static str, PatternBucket> = BTreeMap::new();

    for (addr, mut seq) in by_addr {
        seq.sort_by_key(|c| (c.logged_at, c.id.unwrap_or(0)));
        // Patterns observed in the current unaccepted attempt run on `addr`.
        let mut pending: BTreeMap<&'static str, String> = BTreeMap::new();

        for call in seq {
            if is_accepted_call(call) {
                for (key, div_label) in std::mem::take(&mut pending) {
                    let bucket = buckets.entry(key).or_default();
                    bucket.recovered += 1;
                    bucket.total_episodes += 1;
                    bucket.example_addrs.insert(addr);
                    *bucket.div_counts.entry(div_label).or_default() += 1;
                }
            } else if is_mineable_failure(call) {
                let fb = call
                    .id
                    .and_then(|id| feedbacks.get(&id))
                    .map(String::as_str);
                if let Some(key) = classify_failed_call(call, fb) {
                    let div_label = call
                        .divergence_kind
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .unwrap_or(call.outcome.as_str())
                        .to_string();
                    pending.entry(key).or_insert(div_label);
                }
            }
        }

        // Unrecovered trailing failures still contribute to the confidence denominator.
        for (key, _) in pending {
            buckets.entry(key).or_default().total_episodes += 1;
        }
    }

    let mut out = Vec::new();
    for (key, bucket) in buckets {
        if bucket.recovered < min_support {
            continue;
        }
        let Some(spec) = spec_for(key) else {
            continue;
        };
        let denom = bucket.total_episodes.max(bucket.recovered).max(1) as f64;
        let confidence = ((bucket.recovered as f64 / denom) * 1_000.0).round() / 1_000.0;
        let divergence_kind = bucket
            .div_counts
            .into_iter()
            .max_by(|(k1, c1), (k2, c2)| c1.cmp(c2).then_with(|| k2.cmp(k1)))
            .map(|(k, _)| k)
            .unwrap_or_else(|| spec.default_divergence.to_string());
        let example_addrs: Vec<u64> = bucket
            .example_addrs
            .into_iter()
            .take(MAX_EXAMPLE_ADDRS)
            .collect();
        out.push(CompilerInsightRecord {
            id: None,
            pattern_key: spec.key.to_string(),
            divergence_kind,
            msvc_pattern: spec.msvc_pattern.to_string(),
            fix_hint: spec.fix_hint.to_string(),
            support_count: bucket.recovered,
            confidence,
            example_addrs,
            updated_at: now,
        });
    }

    out.sort_by(|a, b| {
        b.support_count
            .cmp(&a.support_count)
            .then_with(|| b.confidence.total_cmp(&a.confidence))
            .then_with(|| a.pattern_key.cmp(&b.pattern_key))
    });
    out
}

/// Mines compiler insights from `telemetry.calls` (plus stored feedback traces when present) and
/// atomically updates ephemeral `cache.compiler_insights` without touching `state.db::ops`.
pub fn mine_from_db(
    db: &Database,
    min_support: u64,
    now: i64,
) -> Result<Vec<CompilerInsightRecord>, rebyte_storage::Error> {
    let calls = db.calls().list_filtered(&Default::default())?;
    let mut feedbacks = HashMap::new();
    for call in &calls {
        if !is_mineable_failure(call) {
            continue;
        }
        if let Some(call_id) = call.id
            && let Ok(Some(bytes)) = db.traces().text(call_id, TraceKind::Feedback)
            && let Ok(text) = String::from_utf8(bytes)
        {
            feedbacks.insert(call_id, text);
        }
    }
    let mined = mine_from_calls(&calls, &feedbacks, min_support, now);
    db.compiler_insights().replace_all(&mined)?;
    db.compiler_insights().list(None)
}
