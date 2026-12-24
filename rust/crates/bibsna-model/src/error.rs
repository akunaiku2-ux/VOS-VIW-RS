//! Structured error type shared by the core crates.

use thiserror::Error;

/// Error type for the domain model layer.
#[derive(Debug, Error, Clone, PartialEq)]
pub enum ModelError {
    /// The operation was cancelled through its [`crate::CancellationToken`].
    #[error("operation cancelled")]
    Cancelled,

    /// Caller supplied invalid input.
    #[error("invalid input: {0}")]
    InvalidInput(String),

    /// A configured resource limit was exceeded.
    #[error("resource limit exceeded: {0}")]
    LimitExceeded(String),

    /// (De)serialization failed at the model boundary.
    #[error("serialization error: {0}")]
    Serialization(String),
}

/// Convenience alias used across the Biblionexa crates.
pub type Result<T> = std::result::Result<T, ModelError>;
