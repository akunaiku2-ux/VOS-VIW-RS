//! Structured rendering/export errors.

use bibsna_model::ModelError;
use thiserror::Error;

/// Errors from rendering and graph export.
#[derive(Debug, Error, Clone, PartialEq)]
pub enum RenderError {
    #[error("operation cancelled")]
    Cancelled,
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("export failed: {0}")]
    ExportFailed(String),
}

/// Convenience result alias.
pub type Result<T> = std::result::Result<T, RenderError>;

impl From<ModelError> for RenderError {
    fn from(err: ModelError) -> Self {
        match err {
            ModelError::Cancelled => RenderError::InvalidInput("operation cancelled".to_string()),
            ModelError::InvalidInput(m) => RenderError::InvalidInput(m),
            ModelError::LimitExceeded(m) => RenderError::ExportFailed(m),
            ModelError::Serialization(m) => RenderError::ExportFailed(m),
        }
    }
}
