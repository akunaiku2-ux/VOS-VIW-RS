//! Structured NLP errors.

use bibsna_model::ModelError;
use thiserror::Error;

/// Errors from tokenization/thesaurus operations.
#[derive(Debug, Error, Clone, PartialEq)]
pub enum NlpError {
    #[error("operation cancelled")]
    Cancelled,
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// Thesaurus contains a mapping cycle (a → b → a).
    #[error("circular thesaurus mapping involving '{0}'")]
    CircularThesaurus(String),
    /// The same label maps to two different replacements.
    #[error("conflicting thesaurus mapping for '{0}'")]
    ConflictingThesaurus(String),
}

/// Convenience result alias.
pub type Result<T> = std::result::Result<T, NlpError>;

impl From<ModelError> for NlpError {
    fn from(err: ModelError) -> Self {
        match err {
            ModelError::Cancelled => NlpError::Cancelled,
            ModelError::InvalidInput(m) => NlpError::InvalidInput(m),
            ModelError::LimitExceeded(m) => NlpError::InvalidInput(m),
            ModelError::Serialization(m) => NlpError::InvalidInput(m),
        }
    }
}
