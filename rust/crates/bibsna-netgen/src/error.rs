//! Structured netgen errors.

use bibsna_model::ModelError;
use thiserror::Error;

/// Errors from network generation.
#[derive(Debug, Error, Clone, PartialEq)]
pub enum NetgenError {
    #[error("operation cancelled")]
    Cancelled,
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("resource limit exceeded: {0}")]
    LimitExceeded(String),
}

/// Convenience result alias.
pub type Result<T> = std::result::Result<T, NetgenError>;

impl From<ModelError> for NetgenError {
    fn from(err: ModelError) -> Self {
        match err {
            ModelError::Cancelled => NetgenError::Cancelled,
            ModelError::InvalidInput(m) => NetgenError::InvalidInput(m),
            ModelError::LimitExceeded(m) => NetgenError::LimitExceeded(m),
            ModelError::Serialization(m) => NetgenError::InvalidInput(m),
        }
    }
}
