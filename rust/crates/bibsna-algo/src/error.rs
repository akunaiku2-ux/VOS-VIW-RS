//! Structured algorithm errors.

use bibsna_model::ModelError;
use thiserror::Error;

/// Errors from graph algorithms.
#[derive(Debug, Error, Clone, PartialEq)]
pub enum AlgoError {
    #[error("operation cancelled")]
    Cancelled,
    #[error("invalid graph: {0}")]
    InvalidGraph(String),
    #[error("invalid weight: {0}")]
    InvalidWeight(String),
    #[error("invalid parameter: {0}")]
    InvalidParameter(String),
    #[error("resource limit exceeded: {0}")]
    LimitExceeded(String),
    #[error("iteration did not converge")]
    NotConverged,
}

/// Convenience result alias.
pub type Result<T> = std::result::Result<T, AlgoError>;

impl From<ModelError> for AlgoError {
    fn from(err: ModelError) -> Self {
        match err {
            ModelError::Cancelled => AlgoError::Cancelled,
            ModelError::InvalidInput(m) => AlgoError::InvalidGraph(m),
            ModelError::LimitExceeded(m) => AlgoError::LimitExceeded(m),
            ModelError::Serialization(m) => AlgoError::InvalidGraph(m),
        }
    }
}
