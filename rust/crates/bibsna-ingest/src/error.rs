//! Structured ingestion errors (docs/contracts/events-and-errors.md).

use bibsna_model::ModelError;
use thiserror::Error;

/// Errors returned by parsers and the OpenAlex client.
#[derive(Debug, Error)]
pub enum IngestError {
    /// The caller cancelled via [`bibsna_model::CancellationToken`].
    #[error("operation cancelled")]
    Cancelled,

    /// A configured resource limit was exceeded.
    #[error("resource limit exceeded: {0}")]
    LimitExceeded(String),

    /// Caller supplied invalid input (bad URL, bad id shape, ...).
    #[error("invalid input: {0}")]
    InvalidInput(String),

    /// Format parse failure at (optional) line.
    #[error("parse error{line_info}: {message}", line_info = line.map(|l| format!(" at line {l}")).unwrap_or_default())]
    Parse {
        line: Option<usize>,
        message: String,
    },

    /// JSON decoding failure.
    #[error("json error: {0}")]
    Json(String),

    /// HTTP transport failure (no secret material in the message).
    #[error("network error: {0}")]
    Network(String),

    /// Unexpected HTTP status code.
    #[error("http status {0}")]
    HttpStatus(u16),

    /// The URL is outside the fixed OpenAlex allowlist (SSRF guard).
    #[error("url not allowed: {0}")]
    InvalidUrl(String),

    /// Response body exceeded the configured byte limit.
    #[error("response too large")]
    ResponseTooLarge,
}

/// Convenience result alias.
pub type Result<T> = std::result::Result<T, IngestError>;

impl IngestError {
    /// Parse error with a 1-based line number.
    pub fn at_line(line: usize, message: impl Into<String>) -> Self {
        Self::Parse {
            line: Some(line),
            message: message.into(),
        }
    }

    /// Parse error without line context.
    pub fn parse(message: impl Into<String>) -> Self {
        Self::Parse {
            line: None,
            message: message.into(),
        }
    }
}

impl From<ModelError> for IngestError {
    fn from(err: ModelError) -> Self {
        match err {
            ModelError::Cancelled => IngestError::Cancelled,
            ModelError::LimitExceeded(m) => IngestError::LimitExceeded(m),
            ModelError::InvalidInput(m) => IngestError::InvalidInput(m),
            ModelError::Serialization(m) => IngestError::Json(m),
        }
    }
}

impl From<std::io::Error> for IngestError {
    fn from(err: std::io::Error) -> Self {
        IngestError::Network(err.to_string())
    }
}
