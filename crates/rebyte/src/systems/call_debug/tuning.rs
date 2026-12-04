//! `inspect tuning`: groups `calls` rows by chosen dimensions and computes the rates that
//! compare providers, models, efforts, size bands, ladder steps and profiles.
//!
//! Every figure is a plain count over the filtered rows, so it can be checked with SQL:
//! `calls` = rows; `accepted` = rows with `accepted = 1`; first try = rows with `run_seq = 1`;
//! attempts to accept = mean `run_seq` of accepted rows; tokens = input + output tokens;
//! errors = `outcome = 'call-error'`; truncated = `outcome = 'truncated'`.

use std::collections::BTreeMap;

use rebyte_core::size_bands::SizeBand;
use rebyte_storage::CallRecord;
use serde::Serialize;

/// A dimension rows are grouped by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dim {
    Provider,
    Model,
    Effort,
    Band,
    Step,
    Profile,
}

impl Dim {
    /// The dimension's name in `--by`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Provider => "provider",
            Self::Model => "model",
            Self::Effort => "effort",
            Self::Band => "band",
            Self::Step => "step",
            Self::Profile => "profile",
        }
    }

    /// Parses a comma-separated `--by` list.
    pub fn parse_list(text: &str) -> Result<Vec<Self>, String> {
        text.split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(|part| {
                [
                    Self::Provider,
                    Self::Model,
                    Self::Effort,
                    Self::Band,
                    Self::Step,
                    Self::Profile,
                ]
                .into_iter()
                .find(|dim| dim.as_str() == part)
                .ok_or_else(|| {
                    format!(
                        "unknown --by dimension `{part}` (provider, model, effort, band, step, profile)"
                    )
                })
            })
            .collect()
    }

    fn value(self, row: &CallRecord, bands: &[SizeBand]) -> String {
        let text = |value: &Option<String>| value.clone().unwrap_or_else(|| "-".to_string());
        match self {
            Self::Provider => text(&row.provider),
            Self::Model => row.model.clone(),
            Self::Effort => text(&row.effort),
            Self::Band => row
                .bytes
                .and_then(|bytes| band_of(bytes, bands))
                .unwrap_or_else(|| "-".to_string()),
            Self::Step => row
                .step_index
                .map_or_else(|| "-".to_string(), |step| step.to_string()),
            Self::Profile => row.profile_hash.as_deref().map_or_else(
                || "-".to_string(),
                |hash| hash[..12.min(hash.len())].to_string(),
            ),
        }
    }
}

/// The first whole-engine band whose `[min_bytes, max_bytes)` range holds `bytes`.
fn band_of(bytes: u64, bands: &[SizeBand]) -> Option<String> {
    bands
        .iter()
        .find(|band| band.all_engine && band.min_bytes <= bytes && bytes < band.max_bytes)
        .map(|band| band.id.clone())
}

/// Calls and accepted calls of one ladder step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct StepCounts {
    pub calls: u64,
    pub accepted: u64,
}

/// Figures of one group.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct TuningRow {
    /// Dimension name to value.
    pub key: BTreeMap<String, String>,
    pub calls: u64,
    pub accepted: u64,
    pub first_tries: u64,
    pub first_try_accepted: u64,
    pub first_try_pass_rate: Option<f64>,
    /// Per ladder step (`-` when the row has none).
    pub steps: BTreeMap<String, StepCounts>,
    pub attempts_to_accept: Option<f64>,
    pub tokens: u64,
    pub tokens_per_accepted: Option<f64>,
    pub cost_usd: f64,
    pub cost_per_accepted: Option<f64>,
    pub errors: u64,
    pub truncated: u64,
    pub error_rate: Option<f64>,
    pub truncation_rate: Option<f64>,
    #[serde(skip)]
    accepted_run_seq_sum: u64,
}

fn ratio(numerator: f64, denominator: u64) -> Option<f64> {
    (denominator > 0).then(|| numerator / denominator as f64)
}

/// Groups `rows` by `dims` and computes each group's figures, groups in key order.
pub fn aggregate(rows: &[CallRecord], dims: &[Dim], bands: &[SizeBand]) -> Vec<TuningRow> {
    let mut groups: BTreeMap<Vec<String>, TuningRow> = BTreeMap::new();
    for row in rows {
        let values: Vec<String> = dims.iter().map(|dim| dim.value(row, bands)).collect();
        let group = groups.entry(values.clone()).or_insert_with(|| TuningRow {
            key: dims
                .iter()
                .zip(&values)
                .map(|(dim, value)| (dim.as_str().to_string(), value.clone()))
                .collect(),
            ..TuningRow::default()
        });
        let accepted = row.accepted == Some(true);
        group.calls += 1;
        if accepted {
            group.accepted += 1;
            group.accepted_run_seq_sum += row.run_seq.unwrap_or(0).max(0) as u64;
        }
        if row.run_seq == Some(1) {
            group.first_tries += 1;
            if accepted {
                group.first_try_accepted += 1;
            }
        }
        let step = row
            .step_index
            .map_or_else(|| "-".to_string(), |step| step.to_string());
        let step_counts = group.steps.entry(step).or_default();
        step_counts.calls += 1;
        if accepted {
            step_counts.accepted += 1;
        }
        group.tokens +=
            (row.input_tokens.unwrap_or(0) + row.output_tokens.unwrap_or(0)).max(0) as u64;
        group.cost_usd += row.cost_usd.unwrap_or(0.0);
        match row.outcome.as_str() {
            "call-error" => group.errors += 1,
            "truncated" => group.truncated += 1,
            _ => {}
        }
    }
    groups
        .into_values()
        .map(|mut group| {
            group.first_try_pass_rate = ratio(group.first_try_accepted as f64, group.first_tries);
            group.attempts_to_accept = ratio(group.accepted_run_seq_sum as f64, group.accepted);
            group.tokens_per_accepted = ratio(group.tokens as f64, group.accepted);
            group.cost_per_accepted = ratio(group.cost_usd, group.accepted);
            group.error_rate = ratio(group.errors as f64, group.calls);
            group.truncation_rate = ratio(group.truncated as f64, group.calls);
            group
        })
        .collect()
}
