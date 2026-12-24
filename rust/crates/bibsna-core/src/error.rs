//! Structured facade errors (transparent wrappers over crate errors).

use thiserror::Error;

/// Errors surfaced by [`crate::BibSnaEngine`].
#[derive(Debug, Error)]
pub enum CoreError {
    #[error(transparent)]
    Model(#[from] bibsna_model::ModelError),
    #[error(transparent)]
    Ingest(#[from] bibsna_ingest::IngestError),
    #[error(transparent)]
    Nlp(#[from] bibsna_nlp::NlpError),
    #[error(transparent)]
    Netgen(#[from] bibsna_netgen::NetgenError),
    #[error(transparent)]
    Algo(#[from] bibsna_algo::AlgoError),
    #[error(transparent)]
    Stats(#[from] bibsna_stats::StatsError),
    #[error(transparent)]
    Render(#[from] bibsna_render::RenderError),
    #[error("invalid input: {0}")]
    InvalidInput(String),
}

/// Convenience result alias.
pub type Result<T> = std::result::Result<T, CoreError>;
