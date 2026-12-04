//! Four-layer profile resolution (global, provider, model, effort) and the profile hash.

use super::global::GLOBAL;
use super::ids::ProviderId;
use super::model::ModelRef;
use super::tuning::{Layer, Profile, Sources, Tuning};
use super::values::QuotaGroup;
use crate::engines::llm::example_retrieval::sha256_hex;

/// The layers of `model_ref` above [`GLOBAL`], lowest first.
fn layers(model_ref: &ModelRef) -> [(Tuning, Layer); 3] {
    let effort = model_ref
        .effort
        .and_then(|effort| model_ref.model.effort_tuning(effort))
        .copied()
        .unwrap_or(Tuning::INHERIT);
    [
        (model_ref.provider.defaults(), Layer::Provider),
        (model_ref.model.tuning, Layer::Model),
        (effort, Layer::Effort),
    ]
}

/// Resolves the settings of `model_ref`; a later layer wins.
pub fn resolve(model_ref: &ModelRef) -> Profile {
    layers(model_ref)
        .iter()
        .fold(GLOBAL, |profile, (tuning, _)| profile.overlay(tuning))
}

/// Resolves the settings of `model_ref` and the layer each field came from.
pub fn resolve_with_sources(model_ref: &ModelRef) -> (Profile, Sources) {
    let mut sources = Sources::GLOBAL;
    let mut profile = GLOBAL;
    for (tuning, layer) in layers(model_ref) {
        profile = profile.overlay(&tuning);
        sources.record(&tuning, layer);
    }
    (profile, sources)
}

impl Profile {
    /// SHA-256 of the profile's JSON form as lowercase hex. Prompt fields contribute the
    /// hash of their text, so editing a referenced prompt changes this hash.
    pub fn sha256(&self) -> String {
        sha256_hex(&serde_json::to_string(self).unwrap_or_default())
    }
}

/// Name of the quota group `group` stands for under `provider`.
pub(super) fn quota_group_name(provider: ProviderId, group: QuotaGroup) -> String {
    match group {
        QuotaGroup::Provider => provider.as_str().to_string(),
        QuotaGroup::Named(name) => name.to_string(),
    }
}

/// Quota group of the catalog model `provider` sends as `backend_model`; a model string outside
/// the catalog gets the provider's default group.
pub fn backend_quota_group(provider: ProviderId, backend_model: &str) -> String {
    ModelRef::from_backend(provider, backend_model).quota_group()
}
