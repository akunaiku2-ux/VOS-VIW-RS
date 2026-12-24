//! Structured statistics errors.

use bibsna_model::ModelError;
use thiserror::Error;

/// Errors from bibliometric statistics.
#[derive(Debug, Error, Clone, PartialEq)]
pub enum StatsError {
    #[error("operation cancelled")]
    Cancelled,
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("insufficient data: {0}")]
    InsufficientData(String),
}

/// Convenience result alias.
pub type Result<T> = std::result::Result<T, StatsError>;

impl From<ModelError> for StatsError {
    fn from(err: ModelError) -> Self {
        match err {
            ModelError::Cancelled => StatsError::Cancelled,
            ModelError::InvalidInput(m) => StatsError::InvalidInput(m),
            ModelError::LimitExceeded(m) => StatsError::InvalidInput(m),
            ModelError::Serialization(m) => StatsError::InvalidInput(m),
        }
    }
}
