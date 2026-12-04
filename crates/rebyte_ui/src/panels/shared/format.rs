//! Display formatting helpers for timestamps, integers, durations, dollar amounts, and model labels.

use chrono::TimeZone;

/// Formats a signed integer with thousands separators.
pub(crate) fn fmt_int(n: i64) -> String {
    let formatted = rebyte_core::number_text::commas(n.unsigned_abs());
    if n < 0 {
        format!("-{formatted}")
    } else {
        formatted
    }
}

/// Formats a Unix timestamp as local `HH:MM:SS`.
pub(crate) fn clock(unix: i64) -> String {
    chrono::Local
        .timestamp_opt(unix, 0)
        .single()
        .map(|t| t.format("%H:%M:%S").to_string())
        .unwrap_or_default()
}

/// Formats a non-negative duration as `"41 s"`, `"3 m 10 s"`, or `"2 h 05 m"`.
pub(crate) fn elapsed(secs: i64) -> String {
    let secs = secs.max(0);
    if secs < 60 {
        format!("{secs} s")
    } else if secs < 3600 {
        format!("{} m {:02} s", secs / 60, secs % 60)
    } else {
        format!("{} h {:02} m", secs / 3600, (secs % 3600) / 60)
    }
}

/// Formats a USD amount with magnitude-appropriate precision.
pub(crate) fn money(usd: f64) -> String {
    if usd <= 0.0 {
        "$0".to_string()
    } else if usd >= 100.0 {
        format!("${usd:.0}")
    } else if usd >= 1.0 {
        format!("${usd:.2}")
    } else {
        format!("${usd:.3}")
    }
}

/// Shortens model identifiers such as `muse-spark-1.3-contributor:low` to `muse low`.
pub(crate) fn short_model(model: &str) -> String {
    let (base, effort) = match model.split_once(':') {
        Some((b, e)) => (b, Some(e)),
        None => (model, None),
    };
    let name = ["fable", "opus", "sonnet", "haiku", "muse", "gemini", "gpt"]
        .into_iter()
        .find(|n| base.contains(n))
        .unwrap_or(base);
    match effort {
        Some(e) => format!("{name} {e}"),
        None => name.to_string(),
    }
}
