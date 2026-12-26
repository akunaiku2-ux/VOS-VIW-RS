//! `bibsna-stats` — bibliometric statistics for Biblionexa.
//!
//! h/g/m publication indices, Bradford scattering, Lotka productivity,
//! Callon centrality/density thematic maps, Kleinberg burst detection,
//! trend-topic ranking, and structural pseudonymization. See
//! `docs/algorithms.md` §16 for conventions.

pub mod anonymizer;
pub mod bursts;
pub mod error;
pub mod indices;
pub mod laws;
pub mod themes;
pub mod trends;

pub use anonymizer::{
    anonymize_labels, anonymize_papers, anonymize_papers_cancellable, pseudonym_map,
    restore_papers, restore_papers_cancellable, AnonymizationResult,
};
pub use bursts::{counts_by_year, detect_bursts, Burst};
pub use error::{Result, StatsError};
pub use indices::{
    g_index, h_index, indices_for_author, m_index, publication_indices, PublicationIndices,
};
pub use laws::{
    author_productivity, bradford, lotka, lotka_from_counts, BradfordResult, BradfordZone,
    LotkaEntry, LotkaResult, SourceProductivity,
};
pub use themes::{callon_themes, Quadrant, ThemeMetrics};
pub use trends::{collect_term_years, trend_topics, TrendTopic};

/// Crate version (matches workspace release version).
pub const VERSION: &str = "1.0.0";
