//! Errors of model references and ladders checked against the catalog.

use super::ids::ProviderId;

/// A model reference or ladder that does not match the compiled catalog.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum CatalogError {
    #[error("model `{given}` is not of the form provider/model[:effort]")]
    Syntax { given: String },
    #[error("unknown provider `{given}` (valid: {})", valid.join(", "))]
    UnknownProvider {
        given: String,
        valid: Vec<&'static str>,
    },
    #[error(
        "unknown model `{given}` for provider `{provider}` (valid: {})",
        list_or_none(valid)
    )]
    UnknownModel {
        provider: ProviderId,
        given: String,
        valid: Vec<&'static str>,
    },
    #[error(
        "effort `{given}` is not supported by `{model}` (valid: {})",
        list_or_none(valid)
    )]
    UnknownEffort {
        model: String,
        given: String,
        valid: Vec<&'static str>,
    },
    #[error("unknown ladder `{given}` (valid: {})", list_or_none(valid))]
    UnknownLadder { given: String, valid: Vec<String> },
    #[error("ladder `{ladder}`, {place}: {source}")]
    InLadder {
        ladder: String,
        place: String,
        source: Box<CatalogError>,
    },
    #[error("ladder `{ladder}`: {problem}")]
    BadLadder { ladder: String, problem: String },
}

fn list_or_none<T: AsRef<str>>(items: &[T]) -> String {
    if items.is_empty() {
        "none".to_string()
    } else {
        items
            .iter()
            .map(AsRef::as_ref)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

impl From<CatalogError> for crate::Error {
    fn from(value: CatalogError) -> Self {
        Self::Service(value.to_string())
    }
}
