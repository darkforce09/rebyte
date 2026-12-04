//! Catalog models and `provider/model[:effort]` references to them.

use std::fmt;
use std::sync::Mutex;

use super::error::CatalogError;
use super::ids::{Effort, ProviderId};
use super::resolve::resolve;
use super::tuning::Tuning;
use crate::engines::llm::providers;

/// One model of a provider's compiled table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Model {
    /// Catalog name used in model references (`sonnet`).
    pub name: &'static str,
    /// Model id the backend is sent.
    pub backend_id: &'static str,
    /// Overrides for every call to this model.
    pub tuning: Tuning,
    /// Supported efforts with their own overrides.
    pub efforts: &'static [(Effort, Tuning)],
}

impl Model {
    /// The overrides of `effort`, or `None` when the model does not support it.
    pub fn effort_tuning(&self, effort: Effort) -> Option<&'static Tuning> {
        self.efforts
            .iter()
            .find(|(candidate, _)| *candidate == effort)
            .map(|(_, tuning)| tuning)
    }

    /// Supported efforts in table order.
    pub fn effort_names(&self) -> Vec<&'static str> {
        self.efforts
            .iter()
            .map(|(effort, _)| effort.as_str())
            .collect()
    }
}

/// A validated `provider/model[:effort]` reference into the catalog.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelRef {
    pub provider: ProviderId,
    pub model: &'static Model,
    /// `None` leaves the effort to the backend.
    pub effort: Option<Effort>,
}

impl ModelRef {
    /// Parses `provider/model[:effort]`, checking each part against the catalog.
    pub fn parse(text: &str) -> Result<Self, CatalogError> {
        let Some((provider_text, rest)) = text.split_once('/') else {
            return Err(CatalogError::Syntax {
                given: text.to_string(),
            });
        };
        let provider =
            ProviderId::parse(provider_text).ok_or_else(|| CatalogError::UnknownProvider {
                given: provider_text.to_string(),
                valid: ProviderId::ALL.iter().map(|id| id.as_str()).collect(),
            })?;
        let (model_text, effort_text) = match rest.split_once(':') {
            Some((model, effort)) => (model, Some(effort)),
            None => (rest, None),
        };
        let model = provider
            .model(model_text)
            .ok_or_else(|| CatalogError::UnknownModel {
                provider,
                given: model_text.to_string(),
                valid: provider.models().iter().map(|model| model.name).collect(),
            })?;
        let effort = match effort_text {
            None => None,
            Some(effort_text) => {
                let effort = Effort::parse(effort_text)
                    .filter(|effort| model.effort_tuning(*effort).is_some())
                    .ok_or_else(|| CatalogError::UnknownEffort {
                        model: format!("{provider}/{}", model.name),
                        given: effort_text.to_string(),
                        valid: model.effort_names(),
                    })?;
                Some(effort)
            }
        };
        Ok(Self {
            provider,
            model,
            effort,
        })
    }

    /// The model string the provider's adapter receives: the backend id with the effort
    /// appended the way that backend expects it (`sonnet:low`, `gemini-4-hydrogen-low`).
    pub fn backend_model(&self) -> String {
        providers::provider(self.provider).backend_model(self.model, self.effort)
    }

    /// The catalog reference `provider` sends as `backend_model`. A string outside the catalog
    /// becomes a model of that id with no overrides and no efforts, interned once per string.
    pub fn from_backend(provider: ProviderId, backend_model: &str) -> Self {
        let known = provider.models().iter().find_map(|model| {
            let efforts = model.efforts.iter().map(|(effort, _)| Some(*effort));
            std::iter::once(None)
                .chain(efforts)
                .map(|effort| Self {
                    provider,
                    model,
                    effort,
                })
                .find(|model_ref| model_ref.backend_model() == backend_model)
        });
        known.unwrap_or_else(|| Self {
            provider,
            model: interned_model(backend_model),
            effort: None,
        })
    }

    /// Name of the quota group whose failures pause this model's calls.
    pub fn quota_group(&self) -> String {
        super::resolve::quota_group_name(self.provider, resolve(self).quota_group)
    }
}

/// A model outside the catalog whose name and backend id are `backend_id`.
fn interned_model(backend_id: &str) -> &'static Model {
    static MODELS: Mutex<Vec<&'static Model>> = Mutex::new(Vec::new());
    let mut models = MODELS.lock().unwrap_or_else(|error| error.into_inner());
    if let Some(model) = models.iter().find(|model| model.backend_id == backend_id) {
        return model;
    }
    let id: &'static str = Box::leak(backend_id.to_string().into_boxed_str());
    let model: &'static Model = Box::leak(Box::new(Model {
        name: id,
        backend_id: id,
        tuning: Tuning::INHERIT,
        efforts: &[],
    }));
    models.push(model);
    model
}

impl fmt::Display for ModelRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.provider, self.model.name)?;
        if let Some(effort) = self.effort {
            write!(f, ":{effort}")?;
        }
        Ok(())
    }
}
